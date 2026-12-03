use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[test]
fn serve_exits_when_stdin_closes() {
    let cfg = std::env::temp_dir().join(format!("bloatwatch-serve-cli-{}.toml", std::process::id()));
    std::fs::write(
        &cfg,
        "interval_secs = 1\n[[apps]]\nname = \"Nothing\"\nmatch = [\"/no/such/bloatwatch-test-exe\"]\n",
    )
    .unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_bloatwatch"))
        .arg("--serve")
        .env("BLOATWATCH_CONFIG", &cfg)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("start bloatwatch --serve");

    // Read lines on a thread so a binary that never writes can't hang the test
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let first = rx.recv_timeout(Duration::from_secs(5));
    let Ok(Ok(first)) = first else {
        let _ = child.kill();
        let _ = child.wait();
        std::fs::remove_file(&cfg).ok();
        panic!("no snapshot line from --serve within 5 s");
    };
    assert!(first.contains(r#""type":"snapshot""#), "{first}");

    drop(child.stdin.take());
    let deadline = Instant::now() + Duration::from_secs(3);
    let status = loop {
        if let Some(st) = child.try_wait().unwrap() {
            break Some(st);
        }
        if Instant::now() > deadline {
            break None;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    if status.is_none() {
        let _ = child.kill();
        let _ = child.wait();
    }
    std::fs::remove_file(&cfg).ok();
    let status = status.expect("--serve still running 3 s after its stdin closed");
    assert!(status.success(), "exit status {status}");
}
