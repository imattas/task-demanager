//! Save reset confirmation — title in box border; hint immediately below.

use std::time::Duration;

use crossterm::event::KeyCode;

use crate::input::{next_key, pump_resize};
use crate::render::{D2, HINT_FG, KILL_BG, KILL_FG, Renderer, Style};
use crate::save::{Save, write_save};
use crate::ui::{Layout, draw_titled_box};

pub fn show(rend: &mut Renderer, save: &mut Save) -> std::io::Result<()> {
    loop {
        pump_resize(rend)?;
        let l = Layout::compute(rend.w, rend.h);
        {
            let b = rend.back();
            b.clear();

            let bw = 54u16;
            let bh = 6u16;
            let bx = l.w.saturating_sub(bw) / 2;
            let by = 2u16;
            draw_titled_box(b, by, bw, bh, bx, "RESET SAVE");

            b.str_center(
                by + 2,
                "  wipe all coins and upgrades?  ",
                Style::inv(KILL_FG, KILL_BG),
            );
            b.str_center(by + 3, "  this cannot be undone  ", Style::fg(D2));

            // hint immediately below box
            let hint_y = by + bh;
            if hint_y < l.h {
                b.str_center(hint_y, " [Y] confirm     [N] cancel ", Style::fg(HINT_FG));
            }
        }
        rend.present()?;
        match next_key(rend, Duration::from_secs(60))? {
            Some(KeyCode::Char('y')) | Some(KeyCode::Char('Y')) => {
                *save = Save::default();
                write_save(save);
                return Ok(());
            }
            Some(KeyCode::Char('n'))
            | Some(KeyCode::Char('N'))
            | Some(KeyCode::Esc)
            | Some(KeyCode::Char('q'))
            | Some(KeyCode::Char('Q')) => {
                return Ok(());
            }
            _ => {}
        }
    }
}
