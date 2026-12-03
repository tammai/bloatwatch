use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

struct Serve {
    child: Child,
    lines: Receiver<String>,
    cfg: std::path::PathBuf,
}

impl Serve {
    fn start(tag: &str, args: &[&str]) -> Self {
        let cfg = std::env::temp_dir().join(format!("bloatwatch-serve-input-{}-{tag}.toml", std::process::id()));
        std::fs::write(&cfg, "interval_secs = 60\n[[apps]]\nname = \"Nothing\"\nmatch = [\"/no/such/exe\"]\n").unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_bloatwatch"))
            .arg("--serve")
            .args(args)
            .env("BLOATWATCH_CONFIG", &cfg)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("start bloatwatch --serve");
        let stdout = child.stdout.take().unwrap();
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Serve { child, lines, cfg }
    }

    fn send(&mut self, bytes: &[u8]) {
        let stdin = self.child.stdin.as_mut().unwrap();
        stdin.write_all(bytes).unwrap();
        stdin.flush().unwrap();
    }

    /// The next `result` line, skipping snapshots.
    fn result(&self) -> serde_json::Value {
        loop {
            let line = self.lines.recv_timeout(Duration::from_secs(5)).expect("a reply within 5 s");
            let v: serde_json::Value = serde_json::from_str(&line).unwrap();
            if v["type"] == "result" {
                return v;
            }
        }
    }
}

impl Drop for Serve {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        std::fs::remove_file(&self.cfg).ok();
    }
}

#[test]
fn a_line_that_is_not_utf8_gets_an_error_and_the_core_keeps_serving() {
    let mut serve = Serve::start("utf8", &["--lang", "en"]);
    serve.send(b"\xff\xfe{\"cmd\":\"get_config\"}\n");
    let v = serve.result();
    assert_eq!(v["ok"], false, "{v}");
    assert_eq!(v["error"], "bad command: not UTF-8");

    serve.send(b"{\"cmd\":\"get_config\",\"id\":2}\n");
    let v = serve.result();
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(v["id"], 2);
}

#[test]
fn lang_vi_makes_the_replies_vietnamese() {
    let mut serve = Serve::start("vi", &["--lang", "vi"]);
    serve.send(b"{\"cmd\":\"explode\",\"id\":1}\n");
    assert_eq!(serve.result()["error"], "lệnh không biết: explode");
}
