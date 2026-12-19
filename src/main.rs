#![cfg_attr(windows, windows_subsystem = "windows")] // không bật cửa sổ console trên Windows

mod icon;
mod linux_menu;

use bloatwatch_core::config::{self, Config};
use bloatwatch_core::control;
use bloatwatch_core::monitor::{fmt_mem, AppStats, Level, Sampler};
use bloatwatch_core::serve::ActionKind;
use bloatwatch_core::text::Msg;
use linux_menu::{Key, Lang, fill, processes_label, row_label, text};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tao::event::{Event, StartCause};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{TrayIcon, TrayIconBuilder};

enum UserEvent {
    Menu(MenuEvent),
    /// Restart/Quit chạy xong (index app, hành động, kết quả)
    ActionDone(usize, ActionKind, Result<(), Msg>),
}

/// Các item cần cập nhật text mỗi lần lấy mẫu
struct AppRow {
    idx: usize,
    sub: Submenu,
    info: MenuItem,
}

struct App {
    lang: Lang,
    cfg: Config,
    sampler: Sampler,
    stats: Vec<AppStats>,
    tray: Option<TrayIcon>,
    rows: Vec<AppRow>,
    /// Tập app đang chạy ở lần dựng menu gần nhất — đổi thì dựng lại menu
    menu_signature: Vec<bool>,
    busy: HashSet<usize>,
    alerted: HashSet<usize>,
    proxy: EventLoopProxy<UserEvent>,
}

impl App {
    fn tick(&mut self) {
        self.stats = self.sampler.sample(&self.cfg);

        let signature: Vec<bool> = self.stats.iter().map(AppStats::running).collect();
        if signature != self.menu_signature || self.rows.is_empty() {
            self.rebuild_menu();
            self.menu_signature = signature;
        }
        self.refresh_labels();
        self.check_alerts();
    }

    fn rebuild_menu(&mut self) {
        let menu = Menu::new();
        self.rows.clear();
        let mut idle = vec![];

        for (idx, s) in self.stats.iter().enumerate() {
            if !s.running() {
                idle.push(s.name.as_str());
                continue;
            }
            let sub = Submenu::new(&s.name, true);
            let info = MenuItem::new("", false, None);
            let _ = sub.append(&info);
            let _ = sub.append(&PredefinedMenuItem::separator());
            let _ = sub.append(&MenuItem::with_id(format!("restart:{idx}"), text(self.lang, Key::Restart), true, None));
            let _ = sub.append(&MenuItem::with_id(format!("quit:{idx}"), text(self.lang, Key::Quit), true, None));
            let _ = menu.append(&sub);
            self.rows.push(AppRow { idx, sub, info });
        }
        if self.rows.is_empty() {
            let _ = menu.append(&MenuItem::new(text(self.lang, Key::NothingRunning), false, None));
        }
        if !idle.is_empty() {
            let _ = menu.append(&PredefinedMenuItem::separator());
            let _ = menu.append(&MenuItem::new(fill(text(self.lang, Key::NotRunning), &[&idle.join(", ")]), false, None));
        }
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&MenuItem::with_id("open-config", text(self.lang, Key::Settings), true, None));
        let _ = menu.append(&MenuItem::with_id("reload", text(self.lang, Key::Reload), true, None));
        let _ = menu.append(&MenuItem::with_id("exit", text(self.lang, Key::Exit), true, None));

