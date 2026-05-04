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

    if let Err(e) = app::run() {
        eprintln!("fatal: {e}");
        std::process::exit(1);
    }
}
