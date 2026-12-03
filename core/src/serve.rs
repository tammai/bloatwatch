//! `bloatwatch --serve [--lang en|vi]`: the core talks to a native UI over JSON lines on stdin/stdout.
//!
//! Out: `{"type":"snapshot",...}` every interval, and one `{"type":"result","id":..,"ok":..}` per command. A
//! `{"type":"config_error"}` line comes first when config.toml couldn't be read (the defaults are then in use).
//! In: `restart`/`quit` (with `app`), `get_config`, `save_config` (with `config`), `reload`, `running_processes`.
//! Error texts are in the `--lang` language.

use crate::config::{self, Config};
use crate::control;
use crate::monitor::{AppStats, Sampler};
use crate::text::{Lang, Msg};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashSet;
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
    /// The app is marked busy until `Session::finish` is called with its name.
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

/// The config a UI sees and edits, the file it is saved to, and the apps with an action under way.
pub struct Session {
    cfg: Config,
    path: PathBuf,
    lang: Lang,
    /// Set while the config in use is the defaults because config.toml couldn't be read.
    config_error: Option<String>,
    busy: Arc<Mutex<HashSet<String>>>,
    changed: bool,
}

impl Session {
    pub fn new(mut cfg: Config, path: PathBuf) -> Self {
        config::dedupe_names(&mut cfg);
        Self { cfg, path, lang: Lang::En, config_error: None, busy: Arc::default(), changed: false }
    }

    pub fn with_lang(mut self, lang: Lang) -> Self {
        self.lang = lang;
        self
    }

