use crate::config::{AppConfig, Config};
use std::collections::{HashMap, HashSet, VecDeque};
use serde::Serialize;
use std::path::PathBuf;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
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

impl Default for Sampler {
    fn default() -> Self {
        Self::new()
    }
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

    /// Distinct executable paths seen at the last sample, for picking an app to watch.
    pub fn exe_paths(&self) -> Vec<String> {
        let mut paths: Vec<String> = self
            .sys
            .processes()
            .values()
            .filter_map(|p| Some(p.exe()?.to_string_lossy().into_owned()))
            .collect();
        paths.sort();
        paths.dedup();
        paths
    }

    fn stats_for(
        &self,
        app: &AppConfig,
        cfg: &Config,
        procs: &HashMap<Pid, sysinfo::Process>,
        children: &HashMap<Pid, Vec<Pid>>,
        exes: &HashMap<Pid, String>,
    ) -> AppStats {
        let matched = matching_pids(exes, &app.patterns);
        let group = collect_group(&matched, children);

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
                    .is_none_or(|parent| !group.contains(&parent))
            })
            .max_by_key(|pid| {
                let exe = exes.get(pid).map(String::as_str).unwrap_or("");
                // macOS: exe chính của bundle chỉ có đúng một ".app/" (helper nằm trong bundle con)
                let is_bundle_main = exe.matches(".app/").count() == 1 && exe.contains(".app/contents/macos/");
                (is_bundle_main, subtree_size(**pid, children))
            })
            .copied();
        let main_exe = main_pid.and_then(|pid| procs.get(&pid)?.exe().map(PathBuf::from));

        let level = level_for(
            mem,
            app.warn_mb.unwrap_or(cfg.warn_mb),
            app.alert_mb.unwrap_or(cfg.alert_mb),
        );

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

/// Pids whose lowercased exe path (as in `exes`) contains any pattern, case-insensitively.
fn matching_pids(exes: &HashMap<Pid, String>, patterns: &[String]) -> Vec<Pid> {
    let patterns: Vec<String> = patterns.iter().map(|s| s.to_lowercase()).collect();
    exes.iter()
        .filter(|(_, exe)| patterns.iter().any(|pat| exe.contains(pat)))
        .map(|(pid, _)| *pid)
        .collect()
}

/// The matched pids plus all their descendants (WebView2, renderer, GPU process...).
fn collect_group(matched: &[Pid], children: &HashMap<Pid, Vec<Pid>>) -> HashSet<Pid> {
    let mut group: HashSet<Pid> = HashSet::new();
    let mut queue: VecDeque<Pid> = matched.iter().copied().collect();
    while let Some(pid) = queue.pop_front() {
        if group.insert(pid)
            && let Some(kids) = children.get(&pid)
        {
            queue.extend(kids.iter().copied());
        }
    }
    group
}

fn level_for(mem_bytes: u64, warn_mb: u64, alert_mb: u64) -> Level {
    const MB: u64 = 1024 * 1024;
    if mem_bytes >= alert_mb * MB {
        Level::Alert
    } else if mem_bytes >= warn_mb * MB {
        Level::Warn
    } else {
        Level::Ok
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

#[cfg(test)]
mod tests {
    use super::*;

    fn pid(n: usize) -> Pid {
        Pid::from(n)
    }

    fn sorted(mut v: Vec<Pid>) -> Vec<Pid> {
        v.sort();
        v
    }

    #[test]
    fn matching_is_case_insensitive_substring() {
        let exes: HashMap<Pid, String> = [
            (1, "/applications/slack.app/contents/macos/slack"),
            (2, r"c:\program files\slack\slack.exe"),
            (3, "/applications/discord.app/contents/macos/discord"),
            (4, "/usr/bin/zsh"),
        ]
        .into_iter()
        .map(|(n, s)| (pid(n), s.to_string()))
        .collect();
        let patterns = vec!["Slack.app/".to_string(), r"\SLACK.exe".to_string()];

        assert_eq!(sorted(matching_pids(&exes, &patterns)), vec![pid(1), pid(2)]);
        assert!(matching_pids(&exes, &["Teams".to_string()]).is_empty());
    }

    #[test]
    fn group_includes_all_descendants() {
        // 1 -> 2 -> 3 -> 4, 1 -> 5; 9 -> 10 unrelated; 20 <-> 21 cycle
        let children: HashMap<Pid, Vec<Pid>> = [
            (1, vec![2, 5]),
            (2, vec![3]),
            (3, vec![4]),
            (9, vec![10]),
            (20, vec![21]),
            (21, vec![20]),
        ]
        .into_iter()
        .map(|(p, kids)| (pid(p), kids.into_iter().map(pid).collect()))
        .collect();

        let group = collect_group(&[pid(1)], &children);
        assert_eq!(sorted(group.into_iter().collect()), vec![pid(1), pid(2), pid(3), pid(4), pid(5)]);

        let cyclic = collect_group(&[pid(20)], &children);
        assert_eq!(sorted(cyclic.into_iter().collect()), vec![pid(20), pid(21)]);

        assert!(collect_group(&[], &children).is_empty());
    }

    #[test]
    fn level_thresholds_are_inclusive() {
        const MB: u64 = 1024 * 1024;
        assert_eq!(level_for(1499 * MB, 1500, 2500), Level::Ok);
        assert_eq!(level_for(1500 * MB, 1500, 2500), Level::Warn);
        assert_eq!(level_for(2500 * MB - 1, 1500, 2500), Level::Warn);
        assert_eq!(level_for(2500 * MB, 1500, 2500), Level::Alert);
        assert_eq!(level_for(0, 1500, 2500), Level::Ok);
    }

    #[test]
    fn fmt_mem_units() {
        const MB: u64 = 1024 * 1024;
        assert_eq!(fmt_mem(25 * MB), "25 MB");
        assert_eq!(fmt_mem(1023 * MB), "1023 MB");
        assert_eq!(fmt_mem(1024 * MB), "1.0 GB");
        assert_eq!(fmt_mem(2253 * MB), "2.2 GB");
    }
}