        if let Some(tray) = &self.tray {
            tray.set_menu(Some(Box::new(menu)));
        }
    }

    fn refresh_labels(&mut self) {
        for row in &self.rows {
            let s = &self.stats[row.idx];
            row.sub.set_text(row_label(self.lang, s, self.busy.contains(&row.idx)));
            row.info.set_text(processes_label(self.lang, s.pids.len()));
        }

        let worst = self.stats.iter().filter(|s| s.running()).max_by_key(|s| (s.level, s.mem_bytes));
        let Some(tray) = &self.tray else { return };
        let _ = tray.set_icon(Some(icon::for_level(worst.map_or(Level::Ok, |s| s.level))));
        // macOS/Linux: hiện RAM của app nặng nhất cạnh icon
        tray.set_title(worst.map(|s| fmt_mem(s.mem_bytes)));
        let tooltip: Vec<String> = self
            .stats
            .iter()
            .filter(|s| s.running())
            .map(|s| format!("{}: {} · CPU {:.0}%", s.name, fmt_mem(s.mem_bytes), s.cpu_pct))
            .collect();
        let _ = tray.set_tooltip(Some(if tooltip.is_empty() { "bloatwatch".into() } else { tooltip.join("\n") }));
    }

    fn check_alerts(&mut self) {
        for (idx, s) in self.stats.iter().enumerate() {
            if s.level == Level::Alert {
                // Chỉ báo một lần mỗi khi vượt ngưỡng, không spam mỗi tick
                if self.alerted.insert(idx) {
                    notify(
                        &fill(text(self.lang, Key::AlertTitle), &[&s.name, &fmt_mem(s.mem_bytes)]),
                        text(self.lang, Key::AlertBody),
                    );
                }
            } else {
                self.alerted.remove(&idx);
            }
        }
    }

    fn on_menu(&mut self, id: &str) -> bool {
        match id {
            "exit" => return false,
            "open-config" => control::open_path(&config::config_path()),
            "reload" => match config::load() {
                Ok(cfg) => {
                    self.cfg = cfg;
                    self.alerted.clear();
                    self.busy.clear();
                    self.rows.clear(); // ép dựng lại menu
                    self.tick();
                }
                Err(e) => notify(text(self.lang, Key::ReloadFailed), &e),
            },
            _ => {
                if let Some((action, idx)) = id.split_once(':')
                    && let Ok(idx) = idx.parse::<usize>()
                {
                    self.run_action(action, idx);
                }
            }
        }
        true
    }

    fn run_action(&mut self, action: &str, idx: usize) {
        let (Some(stats), Some(app_cfg)) = (self.stats.get(idx).cloned(), self.cfg.apps.get(idx).cloned()) else {
            return;
        };
        if !stats.running() || !self.busy.insert(idx) {
            return;
        }
        let proxy = self.proxy.clone();
        let action = if action == "restart" { ActionKind::Restart } else { ActionKind::Quit };
        std::thread::spawn(move || {
            let result = if action == ActionKind::Restart {
                control::restart(&stats, &app_cfg)
            } else {
                control::quit(&stats)
            };
            let _ = proxy.send_event(UserEvent::ActionDone(idx, action, result));
        });
        self.refresh_labels();
    }
}

fn notify(summary: &str, body: &str) {
    let _ = notify_rust::Notification::new()
        .appname("bloatwatch")
        .summary(summary)
        .body(body)
        .show();
}

/// The value after `flag` on the command line, as in `--lang vi`.
fn args_value(flag: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1).cloned())
}

/// `bloatwatch --print`: in số liệu ra terminal rồi thoát — để kiểm tra pattern trong config
fn print_once(cfg: &Config) {
    let mut sampler = Sampler::new();
    sampler.sample(cfg);
    std::thread::sleep(Duration::from_secs(1)); // CPU cần 2 lần lấy mẫu
    println!("config: {}", config::config_path().display());
    for s in sampler.sample(cfg) {
        if s.running() {
            println!(
                "{:<18} {:>9}  CPU {:>4.1}%  {:>3} process  main: {}",
                s.name,
                fmt_mem(s.mem_bytes),
                s.cpu_pct,
                s.pids.len(),
                s.main_exe.as_ref().map_or("?".into(), |p| p.display().to_string())
            );
        } else {
            println!("{:<18} (không chạy)", s.name);
        }
    }
}

