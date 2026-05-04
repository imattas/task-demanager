//! Top-level run loop: owns the renderer and the save, dispatches screens.

use crossterm::{
    cursor, execute,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};
use std::io::stdout;

use crate::render::Renderer;
use crate::save::{Save, load_save};
use crate::screens::{Choice, menu, play, reset, shop};

const MIN_W: u16 = 60;
const MIN_H: u16 = 18;

pub fn run() -> std::io::Result<()> {
    let mut out = stdout();
    terminal::enable_raw_mode()?;
    execute!(out, EnterAlternateScreen, cursor::Hide)?;

    let result = (|| -> std::io::Result<()> {
        let mut save: Save = load_save();
        let (w, h) = terminal::size().unwrap_or((80, 24));
        let mut rend = Renderer::new(w.max(MIN_W), h.max(MIN_H));

        loop {
            match menu::show(&mut rend, &save)? {
                Choice::Play => play::show(&mut rend, &mut save)?,
                Choice::Shop => shop::show(&mut rend, &mut save)?,
                Choice::Reset => reset::show(&mut rend, &mut save)?,
                Choice::Quit => return Ok(()),
            }
        }
    })();

    execute!(out, cursor::Show, LeaveAlternateScreen)?;
    terminal::disable_raw_mode()?;
    result
}

pub fn min_size() -> (u16, u16) {
    (MIN_W, MIN_H)
}
