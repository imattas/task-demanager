//! Resize-aware key polling.
//!
//! `next_key` returns `KeyCode::Null` whenever a resize event is observed so
//! the caller can simply re-enter its draw loop without juggling raw events.

use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind};

use crate::app::min_size;
use crate::render::Renderer;

pub fn next_key(rend: &mut Renderer, timeout: Duration) -> std::io::Result<Option<KeyCode>> {
    let deadline = Instant::now() + timeout;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Ok(None);
        }
        let chunk = remaining.min(Duration::from_millis(80));
        if event::poll(chunk)? {
            match event::read()? {
                Event::Key(k)
                    if k.kind == KeyEventKind::Press || k.kind == KeyEventKind::Repeat =>
                {
                    return Ok(Some(k.code));
                }
                Event::Resize(nw, nh) => {
                    let (mw, mh) = min_size();
                    rend.resize(nw.max(mw), nh.max(mh));
                    return Ok(Some(KeyCode::Null));
                }
                _ => {}
            }
        }
    }
}

/// Drain any queued resize events so a redraw uses the current terminal size.
/// Safe to call from inside spin/animation loops.
pub fn pump_resize(rend: &mut Renderer) -> std::io::Result<()> {
    while event::poll(Duration::ZERO)? {
        if let Event::Resize(nw, nh) = event::read()? {
            let (mw, mh) = min_size();
            rend.resize(nw.max(mw), nh.max(mh));
        }
    }
    Ok(())
}