fn main() {
    if std::env::args().any(|a| a == "--version") {
        println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
        return;
    }
    let (cfg, cfg_error) = match config::load() {
        Ok(c) => (c, None),
        Err(e) => (config::default_config(), Some(e)),
    };
    if std::env::args().any(|a| a == "--serve") {
        let lang = args_value("--lang").map_or_else(Lang::current, |l| Lang::from_locale(Some(&l)));
        bloatwatch_core::serve::run(cfg, config::config_path(), cfg_error, lang);
        return;
    }
    if std::env::args().any(|a| a == "--info") {
        println!("bloatwatch {}", env!("CARGO_PKG_VERSION"));
        println!("config: {}", config::config_path().display());
        return;
    }
    if std::env::args().any(|a| a == "--print") {
        if let Some(e) = &cfg_error {
            eprintln!("Config lỗi, dùng mặc định: {e}");
        }
        print_once(&cfg);
        return;
    }
    // `bloatwatch --restart "Microsoft Teams"` / `--quit Slack`: dùng được cho phím tắt, script
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--restart" || a == "--quit") {
        let name = args.get(pos + 1).map(|s| s.to_lowercase()).unwrap_or_default();
        let Some(idx) = cfg.apps.iter().position(|a| a.name.to_lowercase() == name) else {
            eprintln!("Không có app tên \"{name}\" trong config");
            std::process::exit(2);
        };
        let mut sampler = Sampler::new();
        let stats = sampler.sample(&cfg).swap_remove(idx);
        let result = if args[pos] == "--restart" {
            control::restart(&stats, &cfg.apps[idx])
        } else {
            control::quit(&stats)
        };
        match result {
            Ok(()) => println!("{} {}: ok", &args[pos][2..], stats.name),
            Err(e) => {
                eprintln!("{}", e.cli_text());
                std::process::exit(1);
            }
        }
        return;
    }

    #[allow(unused_mut)]
    let mut event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    #[cfg(target_os = "macos")]
    {
        use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
        event_loop.set_activation_policy(ActivationPolicy::Accessory); // ẩn icon khỏi Dock
    }

    let proxy = event_loop.create_proxy();
    let menu_proxy = proxy.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
        let _ = menu_proxy.send_event(UserEvent::Menu(e));
    })));

    let mut app = App {
        lang: Lang::current(),
        cfg,
        sampler: Sampler::new(),
        stats: vec![],
        tray: None,
        rows: vec![],
        menu_signature: vec![],
        busy: HashSet::new(),
        alerted: HashSet::new(),
        proxy,
    };

    event_loop.run(move |event, _, control_flow| {
        let interval = Duration::from_secs(app.cfg.interval_secs.max(2));
        match event {
            Event::NewEvents(StartCause::Init) => {
                // macOS yêu cầu tạo tray sau khi event loop đã chạy
                app.tray = TrayIconBuilder::new()
                    .with_icon(icon::for_level(Level::Ok))
                    .with_tooltip("bloatwatch")
                    .with_menu(Box::new(Menu::new()))
                    .build()
                    .ok();
                if let Some(e) = &cfg_error {
                    notify(text(app.lang, Key::ConfigDefault), e);
                }
                app.tick();
                *control_flow = ControlFlow::WaitUntil(Instant::now() + interval);
            }
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                app.tick();
                *control_flow = ControlFlow::WaitUntil(Instant::now() + interval);
            }
            Event::UserEvent(UserEvent::Menu(e)) => {
                if !app.on_menu(e.id().as_ref()) {
                    app.tray = None;
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(UserEvent::ActionDone(idx, action, result)) => {
                app.busy.remove(&idx);
                let name = app.cfg.apps.get(idx).map_or("app", |a| a.name.as_str()).to_string();
                if let Err(e) = result {
                    let failed = if action == ActionKind::Restart { Key::RestartFailed } else { Key::QuitFailed };
                    notify(&fill(text(app.lang, failed), &[&name]), &e.text(app.lang));
                }
                app.alerted.remove(&idx);
                app.tick();
            }
            _ => {}
        }
    });
}
