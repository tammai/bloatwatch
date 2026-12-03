//! The tray menu's text, in English or Vietnamese by the OS locale. Linux has no native shell: this menu is its UI.

use bloatwatch_core::monitor::{AppStats, Level, fmt_mem};

pub use bloatwatch_core::text::Lang;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    LevelOk,
    LevelWarn,
    LevelAlert,
    Working,
    Processes,
    ProcessOne,
    Restart,
    Quit,
    NothingRunning,
    NotRunning,
    Settings,
    Reload,
    Exit,
    AlertTitle,
    AlertBody,
    RestartFailed,
    QuitFailed,
    ReloadFailed,
    ConfigDefault,
}

#[cfg(test)]
impl Key {
    pub const ALL: [Key; 19] = [
        Key::LevelOk,
        Key::LevelWarn,
        Key::LevelAlert,
        Key::Working,
        Key::Processes,
        Key::ProcessOne,
        Key::Restart,
        Key::Quit,
        Key::NothingRunning,
        Key::NotRunning,
        Key::Settings,
        Key::Reload,
        Key::Exit,
        Key::AlertTitle,
        Key::AlertBody,
        Key::RestartFailed,
        Key::QuitFailed,
        Key::ReloadFailed,
        Key::ConfigDefault,
    ];
}

pub fn text(lang: Lang, key: Key) -> &'static str {
    use Key::*;
    match (lang, key) {
        (Lang::En, LevelOk) => "Normal",
        (Lang::Vi, LevelOk) => "Bình thường",
        (Lang::En, LevelWarn) => "High",
        (Lang::Vi, LevelWarn) => "Cao",
        (Lang::En, LevelAlert) => "Too high",
        (Lang::Vi, LevelAlert) => "Quá cao",
        (Lang::En, Working) => "working…",
        (Lang::Vi, Working) => "đang xử lý…",
        (Lang::En, Processes) => "{0} processes",
        (Lang::Vi, Processes) => "{0} tiến trình",
        (Lang::En, ProcessOne) => "1 process",
        (Lang::Vi, ProcessOne) => "1 tiến trình",
        (Lang::En, Restart) => "Restart",
        (Lang::Vi, Restart) => "Khởi động lại",
        (Lang::En, Quit) => "Quit",
        (Lang::Vi, Quit) => "Thoát",
        (Lang::En, NothingRunning) => "None of your tracked apps are running",
        (Lang::Vi, NothingRunning) => "Không app nào bạn theo dõi đang chạy",
        (Lang::En, NotRunning) => "Not running: {0}",
        (Lang::Vi, NotRunning) => "Không chạy: {0}",
        (Lang::En, Settings) => "Settings…",
        (Lang::Vi, Settings) => "Cài đặt…",
        (Lang::En, Reload) => "Reload config",
        (Lang::Vi, Reload) => "Tải lại config",
        (Lang::En, Exit) => "Quit bloatwatch",
        (Lang::Vi, Exit) => "Thoát bloatwatch",
        (Lang::En, AlertTitle) => "{0} is using {1}",
        (Lang::Vi, AlertTitle) => "{0} đang dùng {1}",
        (Lang::En, AlertBody) => "Open the bloatwatch menu to restart it when convenient (check you're not in a meeting).",
        (Lang::Vi, AlertBody) => "Mở menu bloatwatch để khởi động lại khi tiện (nhớ kiểm tra không đang họp).",
        (Lang::En, RestartFailed) => "Restarting {0} failed",
        (Lang::Vi, RestartFailed) => "Khởi động lại {0} thất bại",
        (Lang::En, QuitFailed) => "Quitting {0} failed",
        (Lang::Vi, QuitFailed) => "Thoát {0} thất bại",
        (Lang::En, ReloadFailed) => "config.toml has an error, so the previous config stays in use",
        (Lang::Vi, ReloadFailed) => "config.toml bị lỗi nên vẫn dùng config cũ",
        (Lang::En, ConfigDefault) => "config.toml has an error, so the defaults are in use",
        (Lang::Vi, ConfigDefault) => "config.toml bị lỗi nên đang dùng cấu hình mặc định",
    }
}

