use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Runs `bloatwatch --info` against `cfg`; fails if it is still running after 5 s (the tray started instead).
fn run_info(cfg: &Path) -> (std::process::ExitStatus, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_bloatwatch"))
        .arg("--info")
        .env("BLOATWATCH_CONFIG", cfg)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("start bloatwatch --info");
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if child.try_wait().unwrap().is_some() {
            break;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("bloatwatch --info still running after 5 s");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let out = child.wait_with_output().unwrap();
    (out.status, String::from_utf8_lossy(&out.stdout).into_owned())
}

fn temp_config(tag: &str) -> PathBuf {
    let cfg = std::env::temp_dir().join(format!("bloatwatch-info-{tag}-{}.toml", std::process::id()));
    std::fs::write(&cfg, "[[apps]]\nname = \"Nothing\"\nmatch = [\"/no/such/bloatwatch-test-exe\"]\n").unwrap();
    cfg
}

#[test]
fn info_prints_version_and_exits() {
    let cfg = temp_config("version");
    let (status, stdout) = run_info(&cfg);
    std::fs::remove_file(&cfg).ok();
    assert!(status.success(), "exit status {status}");
    let expected = format!("bloatwatch {}", env!("CARGO_PKG_VERSION"));
    assert!(stdout.lines().any(|l| l == expected), "{stdout}");
}

#[test]
fn info_prints_config_path_from_env() {
    let cfg = temp_config("path");
    let (status, stdout) = run_info(&cfg);
    std::fs::remove_file(&cfg).ok();
    assert!(status.success(), "exit status {status}");
    let expected = format!("config: {}", cfg.display());
    assert!(stdout.lines().any(|l| l == expected), "{stdout}");
}
