//! The core's user-facing messages in English and Vietnamese, and which language the user's OS asks for.

use std::io::ErrorKind;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Vi,
}

impl Lang {
    /// The OS UI language: Windows' user UI language, macOS' AppleLocale, else the gettext variables.
    pub fn current() -> Self {
        if let Some(lang) = os_language() {
            return lang;
        }
        let locale = ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|k| std::env::var(k).ok())
            .find(|v| !v.is_empty());
        Self::from_locale(locale.as_deref())
    }

    /// `vi`, `vi_VN.UTF-8`, `vi-VN` or a `LANGUAGE` list starting with one of them is Vietnamese; anything else English.
    pub fn from_locale(locale: Option<&str>) -> Self {
        let first = locale.unwrap_or("").split(':').next().unwrap_or("");
        if first.to_ascii_lowercase().starts_with("vi") { Lang::Vi } else { Lang::En }
    }
}

#[cfg(windows)]
fn os_language() -> Option<Lang> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    const LANG_VIETNAMESE: u16 = 0x2A;
    // SAFETY: no arguments, returns a LANGID by value
    let langid = unsafe { GetUserDefaultUILanguage() };
    Some(if langid & 0x3FF == LANG_VIETNAMESE { Lang::Vi } else { Lang::En })
}

#[cfg(target_os = "macos")]
fn os_language() -> Option<Lang> {
    // Apps started from Finder or as login items get no LANG; the system setting is the truth
    let out = std::process::Command::new("defaults").args(["read", "-g", "AppleLocale"]).output().ok()?;
    let locale = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !locale.is_empty()).then(|| Lang::from_locale(Some(&locale)))
}

#[cfg(not(any(windows, target_os = "macos")))]
fn os_language() -> Option<Lang> {
    None
}

/// A failure the user sees: from a restart or quit, a rejected config, or a bad protocol line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Msg {
    KillFailed { count: usize, app: String },
    NoRelaunch { app: String },
    LaunchFailed { app: String, what: Option<String>, kind: ErrorKind, error: String },
    NotRunning { app: String },
    Busy { app: String },
    BadCommand(String),
    NotUtf8,
    UnknownCommand(String),
    NeedsConfig,
    InvalidConfig(String),
    NeedsApp,
    NoSuchApp(String),
    IntervalZero,
    AlertBelowWarn { alert: u64, warn: u64 },
    AppAlertBelowWarn { app: String, alert: u64, warn: u64 },
    EmptyName,
    DuplicateName(String),
    NoPatterns(String),
    CannotEncode(String),
    WriteFailed { path: String, denied: bool, error: String },
}

impl Msg {
    pub fn write_failed(path: &Path, e: &std::io::Error) -> Self {
        Msg::WriteFailed {
            path: path.display().to_string(),
            denied: e.kind() == ErrorKind::PermissionDenied,
            error: e.to_string(),
        }
    }

    /// `what` is the program or command that failed to start, shown only by the CLI.
    pub fn launch_failed(app: &str, what: Option<String>, e: &std::io::Error) -> Self {
        Msg::LaunchFailed { app: app.into(), what, kind: e.kind(), error: e.to_string() }
    }

    /// The CLI's text: Vietnamese, with a launch failure kept as the raw `program: OS error` it always printed.
    pub fn cli_text(&self) -> String {
        match self {
            Msg::LaunchFailed { what: Some(what), error, .. } => format!("{what}: {error}"),
            Msg::LaunchFailed { what: None, error, .. } => error.clone(),
            _ => self.text(Lang::Vi),
        }
    }

