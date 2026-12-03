//! Thoát / khởi động lại app. Tất cả hàm ở đây là blocking — gọi trong thread riêng.

use crate::config::AppConfig;
use crate::monitor::AppStats;
use crate::text::Msg;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System};

const GRACEFUL_TIMEOUT: Duration = Duration::from_secs(8);

pub fn restart(stats: &AppStats, app: &AppConfig) -> Result<(), Msg> {
    // Chốt lệnh mở lại TRƯỚC khi kill, vì sau đó không còn process để hỏi đường dẫn
    let launch = launch_command(stats, app)?;
    quit(stats)?;
    std::thread::sleep(Duration::from_millis(800));
    launch()
}

pub fn quit(stats: &AppStats) -> Result<(), Msg> {
    if stats.pids.is_empty() {
        return Ok(());
    }
    request_graceful_quit(stats);

    let deadline = Instant::now() + GRACEFUL_TIMEOUT;
    while Instant::now() < deadline {
        if alive(&stats.pids).is_empty() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    // Hết kiên nhẫn: kill cứng những process còn sót
    force_kill(&stats.pids);
    let mut left = alive(&stats.pids);
    for _ in 0..10 {
        if left.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(300));
        left = alive(&stats.pids);
    }
    if left.is_empty() {
        Ok(())
    } else {
        Err(Msg::KillFailed { count: left.len(), app: stats.name.clone() })
    }
}

fn alive(pids: &[Pid]) -> Vec<Pid> {
    let Ok(mut sys) = System::new() else { return vec![] };
    sys.refresh_processes_specifics(ProcessesToUpdate::Some(pids), true, ProcessRefreshKind::nothing());
    // Zombie đã chết thật, chỉ chờ process cha dọn — không tính là còn sống
    pids.iter()
        .copied()
        .filter(|pid| sys.process(*pid).is_some_and(|p| p.status() != ProcessStatus::Zombie))
        .collect()
}

fn force_kill(pids: &[Pid]) {
    let Ok(mut sys) = System::new() else { return };
    sys.refresh_processes_specifics(ProcessesToUpdate::Some(pids), true, ProcessRefreshKind::nothing());
    for pid in pids {
        if let Some(p) = sys.process(*pid) {
            p.kill();
        }
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
/// macOS: "/Applications/Foo.app/Contents/MacOS/Foo" -> "/Applications/Foo.app"
fn bundle_path(exe: &Path) -> Option<PathBuf> {
    let s = exe.to_string_lossy();
    let idx = s.find(".app/")?;
    Some(PathBuf::from(&s[..idx + 4]))
}

#[cfg(target_os = "macos")]
fn request_graceful_quit(stats: &AppStats) {
    // Ưu tiên quit qua AppleScript (giống Cmd+Q), app được lưu trạng thái đàng hoàng
    let bundle_id = stats
        .main_exe
        .as_deref()
        .and_then(bundle_path)
        .and_then(|b| {
            let out = Command::new("defaults")
                .arg("read")
                .arg(b.join("Contents/Info"))
                .arg("CFBundleIdentifier")
                .output()
                .ok()?;
            let id = String::from_utf8_lossy(&out.stdout).trim().to_string();
            (!id.is_empty()).then_some(id)
        });
    match bundle_id {
        Some(id) => {
            let _ = Command::new("osascript")
                .arg("-e")
                .arg(format!("tell application id \"{id}\" to quit"))
                .status();
        }
        None => sigterm(stats),
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn request_graceful_quit(stats: &AppStats) {
    sigterm(stats);
}

#[cfg(unix)]
fn sigterm(stats: &AppStats) {
    if let Some(pid) = stats.main_pid {
        let _ = Command::new("kill").arg("-TERM").arg(pid.to_string()).status();
    }
}

#[cfg(windows)]
fn request_graceful_quit(stats: &AppStats) {
    // taskkill không có /F = gửi WM_CLOSE. App hay thu xuống tray thì sẽ bị force kill sau timeout.
    if let Some(pid) = stats.main_pid {
        let _ = hidden(Command::new("taskkill").args(["/PID", &pid.to_string(), "/T"])).status();
    }
}

#[cfg(windows)]
fn hidden(cmd: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW)
}

type Launcher = Box<dyn FnOnce() -> Result<(), Msg> + Send>;

fn launch_command(stats: &AppStats, app: &AppConfig) -> Result<Launcher, Msg> {
    let name = stats.name.clone();
    if let Some(cmd) = app.launch_override() {
        let cmd = cmd.to_string();
        return Ok(Box::new(move || run_shell(&name, &cmd)));
    }
    let exe = stats
        .main_exe
        .clone()
        .ok_or_else(|| Msg::NoRelaunch { app: stats.name.clone() })?;

    #[cfg(target_os = "macos")]
    if let Some(bundle) = bundle_path(&exe) {
        // -g: mở nền, không giật focus khỏi việc đang làm
        return Ok(Box::new(move || {
            detached(Command::new("open").arg("-g").arg(&bundle))
                .spawn()
                .map(drop)
                .map_err(|e| Msg::launch_failed(&name, None, &e))
        }));
    }
    Ok(Box::new(move || {
        detached(&mut Command::new(&exe))
            .spawn()
            .map(drop)
            .map_err(|e| Msg::launch_failed(&name, Some(exe.display().to_string()), &e))
    }))
}

/// Under `--serve` stdin and stdout are the protocol: a reopened app must not inherit them.
fn detached(cmd: &mut Command) -> &mut Command {
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
}

fn run_shell(app: &str, cmd: &str) -> Result<(), Msg> {
    #[cfg(windows)]
    let child = detached(hidden(Command::new("cmd").args(["/C", cmd]))).spawn();
    #[cfg(not(windows))]
    let child = detached(Command::new("sh").args(["-c", cmd])).spawn();
    child.map(drop).map_err(|e| Msg::launch_failed(app, Some(cmd.into()), &e))
}

pub fn open_path(path: &Path) {
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg("-t").arg(path).spawn();
    #[cfg(windows)]
    let _ = Command::new("notepad").arg(path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = Command::new("xdg-open").arg(path).spawn();
}
