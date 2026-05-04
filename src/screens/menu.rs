//! Main menu — title embedded in box border; nav hint immediately below the box.

use std::time::Duration;

use crossterm::event::KeyCode;

use crate::input::next_key;
use crate::render::{D2, D3, HINT_FG, Renderer, SEL_BG, SEL_FG, Style};
use crate::save::Save;
use crate::screens::Choice;
use crate::ui::{Layout, draw_ribbon, draw_titled_box};

const ITEMS: &[(&str, &str)] = &[
    ("PLAY", "pull the trigger"),
    ("SHOP", "spend your blood money"),
    ("RESET", "wipe save data"),
    ("QUIT", "walk away"),
];

pub fn show(rend: &mut Renderer, save: &Save) -> std::io::Result<Choice> {
    let mut sel = 0usize;
    loop {
        let l = Layout::compute(rend.w, rend.h);
        {
            let b = rend.back();
            b.clear();

            // one big box; title "TASK UNMANAGER" embedded in top border
            let bw = (l.w.saturating_sub(8)).min(70).max(50);
            // rows: top-border + blank + N items (2 rows each: label + desc) + bottom
            let bh = 2 + ITEMS.len() as u16 * 2 + 1;
            let bx = l.w.saturating_sub(bw) / 2;
            let by = 1u16;
            draw_titled_box(b, by, bw, bh, bx, "TASK UNMANAGER");

            for (i, (label, desc)) in ITEMS.iter().enumerate() {
                let label_y = by + 2 + i as u16 * 2;
                let desc_y = label_y + 1;
                if label_y >= by + bh - 1 { break; }

                let max_chars = (bw as usize).saturating_sub(6);
                let line = if i == sel {
                    format!("  >  {:<8}  ::  {}", label, desc)
                } else {
                    format!("     {:<8}      {}", label, desc)
                };
                let mut padded: String = line.chars().take(max_chars).collect();
                while padded.chars().count() < max_chars { padded.push(' '); }

                let st = if i == sel { Style::inv(SEL_FG, SEL_BG) } else { Style::fg(D2) };
                b.str(bx + 2, label_y, &padded, st);

                // faint description row (only for non-selected, to reduce noise)
                if i != sel && desc_y < by + bh - 1 {
                    let sub = format!("     {:<8}      {}", "", "");
                    b.str(bx + 2, desc_y, &sub, Style::fg(D3));
                }
            }

            // upgrade ribbon below the box
            let ribbon_y = by + bh + 1;
            if ribbon_y < l.h { draw_ribbon(b, &l, save, ribbon_y); }

            // nav hint immediately below box bottom border
            let hint_y = by + bh;
            if hint_y < l.h {
                b.str_center(hint_y, " up/down + ENTER     ESC quit ", Style::fg(HINT_FG));
            }
        }
        rend.present()?;

        match next_key(rend, Duration::from_millis(500))? {
            None | Some(KeyCode::Null) => {}
            Some(KeyCode::Up) => sel = if sel == 0 { ITEMS.len() - 1 } else { sel - 1 },
            Some(KeyCode::Down) => sel = (sel + 1) % ITEMS.len(),
            Some(KeyCode::Enter) | Some(KeyCode::Char(' ')) => {
                return Ok(match sel {
                    0 => Choice::Play,
                    1 => Choice::Shop,
                    2 => Choice::Reset,
                    _ => Choice::Quit,
                });
            }
            Some(KeyCode::Char('q')) | Some(KeyCode::Char('Q')) | Some(KeyCode::Esc) => {
                return Ok(Choice::Quit);
            }
            Some(KeyCode::Char('p')) | Some(KeyCode::Char('P')) => return Ok(Choice::Play),
            Some(KeyCode::Char('s')) | Some(KeyCode::Char('S')) => return Ok(Choice::Shop),
            _ => {}
        }
    }
}
