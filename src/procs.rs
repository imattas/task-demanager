//! Process enumeration + helpers. No safe-list: every PID except this game is fair game.

use rand::RngExt;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, Signal, System};

#[cfg(any(windows, unix))]
use std::process::Command;

#[cfg(all(unix, not(windows)))]
use std::{fs::OpenOptions, io::Write};

#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::Threading::{
        OpenProcess, PROCESS_ALL_ACCESS, PROCESS_QUERY_INFORMATION,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, PROCESS_SYNCHRONIZE,
        PROCESS_TERMINATE, TerminateProcess,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecialTarget {
    Bsod,
    SoftBrick,
    ProcessBlackout,
}

impl SpecialTarget {
    pub fn base_payout(self) -> f64 {
        match self {
            SpecialTarget::Bsod => 750.0,
            SpecialTarget::SoftBrick => 1_250.0,
            SpecialTarget::ProcessBlackout => 1_500.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Proc {
    pub pid: u32,
    pub name: String,
    pub infected: bool,
    pub critical: bool,
    pub special: Option<SpecialTarget>,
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
    let infected_rate = mcafee.then_some(25);
    collect_inner(sys, infected_rate)
}

/// Like collect but with norton active (doubles infected spawn rate).
pub fn collect_with_norton(sys: &mut System, norton: bool) -> Vec<Proc> {
    let rate = if norton { 8 } else { 25 };
    collect_inner(sys, Some(rate))
}

fn collect_inner(sys: &mut System, infected_rate: Option<usize>) -> Vec<Proc> {
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    let me = std::process::id();
    let mut out: Vec<Proc> = sys
        .processes()
        .iter()
        .filter_map(|(pid, p)| {
            let pid = pid.as_u32();
            if pid == me || pid == 0 {
                return None;
            }
            let name = sanitize(&p.name().to_string_lossy());
            Some(Proc {
                pid,
                critical: is_critical_target(pid, &name),
                name,
                infected: false,
                special: None,
            })
        })
        .collect();
    out.sort_by_key(|p| p.pid);

    if let Some(rate) = infected_rate {
        // Sprinkle "infected" markers on some procs. Norton makes this much worse.
        let n = (out.len() / rate).max(1).min(out.len());
        let mut rng = rand::rng();
        for _ in 0..n {
            let i: usize = rng.random_range(0..out.len());
            out[i].infected = true;
        }
    }
    out
}

fn compact_name(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    let file = lower.rsplit(['\\', '/']).next().unwrap_or(&lower);
    let stem = file.strip_suffix(".exe").unwrap_or(file);
    stem.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

pub fn is_critical_target(pid: u32, name: &str) -> bool {
    if pid <= 8 {
        return true;
    }

    const HIGH_RISK_NAMES: &[&str] = &[
        "cmd",
        "conhost",
        "csrss",
        "dbusdaemon",
        "dockerd",
        "dwm",
        "explorer",
        "fontdrvhost",
        "init",
        "kernel_task",
        "kerneltask",
        "launchd",
        "login",
        "loginwindow",
        "logonui",
        "lsaiso",
        "lsass",
        "memorycompression",
        "networkmanager",
        "openconsole",
        "powershell",
        "pwsh",
        "registry",
        "securesystem",
        "services",
        "sihost",
        "smss",
        "sshd",
        "svchost",
        "system",
        "systemd",
        "systemidleprocess",
        "systeminterrupts",
        "taskhostw",
        "userinit",
        "wininit",
        "winload",
        "winlogon",
        "winresume",
        "windowserver",
        "windowsterminal",
        "wt",
    ];

    let compact = compact_name(name);
    HIGH_RISK_NAMES.iter().any(|n| *n == compact)
}

pub fn append_special_targets(procs: &mut Vec<Proc>, bsod: bool, soft_brick: bool, blackout: bool) {
    if bsod {
        procs.push(special_proc(
            SpecialTarget::Bsod,
            "!!! BSOD / KERNEL PANIC WEDGE",
        ));
    }
    if soft_brick {
        procs.push(special_proc(
            SpecialTarget::SoftBrick,
            "!!! SOFT-BRICK / FORCE-REBOOT WEDGE",
        ));
    }
    if blackout {
        procs.push(special_proc(
            SpecialTarget::ProcessBlackout,
            "!!! PROCESS BLACKOUT WEDGE",
        ));
    }
}

fn special_proc(kind: SpecialTarget, name: &'static str) -> Proc {
    Proc {
        pid: 0,
        name: name.to_string(),
        infected: false,
        critical: true,
        special: Some(kind),
    }
}

pub fn fire(sys: &System, target: &Proc) -> (bool, String) {
    match target.special {
        Some(kind) => trigger_special(sys, kind),
        None => kill(sys, target.pid, &target.name),
    }
}

pub fn kill(sys: &System, pid: u32, name: &str) -> (bool, String) {
    let n = sanitize(name);

    #[cfg(windows)]
    let platform_failure = match terminate_windows(pid) {
        Ok(method) => {
            return (true, format!("TERMINATED  PID {pid}  {n}  [{method}]"));
        }
        Err(e) => Some(e),
    };

    #[cfg(all(unix, not(windows)))]
    let platform_failure = match terminate_unix(pid) {
        Ok(method) => {
            return (true, format!("TERMINATED  PID {pid}  {n}  [{method}]"));
        }
        Err(e) => Some(e),
    };

    #[cfg(not(any(windows, unix)))]
    let platform_failure: Option<String> = None;

    match sys.process(Pid::from_u32(pid)) {
        Some(p) if p.kill_with(Signal::Kill).unwrap_or(false) || p.kill() => {
            let suffix = platform_failure
                .as_deref()
                .map(|e| format!("  [sysinfo fallback; {e}]"))
                .unwrap_or_default();
            (true, format!("TERMINATED  PID {pid}  {n}{suffix}"))
        }
        Some(_) => {
            let suffix = platform_failure
                .as_deref()
                .map(|e| format!("  [{e}]"))
                .unwrap_or_default();
            (false, format!("kill failed  PID {pid}  {n}{suffix}"))
        }
        None => (false, format!("PID {pid} already gone")),
    }
}

#[cfg(windows)]
fn terminate_windows(pid: u32) -> Result<&'static str, String> {
    let mut direct_errors = Vec::new();
    let access_attempts = [
        ("PROCESS_ALL_ACCESS", PROCESS_ALL_ACCESS),
        (
            "TERMINATE|QUERY|SET|SYNCHRONIZE",
            PROCESS_TERMINATE
                | PROCESS_QUERY_INFORMATION
                | PROCESS_QUERY_LIMITED_INFORMATION
                | PROCESS_SET_INFORMATION
                | PROCESS_SYNCHRONIZE,
        ),
        (
            "TERMINATE|QUERY_LIMITED",
            PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
        ),
        ("PROCESS_TERMINATE", PROCESS_TERMINATE),
    ];

    for (label, access) in access_attempts {
        let err = unsafe {
            let handle = OpenProcess(access, 0, pid);
            if handle.is_null() {
                std::io::Error::last_os_error().to_string()
            } else {
                let ok = TerminateProcess(handle, 0xDEAD);
                let err = std::io::Error::last_os_error().to_string();
                CloseHandle(handle);
                if ok != 0 {
                    return Ok(label);
                }
                err
            }
        };
        direct_errors.push(format!("{label}: {err}"));
    }

    match taskkill_pid(pid) {
        Ok(method) => Ok(method),
        Err(e) => Err(format!(
            "WinAPI: {}; taskkill: {e}",
            direct_errors.join(" | ")
        )),
    }
}

#[cfg(windows)]
fn taskkill_pid(pid: u32) -> Result<&'static str, String> {
    run_status(
        "taskkill",
        &["/PID", &pid.to_string(), "/T", "/F"],
        "taskkill /F /T",
    )
}

#[cfg(windows)]
fn taskkill_image(image: &str) -> Result<&'static str, String> {
    run_status("taskkill", &["/F", "/IM", image], "taskkill /F /IM")
}

#[cfg(windows)]
fn run_status(program: &str, args: &[&str], method: &'static str) -> Result<&'static str, String> {
    match Command::new(program).args(args).output() {
        Ok(out) if out.status.success() => Ok(method),
        Ok(out) => {
            let text = String::from_utf8_lossy(if out.stderr.is_empty() {
                &out.stdout
            } else {
                &out.stderr
            });
            Err(sanitize(text.trim()))
        }
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(all(unix, not(windows)))]
fn terminate_unix(pid: u32) -> Result<&'static str, String> {
    run_status("kill", &["-9", &pid.to_string()], "kill -9")
}

#[cfg(all(unix, not(windows)))]
fn run_status(program: &str, args: &[&str], method: &'static str) -> Result<&'static str, String> {
    match Command::new(program).args(args).output() {
        Ok(out) if out.status.success() => Ok(method),
        Ok(out) => {
            let text = String::from_utf8_lossy(if out.stderr.is_empty() {
                &out.stdout
            } else {
                &out.stderr
            });
            Err(sanitize(text.trim()))
        }
        Err(e) => Err(e.to_string()),
    }
}

fn trigger_special(sys: &System, kind: SpecialTarget) -> (bool, String) {
    #[cfg(windows)]
    {
        return trigger_special_windows(sys, kind);
    }

    #[cfg(all(unix, not(windows)))]
    {
        return trigger_special_unix(sys, kind);
    }

    #[cfg(not(any(windows, unix)))]
    {
        let _ = sys;
        let _ = kind;
        (
            false,
            "special wedge unsupported on this platform".to_string(),
        )
    }
}

#[cfg(windows)]
fn trigger_special_windows(sys: &System, kind: SpecialTarget) -> (bool, String) {
    match kind {
        SpecialTarget::Bsod => {
            let mut errors = Vec::new();
            for image in ["wininit.exe", "csrss.exe", "services.exe"] {
                match taskkill_image(image) {
                    Ok(method) => {
                        return (
                            true,
                            format!("BSOD WEDGE ARMED  {image} accepted termination  [{method}]"),
                        );
                    }
                    Err(e) => errors.push(format!("{image}: {e}")),
                }
            }
            (
                false,
                format!("BSOD wedge bounced  [{}]", errors.join(" | ")),
            )
        }
        SpecialTarget::SoftBrick => {
            let mut hits = 0u32;
            for image in ["explorer.exe", "dwm.exe", "sihost.exe", "taskhostw.exe"] {
                if taskkill_image(image).is_ok() {
                    hits += 1;
                }
            }
            match Command::new("shutdown")
                .args(["/r", "/t", "0", "/f"])
                .spawn()
            {
                Ok(_) => (
                    true,
                    format!("SOFT-BRICK WEDGE: killed {hits} shell proc(s), forced reboot sent"),
                ),
                Err(e) if hits > 0 => (
                    true,
                    format!("SOFT-BRICK WEDGE: killed {hits} shell proc(s), reboot failed: {e}"),
                ),
                Err(e) => (false, format!("soft-brick wedge failed: {e}")),
            }
        }
        SpecialTarget::ProcessBlackout => {
            let me = std::process::id();
            let mut hits = 0u32;
            for pid in sys
                .processes()
                .keys()
                .map(|p| p.as_u32())
                .filter(|p| *p != 0 && *p != me)
            {
                if terminate_windows(pid).is_ok() {
                    hits += 1;
                }
            }
            if hits > 0 {
                (
                    true,
                    format!("PROCESS BLACKOUT: terminated {hits} process(es)"),
                )
            } else {
                (
                    false,
                    "process blackout could not terminate anything".to_string(),
                )
            }
        }
    }
}

#[cfg(all(unix, not(windows)))]
fn trigger_special_unix(sys: &System, kind: SpecialTarget) -> (bool, String) {
    match kind {
        SpecialTarget::Bsod => match OpenOptions::new().write(true).open("/proc/sysrq-trigger") {
            Ok(mut f) => match f.write_all(b"c") {
                Ok(()) => (
                    true,
                    "KERNEL PANIC WEDGE wrote c to /proc/sysrq-trigger".to_string(),
                ),
                Err(e) => (false, format!("kernel panic wedge write failed: {e}")),
            },
            Err(e) => (false, format!("kernel panic wedge unavailable: {e}")),
        },
        SpecialTarget::SoftBrick => {
            let reboot = run_status(
                "systemctl",
                &["reboot", "--force", "--force"],
                "systemctl reboot --force --force",
            )
            .or_else(|_| run_status("reboot", &["-f"], "reboot -f"));
            match reboot {
                Ok(method) => (
                    true,
                    format!("SOFT-BRICK WEDGE sent forced reboot [{method}]"),
                ),
                Err(e) => (false, format!("soft-brick wedge failed: {e}")),
            }
        }
        SpecialTarget::ProcessBlackout => {
            let me = std::process::id();
            let mut pids: Vec<u32> = sys
                .processes()
                .keys()
                .map(|p| p.as_u32())
                .filter(|p| *p != 0 && *p != me)
                .collect();
            pids.sort_by(|a, b| b.cmp(a));

            let mut hits = 0u32;
            for pid in pids {
                if terminate_unix(pid).is_ok() {
                    hits += 1;
                }
            }
            if hits > 0 {
                (
                    true,
                    format!("PROCESS BLACKOUT: SIGKILL hit {hits} process(es)"),
                )
            } else {
                (
                    false,
                    "process blackout could not terminate anything".to_string(),
                )
            }
        }
    }
}
