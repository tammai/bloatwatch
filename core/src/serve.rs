//! `bloatwatch --serve`: the core talks to a native UI over JSON lines on stdin/stdout.
//!
//! Out: `{"type":"snapshot",...}` every interval, and one `{"type":"result","id":..,"ok":..}` per command.
//! In: `restart`/`quit` (with `app`), `get_config`, `save_config` (with `config`), `reload`, `running_processes`.

use crate::config::{self, Config};
use crate::control;
use crate::monitor::{AppStats, Sampler};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{BufRead, Stdout, Write};
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    Restart,
    Quit,
}

/// What the serve loop must do with one input line.
#[derive(Debug)]
pub enum Handled {
    Reply(String),
    Action { id: Option<u64>, kind: ActionKind, app_index: usize },
    ListProcesses { id: Option<u64> },
}

#[derive(Deserialize)]
struct Command {
    cmd: String,
    #[serde(default)]
    id: Option<u64>,
    #[serde(default)]
    app: Option<String>,
    #[serde(default)]
    config: Option<Value>,
}

/// The config a UI sees and edits, and the file it is saved to.
pub struct Session {
    cfg: Config,
    path: PathBuf,
}

impl Session {
    pub fn new(cfg: Config, path: PathBuf) -> Self {
        Self { cfg, path }
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    pub fn handle_line(&mut self, line: &str) -> Handled {
        let cmd: Command = match serde_json::from_str(line) {
            Ok(cmd) => cmd,
            Err(e) => return Handled::Reply(result(None, Err(format!("bad command: {e}")))),
        };
        let id = cmd.id;
        let kind = match cmd.cmd.as_str() {
            "restart" => ActionKind::Restart,
            "quit" => ActionKind::Quit,
            "get_config" => return Handled::Reply(result_with(id, Ok(json!({ "config": self.cfg })))),
            "save_config" => return Handled::Reply(result(id, self.save(cmd.config))),
            "reload" => {
                let loaded = config::load_from(&self.path).map(|cfg| self.cfg = cfg);
                return Handled::Reply(result(id, loaded));
            }
            "running_processes" => return Handled::ListProcesses { id },
            other => return Handled::Reply(result(id, Err(format!("unknown command: {other}")))),
        };
        match self.app_index(cmd.app.as_deref()) {
            Ok(app_index) => Handled::Action { id, kind, app_index },
            Err(e) => Handled::Reply(result(id, Err(e))),
        }
    }

    fn save(&mut self, config: Option<Value>) -> Result<(), String> {
        let value = config.ok_or("save_config needs a config")?;
        let cfg: Config = serde_json::from_value(value).map_err(|e| format!("invalid config: {e}"))?;
        config::save_to(&cfg, &self.path)?;
        self.cfg = cfg;
        Ok(())
    }

    fn app_index(&self, name: Option<&str>) -> Result<usize, String> {
        let name = name.ok_or("the command needs an app")?;
        self.cfg
            .apps
            .iter()
            .position(|a| a.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| format!("no app named \"{name}\" in the config"))
    }
}

pub fn snapshot_line(stats: &[AppStats], cfg: &Config) -> String {
    let apps: Vec<Value> = stats
        .iter()
        .map(|s| {
            let app = cfg.apps.iter().find(|a| a.name == s.name);
            json!({
                "name": s.name,
                "running": s.running(),
                "mem_bytes": s.mem_bytes,
                "cpu_pct": s.cpu_pct,
                "processes": s.pids.len(),
                "level": s.level,
                "warn_mb": app.and_then(|a| a.warn_mb).unwrap_or(cfg.warn_mb),
                "alert_mb": app.and_then(|a| a.alert_mb).unwrap_or(cfg.alert_mb),
            })
        })
        .collect();
    let heaviest = stats
        .iter()
        .enumerate()
        .filter(|(_, s)| s.running())
        .max_by_key(|(_, s)| (s.level, s.mem_bytes))
        .map(|(i, _)| i);
    to_line(json!({ "type": "snapshot", "apps": apps, "heaviest": heaviest }))
}

fn result(id: Option<u64>, r: Result<(), String>) -> String {
    result_with(id, r.map(|()| Value::Null))
}

fn result_with(id: Option<u64>, r: Result<Value, String>) -> String {
    let mut v = json!({ "type": "result", "id": id, "ok": r.is_ok() });
    match r {
        Ok(Value::Object(extra)) => {
            for (k, x) in extra {
                v[k] = x;
            }
        }
        Ok(_) => {}
        Err(e) => v["error"] = json!(e),
    }
    to_line(v)
}

fn to_line(v: Value) -> String {
    let mut line = v.to_string();
    line.push('\n');
    line
}

fn emit(out: &Mutex<Stdout>, line: &str) -> bool {
    let mut out = out.lock().unwrap_or_else(|e| e.into_inner());
    out.write_all(line.as_bytes()).and_then(|()| out.flush()).is_ok()
}

/// Serves until stdin closes (the UI quit or crashed) or stdout is gone, then waits for running actions.
pub fn run(cfg: Config, path: PathBuf, config_error: Option<String>) {
    let out = Arc::new(Mutex::new(std::io::stdout()));
    if let Some(e) = config_error
        && !emit(&out, &to_line(json!({ "type": "config_error", "error": e })))
    {
        return;
    }
    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if tx.send(line).is_err() {
                break;
            }
        }
    });

    let mut session = Session::new(cfg, path);
    let mut sampler = Sampler::new();
    let mut stats: Vec<AppStats> = vec![];
    let mut actions = vec![];
    let mut next = Instant::now();
    loop {
        if Instant::now() >= next {
            stats = sampler.sample(session.config());
            if !emit(&out, &snapshot_line(&stats, session.config())) {
                break;
            }
            next = Instant::now() + Duration::from_secs(session.config().interval_secs.max(1));
        }
        let line = match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
            Ok(line) => line,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        match session.handle_line(&line) {
            Handled::Reply(reply) => {
                if !emit(&out, &reply) {
                    break;
                }
                // A saved or reloaded app list makes the last sample's indexes stale
                let names = session.config().apps.iter().map(|a| &a.name);
                if !names.eq(stats.iter().map(|s| &s.name)) {
                    next = Instant::now();
                }
            }
            Handled::ListProcesses { id } => {
                let reply = result_with(id, Ok(json!({ "processes": sampler.exe_paths() })));
                if !emit(&out, &reply) {
                    break;
                }
            }
            Handled::Action { id, kind, app_index } => {
                let app = session.config().apps[app_index].clone();
                let sampled = stats.get(app_index).filter(|s| s.name == app.name && s.running()).cloned();
                let out = Arc::clone(&out);
                actions.push(std::thread::spawn(move || {
                    let r = match (sampled, kind) {
                        (None, _) => Err(format!("{} is not running", app.name)),
                        (Some(s), ActionKind::Restart) => control::restart(&s, &app),
                        (Some(s), ActionKind::Quit) => control::quit(&s),
                    };
                    emit(&out, &result(id, r));
                }));
            }
        }
    }
    // Let a restart that already quit the app finish relaunching it
    for action in actions {
        let _ = action.join();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{self, AppConfig, Config};
    use crate::monitor::{AppStats, Level};
    use serde_json::{Value, json};
    use std::path::PathBuf;
    use sysinfo::Pid;

    const MB: u64 = 1024 * 1024;

    fn app(name: &str, warn_mb: Option<u64>) -> AppConfig {
        AppConfig {
            name: name.into(),
            patterns: vec![format!("{}.app/", name.to_lowercase())],
            warn_mb,
            alert_mb: None,
            launch_macos: None,
            launch_windows: None,
            launch_linux: None,
        }
    }

    fn cfg() -> Config {
        Config {
            interval_secs: 5,
            warn_mb: 1500,
            alert_mb: 2500,
            apps: vec![app("Slack", None), AppConfig { alert_mb: Some(6000), ..app("Chrome", Some(3000)) }],
        }
    }

    fn temp_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("bloatwatch-serve-{}-{tag}.toml", std::process::id()))
    }

    fn json_line(line: &str) -> Value {
        assert!(line.ends_with('\n'), "a protocol line ends with a newline: {line:?}");
        assert!(!line.trim_end().contains('\n'), "a protocol line is one line: {line:?}");
        serde_json::from_str(line.trim_end()).expect("valid JSON")
    }

    fn reply(handled: Handled) -> Value {
        match handled {
            Handled::Reply(line) => json_line(&line),
            other => panic!("expected a reply, got {other:?}"),
        }
    }

    #[test]
    fn snapshot_lists_every_configured_app() {
        let c = cfg();
        let stats = vec![
            AppStats {
                name: "Slack".into(),
                mem_bytes: 2000 * MB,
                cpu_pct: 3.5,
                pids: vec![Pid::from(1), Pid::from(2)],
                main_pid: None,
                main_exe: None,
                level: Level::Warn,
            },
            AppStats {
                name: "Chrome".into(),
                mem_bytes: 0,
                cpu_pct: 0.0,
                pids: vec![],
                main_pid: None,
                main_exe: None,
                level: Level::Ok,
            },
        ];

        let v = json_line(&snapshot_line(&stats, &c));
        assert_eq!(v["type"], "snapshot");
        let apps = v["apps"].as_array().expect("apps array");
        assert_eq!(apps.len(), 2);

        assert_eq!(apps[0]["name"], "Slack");
        assert_eq!(apps[0]["running"], true);
        assert_eq!(apps[0]["mem_bytes"], 2000 * MB);
        assert_eq!(apps[0]["cpu_pct"], 3.5);
        assert_eq!(apps[0]["processes"], 2);
        assert_eq!(apps[0]["level"], "warn");
        assert_eq!(apps[0]["warn_mb"], 1500);
        assert_eq!(apps[0]["alert_mb"], 2500);

        assert_eq!(apps[1]["name"], "Chrome");
        assert_eq!(apps[1]["running"], false);
        assert_eq!(apps[1]["warn_mb"], 3000);
        assert_eq!(apps[1]["level"], "ok");

        assert_eq!(v["heaviest"], 0);

        let none_running = json_line(&snapshot_line(&stats[1..], &c));
        assert!(none_running["heaviest"].is_null());
    }

    #[test]
    fn bad_command_gets_error_reply_and_loop_continues() {
        let mut s = Session::new(cfg(), temp_path("bad"));
        for bad in [
            "not json",
            "",
            r#"{"cmd":"explode","id":1}"#,
            r#"{"id":2}"#,
            r#"{"cmd":"restart","app":"Nope","id":3}"#,
            r#"{"cmd":"restart","id":4}"#,
            r#"{"cmd":"save_config","id":5,"config":"rm -rf /"}"#,
        ] {
            let v = reply(s.handle_line(bad));
            assert_eq!(v["type"], "result", "{bad}");
            assert_eq!(v["ok"], false, "{bad}");
            assert!(v["error"].is_string(), "{bad}");
        }

        // The session still answers after the bad lines
        let v = reply(s.handle_line(r#"{"cmd":"get_config","id":6}"#));
        assert_eq!(v["ok"], true);
        assert_eq!(v["id"], 6);
        assert_eq!(v["config"]["apps"][0]["name"], "Slack");
        assert_eq!(v["config"]["apps"][0]["match"][0], "slack.app/");

        // App names match case-insensitively; the action itself runs in the serve loop
        match s.handle_line(r#"{"cmd":"restart","app":"slack","id":7}"#) {
            Handled::Action { id: Some(7), kind: ActionKind::Restart, app_index: 0 } => {}
            other => panic!("expected a restart action for app 0, got {other:?}"),
        }
        match s.handle_line(r#"{"cmd":"quit","app":"Chrome"}"#) {
            Handled::Action { id: None, kind: ActionKind::Quit, app_index: 1 } => {}
            other => panic!("expected a quit action for app 1, got {other:?}"),
        }
    }

    #[test]
    fn save_config_round_trips_and_rejects_invalid() {
        let path = temp_path("save");
        std::fs::write(&path, "interval_secs = 10\n").unwrap();
        let mut s = Session::new(cfg(), path.clone());

        let mut sent = cfg();
        sent.interval_secs = 7;
        sent.apps[0].alert_mb = Some(4000);
        sent.apps[1].launch_windows = Some(r#"explorer.exe "shell:AppsFolder\X!Y""#.into());
        let v = reply(s.handle_line(&json!({"cmd": "save_config", "id": 1, "config": sent}).to_string()));
        assert_eq!(v["ok"], true, "{v}");
        assert_eq!(config::load_from(&path).unwrap(), sent);
        assert_eq!(s.config(), &sent);

        let before = std::fs::read(&path).unwrap();
        let mut empty_name = sent.clone();
        empty_name.apps[0].name = "  ".into();
        let mut no_patterns = sent.clone();
        no_patterns.apps[1].patterns = vec![];
        let mut blank_pattern = sent.clone();
        blank_pattern.apps[1].patterns = vec!["".into()];
        let mut alert_below_warn = sent.clone();
        alert_below_warn.alert_mb = 1000;
        let mut app_alert_below_warn = sent.clone();
        app_alert_below_warn.apps[1].alert_mb = Some(2000); // its warn_mb is 3000
        let mut zero_interval = sent.clone();
        zero_interval.interval_secs = 0;
        let mut duplicate = sent.clone();
        duplicate.apps[1].name = "SLACK".into();

        for (what, bad) in [
            ("empty name", empty_name),
            ("no patterns", no_patterns),
            ("blank pattern", blank_pattern),
            ("alert below warn", alert_below_warn),
            ("app alert below warn", app_alert_below_warn),
            ("zero interval", zero_interval),
            ("duplicate name", duplicate),
        ] {
            let v = reply(s.handle_line(&json!({"cmd": "save_config", "id": 2, "config": bad}).to_string()));
            assert_eq!(v["ok"], false, "{what} must be rejected");
            assert!(v["error"].is_string(), "{what}");
            assert_eq!(std::fs::read(&path).unwrap(), before, "{what}: file must be unchanged");
        }
        assert_eq!(s.config(), &sent);
        std::fs::remove_file(&path).ok();
    }
}
