//! Process enumeration + helpers. No safe-list — every PID is fair game.

use rand::RngExt;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, Signal, System};

#[derive(Clone, Debug)]
pub struct Proc {
    pub pid: u32,
    pub name: String,
    pub infected: bool,
}

/// Map anything outside printable ASCII to `?`. Elevated consoles can mangle
/// Unicode; we still call `SetConsoleOutputCP(65001)`, but defence in depth.
pub fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c == ' ' || (c > ' ' && c <= '~') {
                c
            } else {
                '?'
            }
        })
        .collect()
}

pub fn collect(sys: &mut System, mcafee: bool) -> Vec<Proc> {
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing(),
    );
    let me = std::process::id();
    let mut out: Vec<Proc> = sys
        .processes()
        .iter()
        .filter_map(|(pid, p)| {
            let pid = pid.as_u32();
            if pid == me || pid == 0 {
                return None;
            }
            Some(Proc {
                pid,
                name: sanitize(&p.name().to_string_lossy()),
                infected: false,
            })
        })
        .collect();
    out.sort_by_key(|p| p.pid);

    if mcafee && !out.is_empty() {
        // sprinkle "infected" markers on ~4% of procs (worth 5x payout)
        let n = (out.len() / 25).max(1).min(out.len());
        let mut rng = rand::rng();
        for _ in 0..n {
            let i: usize = rng.random_range(0..out.len());
            out[i].infected = true;
        }
    }
    out
}

/// Like collect but with norton active (doubles infected spawn rate).
pub fn collect_with_norton(sys: &mut System, norton: bool) -> Vec<Proc> {
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing(),
    );
    let me = std::process::id();
    let mut out: Vec<Proc> = sys
        .processes()
        .iter()
        .filter_map(|(pid, p)| {
            let pid = pid.as_u32();
            if pid == me || pid == 0 { return None; }
            Some(Proc { pid, name: sanitize(&p.name().to_string_lossy()), infected: false })
        })
        .collect();
    out.sort_by_key(|p| p.pid);
    if !out.is_empty() {
        let rate = if norton { 8usize } else { 25usize };
        let n = (out.len() / rate).max(1).min(out.len());
        let mut rng = rand::rng();
        for _ in 0..n {
            let i: usize = rng.random_range(0..out.len());
            out[i].infected = true;
        }
    }
    out
}

pub fn kill(sys: &System, pid: u32, name: &str) -> (bool, String) {
    let n = sanitize(name);
    match sys.process(Pid::from_u32(pid)) {
        Some(p) if p.kill_with(Signal::Kill).unwrap_or(false) || p.kill() => {
            (true, format!("TERMINATED  PID {pid}  {n}"))
        }
        Some(_) => (false, format!("kill failed  PID {pid}  {n}")),
        None => (false, format!("PID {pid} already gone")),
    }
}
