use serde::{Deserialize, Serialize};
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
    let path = config_path();
    if !path.exists() {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&path, DEFAULT_CONFIG);
    }
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| DEFAULT_CONFIG.to_string());
    parse(&text, &path)
}

pub fn load_from(path: &Path) -> Result<Config, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse(&text, path)
}

fn parse(text: &str, path: &Path) -> Result<Config, String> {
    toml::from_str(text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Rejects a config the monitor can't use; the message names the offending app or key.
pub fn validate(cfg: &Config) -> Result<(), String> {
    if cfg.interval_secs == 0 {
        return Err("interval_secs must be at least 1".into());
    }
    if cfg.alert_mb < cfg.warn_mb {
        return Err(format!("alert_mb ({}) is below warn_mb ({})", cfg.alert_mb, cfg.warn_mb));
    }
    let mut names = std::collections::HashSet::new();
    for app in &cfg.apps {
        let name = app.name.trim();
        if name.is_empty() {
            return Err("an app has an empty name".into());
        }
        if !names.insert(name.to_lowercase()) {
            return Err(format!("two apps are named \"{name}\""));
        }
        if app.patterns.is_empty() || app.patterns.iter().any(|p| p.trim().is_empty()) {
            return Err(format!("{name}: match needs at least one non-empty pattern"));
        }
        let warn = app.warn_mb.unwrap_or(cfg.warn_mb);
        let alert = app.alert_mb.unwrap_or(cfg.alert_mb);
        if alert < warn {
            return Err(format!("{name}: alert_mb ({alert}) is below warn_mb ({warn})"));
        }
    }
    Ok(())
}

/// Validates, then replaces the file through a temp file so a crash never leaves it half-written.
pub fn save_to(cfg: &Config, path: &Path) -> Result<(), String> {
    validate(cfg)?;
    let text = toml::to_string(cfg).map_err(|e| format!("cannot write config: {e}"))?;
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, text)
        .and_then(|()| std::fs::rename(&tmp, path))
        .map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("{}: {e}", path.display())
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
}
