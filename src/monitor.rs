use crate::config::{AppConfig, Config};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Ok,
    Warn,
    Alert,
}

#[derive(Debug, Clone)]
pub struct AppStats {
    pub name: String,
    pub mem_bytes: u64,
    /// % trên tổng CPU của máy (0–100)
    pub cpu_pct: f32,
    pub pids: Vec<Pid>,
    /// Process "gốc" của app — dùng để thoát êm và đoán lệnh mở lại
    pub main_pid: Option<Pid>,
    pub main_exe: Option<PathBuf>,
    pub level: Level,
}

impl AppStats {
    pub fn running(&self) -> bool {
        !self.pids.is_empty()
    }
}

pub struct Sampler {
    sys: System,
    ncpu: f32,
}

impl Sampler {
    pub fn new() -> Self {
        let sys = System::new().expect("không khởi tạo được sysinfo");
        let ncpu = std::thread::available_parallelism()
            .map(|n| n.get() as f32)
            .unwrap_or(1.0);
        Self { sys, ncpu }
    }

    pub fn sample(&mut self, cfg: &Config) -> Vec<AppStats> {
        self.sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_memory()
                .with_cpu()
                .with_exe(UpdateKind::OnlyIfNotSet),
        );
        let procs = self.sys.processes();

        let mut children: HashMap<Pid, Vec<Pid>> = HashMap::new();
        for (pid, p) in procs {
            if let Some(parent) = p.parent() {
                children.entry(parent).or_default().push(*pid);
            }
        }
        // Đường dẫn exe viết thường, tính một lần cho mọi app
        let exes: HashMap<Pid, String> = procs
            .iter()
            .filter_map(|(pid, p)| Some((*pid, p.exe()?.to_string_lossy().to_lowercase())))
            .collect();

        cfg.apps
            .iter()
            .map(|app| self.stats_for(app, cfg, procs, &children, &exes))
            .collect()
    }

    fn stats_for(
        &self,
        app: &AppConfig,
        cfg: &Config,
        procs: &HashMap<Pid, sysinfo::Process>,
        children: &HashMap<Pid, Vec<Pid>>,
        exes: &HashMap<Pid, String>,
    ) -> AppStats {
        let patterns: Vec<String> = app.patterns.iter().map(|s| s.to_lowercase()).collect();
        let matched: Vec<Pid> = exes
            .iter()
            .filter(|(_, exe)| patterns.iter().any(|pat| exe.contains(pat)))
            .map(|(pid, _)| *pid)
            .collect();

        // Gom process khớp + toàn bộ con cháu (WebView2, renderer, GPU process...)
        let mut group: HashSet<Pid> = HashSet::new();
        let mut queue: VecDeque<Pid> = matched.iter().copied().collect();
        while let Some(pid) = queue.pop_front() {
            if group.insert(pid) {
                if let Some(kids) = children.get(&pid) {
                    queue.extend(kids.iter().copied());
                }
            }
        }

        let (mut mem, mut cpu) = (0u64, 0f32);
        for pid in &group {
            if let Some(p) = procs.get(pid) {
                mem += p.memory();
                cpu += p.cpu_usage();
            }
        }

        // Process gốc: khớp pattern và cha của nó không nằm trong group
        let main_pid = matched
            .iter()
            .filter(|pid| {
                procs
                    .get(pid)
                    .and_then(|p| p.parent())
                    .map_or(true, |parent| !group.contains(&parent))
            })
            .max_by_key(|pid| {
                let exe = exes.get(pid).map(String::as_str).unwrap_or("");
                // macOS: exe chính của bundle chỉ có đúng một ".app/" (helper nằm trong bundle con)
                let is_bundle_main = exe.matches(".app/").count() == 1 && exe.contains(".app/contents/macos/");
                (is_bundle_main, subtree_size(**pid, children))
            })
            .copied();
        let main_exe = main_pid.and_then(|pid| procs.get(&pid)?.exe().map(PathBuf::from));

        let warn = app.warn_mb.unwrap_or(cfg.warn_mb) * 1024 * 1024;
        let alert = app.alert_mb.unwrap_or(cfg.alert_mb) * 1024 * 1024;
        let level = if mem >= alert {
            Level::Alert
        } else if mem >= warn {
            Level::Warn
        } else {
            Level::Ok
        };

        AppStats {
            name: app.name.clone(),
            mem_bytes: mem,
            cpu_pct: cpu / self.ncpu,
            pids: group.into_iter().collect(),
            main_pid,
            main_exe,
            level,
        }
    }
}

fn subtree_size(root: Pid, children: &HashMap<Pid, Vec<Pid>>) -> usize {
    let mut n = 0;
    let mut stack = vec![root];
    let mut seen = HashSet::new();
    while let Some(pid) = stack.pop() {
        if seen.insert(pid) {
            n += 1;
            if let Some(kids) = children.get(&pid) {
                stack.extend(kids);
            }
        }
    }
    n
}

pub fn fmt_mem(bytes: u64) -> String {
    let mb = bytes as f64 / 1024.0 / 1024.0;
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0)
    } else {
        format!("{:.0} MB", mb)
    }
}