/// Puts `args[n]` where the text says `{n}`, in one pass, so an argument containing `{1}` stays as it is.
pub fn fill(template: &str, args: &[&str]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        let arg = tail[1..].find('}').and_then(|end| {
            let index: usize = tail[1..1 + end].parse().ok()?;
            Some((args.get(index)?, end + 2))
        });
        match arg {
            Some((value, len)) => {
                out.push_str(value);
                rest = &tail[len..];
            }
            None => {
                out.push('{');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn level_text(lang: Lang, level: Level) -> &'static str {
    text(lang, match level {
        Level::Ok => Key::LevelOk,
        Level::Warn => Key::LevelWarn,
        Level::Alert => Key::LevelAlert,
    })
}

/// One running app's submenu title: level dot, name, RAM, CPU and the level in words.
pub fn row_label(lang: Lang, s: &AppStats, busy: bool) -> String {
    let dot = match s.level {
        Level::Ok => "🟢",
        Level::Warn => "🟡",
        Level::Alert => "🔴",
    };
    let mut label = format!(
        "{dot} {} — {} · CPU {:.0}% · {}",
        s.name,
        fmt_mem(s.mem_bytes),
        s.cpu_pct,
        level_text(lang, s.level)
    );
    if busy {
        label.push_str(" · ");
        label.push_str(text(lang, Key::Working));
    }
    label
}

pub fn processes_label(lang: Lang, count: usize) -> String {
    if count == 1 {
        text(lang, Key::ProcessOne).to_string()
    } else {
        fill(text(lang, Key::Processes), &[&count.to_string()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bloatwatch_core::monitor::Level;

    const MB: u64 = 1024 * 1024;

    fn stats(level: Level, mem_mb: u64, cpu: f32) -> AppStats {
        AppStats {
            name: "Google Chrome".into(),
            mem_bytes: mem_mb * MB,
            cpu_pct: cpu,
            pids: vec![],
            main_pid: None,
            main_exe: None,
            level,
        }
    }

    #[test]
    fn row_label_shows_level_ram_cpu() {
        let label = row_label(Lang::En, &stats(Level::Warn, 1700, 12.4), false);
        assert_eq!(label, "🟡 Google Chrome — 1.7 GB · CPU 12% · High");

        let label = row_label(Lang::Vi, &stats(Level::Alert, 2600, 3.0), false);
        assert_eq!(label, "🔴 Google Chrome — 2.5 GB · CPU 3% · Quá cao");

        let label = row_label(Lang::En, &stats(Level::Ok, 300, 0.4), true);
        assert_eq!(label, "🟢 Google Chrome — 300 MB · CPU 0% · Normal · working…");
    }

    fn placeholders(s: &str) -> Vec<&str> {
        let mut found: Vec<&str> = s.match_indices("{0}").chain(s.match_indices("{1}")).map(|(_, p)| p).collect();
        found.sort();
        found
    }

    #[test]
    fn every_key_has_en_and_vi() {
        for key in Key::ALL {
            let (en, vi) = (text(Lang::En, key), text(Lang::Vi, key));
            assert!(!en.is_empty() && !vi.is_empty(), "{key:?} is empty in a language");
            assert_eq!(placeholders(en), placeholders(vi), "{key:?} placeholders differ");
        }
    }

    #[test]
    fn follows_os_language_with_english_fallback() {
        assert_eq!(Lang::from_locale(Some("vi_VN.UTF-8")), Lang::Vi);
        assert_eq!(Lang::from_locale(Some("vi")), Lang::Vi);
        assert_eq!(Lang::from_locale(Some("en_GB.UTF-8")), Lang::En);
        assert_eq!(Lang::from_locale(Some("fr_FR.UTF-8")), Lang::En);
        assert_eq!(Lang::from_locale(None), Lang::En);
        assert_eq!(fill(text(Lang::En, Key::NotRunning), &["Zoom, Slack"]), "Not running: Zoom, Slack");
    }

    #[test]
    fn fill_leaves_placeholders_inside_arguments_alone() {
        assert_eq!(fill("{0} is using {1}", &["App {1}", "2 GB"]), "App {1} is using 2 GB");
        assert_eq!(fill("{0} {9} {x}", &["a"]), "a {9} {x}");
    }
}