    pub fn with_config_error(mut self, error: Option<String>) -> Self {
        self.config_error = error;
        self
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    pub fn lang(&self) -> Lang {
        self.lang
    }

    /// Whether a save or reload changed the config since the last call: the loop then samples again at once.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// Ends the busy mark an `Action` set for this app.
    pub fn finish(&self, app: &str) {
        Self::release(&self.busy, app);
    }

    fn release(busy: &Mutex<HashSet<String>>, app: &str) {
        busy.lock().unwrap_or_else(|e| e.into_inner()).remove(app);
    }

    pub fn handle_line(&mut self, line: &str) -> Handled {
        let cmd: Command = match serde_json::from_str(line) {
            Ok(cmd) => cmd,
            Err(e) => return Handled::Reply(self.result(None, Err(Msg::BadCommand(e.to_string())))),
        };
        let id = cmd.id;
        let kind = match cmd.cmd.as_str() {
            "restart" => ActionKind::Restart,
            "quit" => ActionKind::Quit,
            "get_config" => {
                let mut reply = json!({ "config": self.cfg });
                if let Some(e) = &self.config_error {
                    reply["config_error"] = json!(e);
                }
                return Handled::Reply(result_with(id, Ok(reply)));
            }
            "save_config" => {
                let saved = self.save(cmd.config);
                let reply = match saved {
                    Ok(Some(backup)) => result_with(id, Ok(json!({ "backup": backup.display().to_string() }))),
                    Ok(None) => result_with(id, Ok(Value::Null)),
                    Err(m) => self.result(id, Err(m)),
                };
                return Handled::Reply(reply);
            }
            "reload" => {
                let loaded = config::load_from(&self.path).map(|mut cfg| {
                    config::dedupe_names(&mut cfg);
                    self.cfg = cfg;
                    self.config_error = None;
                    self.changed = true;
                });
                return Handled::Reply(result_with(id, loaded.map(|()| Value::Null)));
            }
            "running_processes" => return Handled::ListProcesses { id },
            other => return Handled::Reply(self.result(id, Err(Msg::UnknownCommand(other.into())))),
        };
        let app_index = match self.app_index(cmd.app.as_deref()) {
            Ok(i) => i,
            Err(m) => return Handled::Reply(self.result(id, Err(m))),
        };
        let name = self.cfg.apps[app_index].name.clone();
        if !self.busy.lock().unwrap_or_else(|e| e.into_inner()).insert(name.clone()) {
            return Handled::Reply(self.result(id, Err(Msg::Busy { app: name })));
        }
        Handled::Action { id, kind, app_index }
    }

    /// Saves; while the defaults stand in for a broken config.toml, that file is first kept as `config.toml.bak`.
    fn save(&mut self, config: Option<Value>) -> Result<Option<PathBuf>, Msg> {
        let value = config.ok_or(Msg::NeedsConfig)?;
        let cfg: Config = serde_json::from_value(value).map_err(|e| Msg::InvalidConfig(e.to_string()))?;
        config::validate(&cfg)?;
        let backup = match &self.config_error {
            Some(_) if self.path.exists() => {
                let bak = self.path.with_extension("toml.bak");
                copy_synced(&self.path, &bak).map_err(|e| Msg::write_failed(&bak, &e))?;
                Some(bak)
            }
            _ => None,
        };
        config::save_to(&cfg, &self.path)?;
        self.cfg = cfg;
        self.config_error = None;
        self.changed = true;
        Ok(backup)
    }

    fn app_index(&self, name: Option<&str>) -> Result<usize, Msg> {
        let name = name.ok_or(Msg::NeedsApp)?;
        self.cfg
            .apps
            .iter()
            .position(|a| a.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| Msg::NoSuchApp(name.into()))
    }

    fn result(&self, id: Option<u64>, r: Result<(), Msg>) -> String {
        result(id, r.map_err(|m| m.text(self.lang)))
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

/// The backup is the user's only copy of their file: it must be on disk before config.toml is replaced.
fn copy_synced(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    let mut source = std::fs::File::open(from)?;
    let mut target = std::fs::File::create(to)?;
    std::io::copy(&mut source, &mut target)?;
    target.sync_all()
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

/// One stdin line: its text, or `Err` when it isn't UTF-8 (answered, never fatal).
type Input = Result<String, ()>;

/// Serves until stdin closes (the UI quit or crashed) or stdout is gone, then waits for running actions.
pub fn run(cfg: Config, path: PathBuf, config_error: Option<String>, lang: Lang) {
    let out = Arc::new(Mutex::new(std::io::stdout()));
    if let Some(e) = &config_error
        && !emit(&out, &to_line(json!({ "type": "config_error", "error": e })))
    {
        return;
    }
    let (tx, rx) = mpsc::channel::<Input>();
    std::thread::spawn(move || {
        let mut stdin = std::io::stdin().lock();
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match stdin.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break, // EOF, or stdin itself failed: either way the UI is gone
                Ok(_) => {
                    while buf.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
                        buf.pop();
                    }
                    let line = String::from_utf8(std::mem::take(&mut buf)).map_err(drop);
                    if tx.send(line).is_err() {
                        break;
                    }
                }
            }
        }
    });

    let mut session = Session::new(cfg, path).with_lang(lang).with_config_error(config_error);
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
            Ok(Ok(line)) => line,
            Ok(Err(())) => {
                if !emit(&out, &session.result(None, Err(Msg::NotUtf8))) {
                    break;
                }
                continue;
            }
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        match session.handle_line(&line) {
            Handled::Reply(reply) => {
                if !emit(&out, &reply) {
                    break;
                }
                // New thresholds or interval show at once, and a changed app list makes old indexes stale
                if session.take_changed() {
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
                let busy = Arc::clone(&session.busy);
                let lang = session.lang();
                actions.push(std::thread::spawn(move || {
                    let r = match (sampled, kind) {
                        (None, _) => Err(Msg::NotRunning { app: app.name.clone() }),
                        (Some(s), ActionKind::Restart) => control::restart(&s, &app),
                        (Some(s), ActionKind::Quit) => control::quit(&s),
                    };
                    Session::release(&busy, &app.name);
                    emit(&out, &result(id, r.map_err(|m| m.text(lang))));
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
    use crate::text::Lang;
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

    #[test]
    fn busy_app_rejects_a_second_action_until_the_first_is_done() {
        let mut s = Session::new(cfg(), temp_path("busy"));
        assert!(matches!(s.handle_line(r#"{"cmd":"restart","app":"Slack","id":1}"#), Handled::Action { .. }));
        let v = reply(s.handle_line(r#"{"cmd":"quit","app":"slack","id":2}"#));
        assert_eq!(v["ok"], false);
        assert_eq!(v["id"], 2);
        assert_eq!(v["error"], "Slack is already being restarted or quit");
        // Another app isn't blocked
        assert!(matches!(s.handle_line(r#"{"cmd":"quit","app":"Chrome","id":3}"#), Handled::Action { .. }));
        s.finish("Slack");
        assert!(matches!(s.handle_line(r#"{"cmd":"restart","app":"Slack","id":4}"#), Handled::Action { .. }));
    }

    #[test]
    fn save_after_a_config_error_keeps_the_broken_file_as_a_backup() {
        let path = temp_path("broken");
        let bak = path.with_extension("toml.bak");
        std::fs::write(&path, "[[apps]\nname = \"Mine\"").unwrap();
        let mut s = Session::new(cfg(), path.clone()).with_config_error(Some("line 1: bad".into()));

        let v = reply(s.handle_line(r#"{"cmd":"get_config","id":1}"#));
        assert_eq!(v["config_error"], "line 1: bad", "Settings must be able to warn before saving");

        let v = reply(s.handle_line(&json!({"cmd": "save_config", "id": 2, "config": cfg()}).to_string()));
        assert_eq!(v["ok"], true, "{v}");
        assert_eq!(v["backup"], bak.display().to_string());
        assert_eq!(std::fs::read_to_string(&bak).unwrap(), "[[apps]\nname = \"Mine\"");
        assert_eq!(config::load_from(&path).unwrap(), cfg());

        let v = reply(s.handle_line(r#"{"cmd":"get_config","id":3}"#));
        assert!(v.get("config_error").is_none(), "{v}");
        std::fs::remove_file(&path).ok();
        std::fs::remove_file(&bak).ok();
    }

    #[test]
    fn save_after_an_unreadable_config_keeps_its_exact_bytes() {
        let path = temp_path("latin1");
        let bak = path.with_extension("toml.bak");
        let original = b"[[apps]]\nname = \"Caf\xe9\"\nmatch = [\"cafe\"]\n";
        std::fs::write(&path, original).unwrap();
        let error = config::load_or_create(&path).expect_err("not UTF-8");
        let mut s = Session::new(config::default_config(), path.clone()).with_config_error(Some(error));

        let v = reply(s.handle_line(r#"{"cmd":"get_config","id":1}"#));
        assert!(v["config_error"].is_string(), "Settings must warn before saving: {v}");
        let v = reply(s.handle_line(&json!({"cmd": "save_config", "id": 2, "config": cfg()}).to_string()));
        assert_eq!(v["ok"], true, "{v}");
        assert_eq!(std::fs::read(&bak).unwrap(), original);
        std::fs::remove_file(&path).ok();
        std::fs::remove_file(&bak).ok();
    }

    #[test]
    fn save_and_reload_ask_for_a_fresh_sample() {
        let path = temp_path("fresh");
        std::fs::write(&path, "interval_secs = 600\n").unwrap();
        let mut s = Session::new(cfg(), path.clone());
        let _ = s.handle_line(r#"{"cmd":"get_config","id":1}"#);
        assert!(!s.take_changed());
        let mut faster = cfg();
        faster.interval_secs = 1;
        let _ = s.handle_line(&json!({"cmd": "save_config", "id": 2, "config": faster}).to_string());
        assert!(s.take_changed());
        assert!(!s.take_changed());
        let _ = s.handle_line(r#"{"cmd":"reload","id":3}"#);
        assert!(s.take_changed());
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn replies_in_the_language_the_shell_asked_for() {
        let mut s = Session::new(cfg(), temp_path("lang")).with_lang(Lang::Vi);
        let v = reply(s.handle_line(r#"{"cmd":"explode","id":1}"#));
        assert_eq!(v["error"], "lệnh không biết: explode");
        let mut bad = cfg();
        bad.alert_mb = 100;
        let v = reply(s.handle_line(&json!({"cmd": "save_config", "id": 2, "config": bad}).to_string()));
        assert_eq!(v["error"], "Ngưỡng báo động (100 MB) thấp hơn ngưỡng cảnh báo (1500 MB)");
    }

    #[test]
    fn duplicate_app_names_from_disk_get_distinct_names() {
        let mut c = cfg();
        c.apps[1].name = "slack".into();
        let s = Session::new(c, temp_path("dup"));
        let names: Vec<&str> = s.config().apps.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Slack", "slack (2)"]);
    }
}
