use crate::text::Msg;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Config {
    /// Chu kỳ lấy mẫu (giây)
    #[serde(default = "default_interval")]
    pub interval_secs: u64,
    /// Ngưỡng vàng mặc định (MB)
    #[serde(default = "default_warn")]
    pub warn_mb: u64,
    /// Ngưỡng đỏ mặc định (MB) — vượt ngưỡng này sẽ có notification
    #[serde(default = "default_alert")]
    pub alert_mb: u64,
    #[serde(default)]
    pub apps: Vec<AppConfig>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct AppConfig {
    pub name: String,
    /// Chuỗi con (không phân biệt hoa thường) trong đường dẫn file thực thi.
    /// Process khớp + toàn bộ process con của nó được tính là một app.
    #[serde(rename = "match")]
    pub patterns: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warn_mb: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alert_mb: Option<u64>,
    /// Lệnh mở lại app (chạy qua `sh -c` / `cmd /C`). Bỏ trống thì tự đoán.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch_macos: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch_windows: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch_linux: Option<String>,
}

impl AppConfig {
    pub fn launch_override(&self) -> Option<&str> {
        #[cfg(target_os = "macos")]
        return self.launch_macos.as_deref();
        #[cfg(target_os = "windows")]
        return self.launch_windows.as_deref();
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        return self.launch_linux.as_deref();
    }
}

fn default_interval() -> u64 {
    10
}
fn default_warn() -> u64 {
    1500
}
fn default_alert() -> u64 {
    2500
}

pub const DEFAULT_CONFIG: &str = include_str!("../../config.example.toml");

pub fn config_path() -> PathBuf {
    if let Some(p) = std::env::var_os("BLOATWATCH_CONFIG") {
        return PathBuf::from(p);
    }
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("bloatwatch")
        .join("config.toml")
}

/// Đọc config; lần chạy đầu sẽ ghi file mặc định ra đĩa để user chỉnh.
pub fn load() -> Result<Config, String> {
    load_or_create(&config_path())
}

/// Only a missing file means the defaults: any other read error is reported, so a save keeps the file as a backup.
pub fn load_or_create(path: &Path) -> Result<Config, String> {
    if !path.exists() {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, DEFAULT_CONFIG);
    }
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&text, path),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => parse(DEFAULT_CONFIG, path),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

pub fn load_from(path: &Path) -> Result<Config, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse(&text, path)
}

fn parse(text: &str, path: &Path) -> Result<Config, String> {
    toml::from_str(text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Rejects a config the monitor can't use; the message names the offending app or key.
pub fn validate(cfg: &Config) -> Result<(), Msg> {
    if cfg.interval_secs == 0 {
        return Err(Msg::IntervalZero);
    }
    if cfg.alert_mb < cfg.warn_mb {
        return Err(Msg::AlertBelowWarn { alert: cfg.alert_mb, warn: cfg.warn_mb });
    }
    let mut names = std::collections::HashSet::new();
    for app in &cfg.apps {
        let name = app.name.trim();
        if name.is_empty() {
            return Err(Msg::EmptyName);
        }
        if !names.insert(name.to_lowercase()) {
            return Err(Msg::DuplicateName(name.into()));
        }
        if app.patterns.is_empty() || app.patterns.iter().any(|p| p.trim().is_empty()) {
            return Err(Msg::NoPatterns(name.into()));
        }
        let warn = app.warn_mb.unwrap_or(cfg.warn_mb);
        let alert = app.alert_mb.unwrap_or(cfg.alert_mb);
        if alert < warn {
            return Err(Msg::AppAlertBelowWarn { app: name.into(), alert, warn });
        }
    }
    Ok(())
}

/// Names act as ids in `--serve`: an existing config.toml with two apps of one name (it still loads, Constitution VI)
/// gets `Name (2)` for the later one, which a save then keeps.
pub fn dedupe_names(cfg: &mut Config) {
    let mut seen = std::collections::HashSet::new();
    for app in &mut cfg.apps {
        let base = app.name.clone();
        let mut n = 2;
        while !seen.insert(app.name.trim().to_lowercase()) {
            app.name = format!("{base} ({n})");
            n += 1;
        }
    }
}

/// Validates, then replaces the file through a synced temp file so a crash or power loss never leaves it half
/// written. A symlinked config.toml stays a symlink: its target is replaced.
pub fn save_to(cfg: &Config, path: &Path) -> Result<(), Msg> {
    validate(cfg)?;
    let text = toml::to_string(cfg).map_err(|e| Msg::CannotEncode(e.to_string()))?;
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    // Unique per process: two cores saving at once never share a temp file
    let tmp = target.with_extension(format!("toml.{}.tmp", std::process::id()));
    let written = (|| {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, &target)?;
        #[cfg(unix)]
        if let Some(dir) = target.parent() {
            std::fs::File::open(dir)?.sync_all()?;
        }
        Ok::<(), std::io::Error>(())
    })();
    written.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        Msg::write_failed(path, &e)
    })
}

pub fn default_config() -> Config {
    toml::from_str(DEFAULT_CONFIG).expect("config mặc định phải hợp lệ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_config_parses() {
        let cfg = default_config();
        assert!(!cfg.apps.is_empty());
        let chrome = cfg.apps.iter().find(|a| a.name == "Google Chrome").unwrap();
        assert_eq!((chrome.warn_mb, chrome.alert_mb), (Some(3000), Some(6000)));
        assert!(cfg.apps.iter().all(|a| !a.patterns.is_empty()));
    }

    #[test]
    fn defaults_apply_when_missing() {
        let cfg: Config = toml::from_str("[[apps]]\nname = \"X\"\nmatch = [\"x\"]\n").unwrap();
        assert_eq!((cfg.interval_secs, cfg.warn_mb, cfg.alert_mb), (10, 1500, 2500));
        assert_eq!(cfg.apps[0].warn_mb, None);

        let empty: Config = toml::from_str("").unwrap();
        assert!(empty.apps.is_empty());
    }

    fn temp_config(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("bloatwatch-load-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("config.toml")
    }

    #[test]
    fn a_missing_config_is_created_with_the_defaults() {
        let path = temp_config("missing");
        assert_eq!(load_or_create(&path).unwrap(), default_config());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), DEFAULT_CONFIG);
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn a_config_that_is_not_utf8_is_an_error_not_the_defaults() {
        let path = temp_config("latin1");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"[[apps]]\nname = \"Caf\xe9\"\n").unwrap();
        assert!(load_or_create(&path).is_err(), "a save would replace the user's file with the defaults");
        assert_eq!(std::fs::read(&path).unwrap(), b"[[apps]]\nname = \"Caf\xe9\"\n", "the file is left alone");
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[cfg(unix)]
    #[test]
    fn save_through_a_symlink_keeps_the_symlink() {
        let dir = std::env::temp_dir().join(format!("bloatwatch-symlink-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let real = dir.join("real.toml");
        let link = dir.join("config.toml");
        std::fs::write(&real, "").unwrap();
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&real, &link).unwrap();

        save_to(&default_config(), &link).unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(load_from(&real).unwrap(), default_config());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "no temp file left behind");
        std::fs::remove_dir_all(&dir).ok();
    }
}