    pub fn text(&self, lang: Lang) -> String {
        use Lang::{En, Vi};
        match (self, lang) {
            (Msg::KillFailed { count, app }, En) => format!("{count} processes of {app} could not be killed"),
            (Msg::KillFailed { count, app }, Vi) => format!("{count} process của {app} không kill được"),
            (Msg::NoRelaunch { app }, En) => format!("Don't know how to reopen {app}: add launch_* to the config"),
            (Msg::NoRelaunch { app }, Vi) => format!("Không biết cách mở lại {app} — thêm launch_* vào config"),
            (Msg::LaunchFailed { app, kind: ErrorKind::NotFound, .. }, En) => {
                format!("Couldn't reopen {app}: the program wasn't found")
            }
            (Msg::LaunchFailed { app, kind: ErrorKind::NotFound, .. }, Vi) => {
                format!("Không mở lại được {app}: không tìm thấy chương trình")
            }
            (Msg::LaunchFailed { app, kind: ErrorKind::PermissionDenied, .. }, En) => {
                format!("Couldn't reopen {app}: no permission to start it")
            }
            (Msg::LaunchFailed { app, kind: ErrorKind::PermissionDenied, .. }, Vi) => {
                format!("Không mở lại được {app}: không có quyền chạy")
            }
            (Msg::LaunchFailed { app, .. }, En) => format!("Couldn't reopen {app}"),
            (Msg::LaunchFailed { app, .. }, Vi) => format!("Không mở lại được {app}"),
            (Msg::NotRunning { app }, En) => format!("{app} is not running"),
            (Msg::NotRunning { app }, Vi) => format!("{app} không chạy"),
            (Msg::Busy { app }, En) => format!("{app} is already being restarted or quit"),
            (Msg::Busy { app }, Vi) => format!("{app} đang được khởi động lại hoặc thoát"),
            (Msg::BadCommand(detail), En) => format!("bad command: {detail}"),
            (Msg::BadCommand(detail), Vi) => format!("lệnh không hợp lệ: {detail}"),
            (Msg::NotUtf8, En) => "bad command: not UTF-8".into(),
            (Msg::NotUtf8, Vi) => "lệnh không hợp lệ: không phải UTF-8".into(),
            (Msg::UnknownCommand(cmd), En) => format!("unknown command: {cmd}"),
            (Msg::UnknownCommand(cmd), Vi) => format!("lệnh không biết: {cmd}"),
            (Msg::NeedsConfig, En) => "save_config needs a config".into(),
            (Msg::NeedsConfig, Vi) => "save_config cần một config".into(),
            (Msg::InvalidConfig(detail), En) => format!("invalid config: {detail}"),
            (Msg::InvalidConfig(detail), Vi) => format!("config không hợp lệ: {detail}"),
            (Msg::NeedsApp, En) => "the command needs an app".into(),
            (Msg::NeedsApp, Vi) => "lệnh cần tên app".into(),
            (Msg::NoSuchApp(name), En) => format!("no app named \"{name}\" in the config"),
            (Msg::NoSuchApp(name), Vi) => format!("không có app tên \"{name}\" trong config"),
            (Msg::IntervalZero, En) => "The check interval must be at least 1 second".into(),
            (Msg::IntervalZero, Vi) => "Chu kỳ kiểm tra phải từ 1 giây".into(),
            (Msg::AlertBelowWarn { alert, warn }, En) => {
                format!("The alert threshold ({alert} MB) is below the warning threshold ({warn} MB)")
            }
            (Msg::AlertBelowWarn { alert, warn }, Vi) => {
                format!("Ngưỡng báo động ({alert} MB) thấp hơn ngưỡng cảnh báo ({warn} MB)")
            }
            (Msg::AppAlertBelowWarn { app, alert, warn }, En) => {
                format!("{app}: the alert threshold ({alert} MB) is below the warning threshold ({warn} MB)")
            }
            (Msg::AppAlertBelowWarn { app, alert, warn }, Vi) => {
                format!("{app}: ngưỡng báo động ({alert} MB) thấp hơn ngưỡng cảnh báo ({warn} MB)")
            }
            (Msg::EmptyName, En) => "An app has an empty name".into(),
            (Msg::EmptyName, Vi) => "Có app chưa đặt tên".into(),
            (Msg::DuplicateName(name), En) => format!("Two apps are named \"{name}\""),
            (Msg::DuplicateName(name), Vi) => format!("Có hai app cùng tên \"{name}\""),
            (Msg::NoPatterns(name), En) => format!("{name}: add at least one match pattern"),
            (Msg::NoPatterns(name), Vi) => format!("{name}: cần ít nhất một chuỗi khớp"),
            (Msg::CannotEncode(detail), En) => format!("Couldn't write the config: {detail}"),
            (Msg::CannotEncode(detail), Vi) => format!("Không ghi được config: {detail}"),
            (Msg::WriteFailed { path, denied: true, .. }, En) => format!("No permission to write {path}"),
            (Msg::WriteFailed { path, denied: true, .. }, Vi) => format!("Không có quyền ghi {path}"),
            (Msg::WriteFailed { path, error, .. }, En) => format!("Couldn't write {path}: {error}"),
            (Msg::WriteFailed { path, error, .. }, Vi) => format!("Không ghi được {path}: {error}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_message_has_english_and_vietnamese() {
        let all = [
            Msg::KillFailed { count: 2, app: "Teams".into() },
            Msg::NoRelaunch { app: "Teams".into() },
            Msg::NotRunning { app: "Teams".into() },
            Msg::Busy { app: "Teams".into() },
            Msg::BadCommand("x".into()),
            Msg::NotUtf8,
            Msg::UnknownCommand("x".into()),
            Msg::NeedsConfig,
            Msg::InvalidConfig("x".into()),
            Msg::NeedsApp,
            Msg::NoSuchApp("x".into()),
            Msg::IntervalZero,
            Msg::AlertBelowWarn { alert: 1, warn: 2 },
            Msg::AppAlertBelowWarn { app: "x".into(), alert: 1, warn: 2 },
            Msg::EmptyName,
            Msg::DuplicateName("x".into()),
            Msg::NoPatterns("x".into()),
            Msg::CannotEncode("x".into()),
            Msg::WriteFailed { path: "/c".into(), denied: true, error: "e".into() },
            Msg::WriteFailed { path: "/c".into(), denied: false, error: "e".into() },
            launch_failed(ErrorKind::NotFound),
            launch_failed(ErrorKind::PermissionDenied),
            launch_failed(ErrorKind::Other),
        ];
        for m in all {
            let (en, vi) = (m.text(Lang::En), m.text(Lang::Vi));
            assert!(!en.is_empty() && !vi.is_empty(), "{m:?}");
            assert_ne!(en, vi, "{m:?} is not translated");
        }
    }

    #[test]
    fn cli_kill_and_relaunch_texts_stay_as_before() {
        assert_eq!(Msg::KillFailed { count: 2, app: "Teams".into() }.text(Lang::Vi), "2 process của Teams không kill được");
        assert_eq!(
            Msg::NoRelaunch { app: "Teams".into() }.text(Lang::Vi),
            "Không biết cách mở lại Teams — thêm launch_* vào config"
        );
    }

    fn launch_failed(kind: ErrorKind) -> Msg {
        Msg::launch_failed("Teams", Some("/opt/teams/teams".into()), &std::io::Error::from(kind))
    }

    #[test]
    fn a_failed_reopen_names_the_app_in_words() {
        assert_eq!(launch_failed(ErrorKind::NotFound).text(Lang::En), "Couldn't reopen Teams: the program wasn't found");
        assert_eq!(launch_failed(ErrorKind::NotFound).text(Lang::Vi), "Không mở lại được Teams: không tìm thấy chương trình");
        assert_eq!(launch_failed(ErrorKind::PermissionDenied).text(Lang::En), "Couldn't reopen Teams: no permission to start it");
        assert_eq!(launch_failed(ErrorKind::Other).text(Lang::Vi), "Không mở lại được Teams");
        assert!(!launch_failed(ErrorKind::NotFound).text(Lang::En).contains("os error"));
    }

    #[test]
    fn cli_launch_failure_text_stays_as_before() {
        let e = std::io::Error::from(ErrorKind::NotFound);
        let m = Msg::launch_failed("Teams", Some("/opt/teams/teams".into()), &e);
        assert_eq!(m.cli_text(), format!("/opt/teams/teams: {e}"));
        assert_eq!(Msg::launch_failed("Teams", None, &e).cli_text(), e.to_string());
        assert_eq!(Msg::NotRunning { app: "Teams".into() }.cli_text(), "Teams không chạy");
    }

    #[test]
    fn permission_denied_is_said_plainly() {
        let e = std::io::Error::from(ErrorKind::PermissionDenied);
        assert_eq!(Msg::write_failed(Path::new("/c.toml"), &e).text(Lang::En), "No permission to write /c.toml");
    }
}
