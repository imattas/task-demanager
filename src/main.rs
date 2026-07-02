//! Task Unmanager — roulette for your PC.
//!
//! Entry point. All logic lives in submodules.

mod app;
mod elevate;
mod input;
mod procs;
mod render;
mod save;
mod screens;
mod shop;
mod ui;
mod util;

fn main() {
    elevate::enable_utf8_console();

    let no_elev = std::env::args().any(|a| a == "--no-elevate");
    if !no_elev && !elevate::is_elevated() {
        match elevate::relaunch_elevated() {
            Ok(()) => return,
            Err(e) => {
                eprintln!("could not elevate ({e}); continuing without admin.");
                eprintln!("press ENTER to continue...");
                let mut s = String::new();
                let _ = std::io::stdin().read_line(&mut s);
            }
        }
    }

    if elevate::is_elevated() {
        let privilege_results = elevate::enable_maximum_privileges();
        let enabled = privilege_results.iter().filter(|(_, r)| r.is_ok()).count();
        let denied = privilege_results.len().saturating_sub(enabled);
        if enabled > 0 {
            eprintln!("armed {enabled} elevated token privilege(s).");
        }
        if denied > 0 {
            eprintln!("warning: {denied} elevated token privilege(s) were unavailable.");
        }
    }

    if let Err(e) = app::run() {
        eprintln!("fatal: {e}");
        std::process::exit(1);
    }
}
