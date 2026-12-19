use std::io::Read;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

/// Runs `bloatwatch --version`, killing it after 5 s so a binary that starts the tray instead can't hang the test.
fn run_version(cfg: &Path) -> (Option<ExitStatus>, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_bloatwatch"))
        .arg("--version")
        .env("BLOATWATCH_CONFIG", cfg)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .expect("run bloatwatch --version");
    let deadline = Instant::now() + Duration::from_secs(5);
    let status = loop {
        if let Some(st) = child.try_wait().unwrap() {
            break Some(st);
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let mut stdout = String::new();
    child.stdout.take().unwrap().read_to_string(&mut stdout).unwrap();
    (status, stdout)
}

#[test]
fn version_prints_name_and_cargo_version() {
    let dir = std::env::temp_dir().join(format!("bloatwatch-version-ac1-{}", std::process::id()));
    let (status, stdout) = run_version(&dir.join("config.toml"));
    let _ = std::fs::remove_dir_all(&dir);
    let status = status.expect("--version still running after 5 s");
    assert!(status.success(), "exit status {status}");
    assert_eq!(stdout, format!("bloatwatch {}\n", env!("CARGO_PKG_VERSION")));
}

#[test]
fn version_does_not_create_config() {
    let dir = std::env::temp_dir().join(format!("bloatwatch-version-ac2-{}", std::process::id()));
    let cfg = dir.join("config.toml");
    let _ = std::fs::remove_dir_all(&dir);
    let (status, _) = run_version(&cfg);
    let created = cfg.exists();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(status.is_some_and(|s| s.success()), "--version did not exit cleanly: {status:?}");
    assert!(!created, "--version created {}", cfg.display());
}
