//! Shop screen — title in box border; hint immediately below the box.

use std::time::Duration;

use crossterm::event::KeyCode;

use crate::input::{next_key, pump_resize};
use crate::render::{COIN_FG, D1, D2, D3, HINT_FG, Renderer, SEL_BG, SEL_FG, Style};
use crate::save::Save;
use crate::shop::{SHOP, ShopItem, buy, item_cost, level_of};
use crate::ui::{Layout, draw_titled_box};
use crate::util::comma;

pub fn show(rend: &mut Renderer, save: &mut Save) -> std::io::Result<()> {
    let mut sel = 0usize;
    let mut msg = String::new();
    loop {
        pump_resize(rend)?;
        let l = Layout::compute(rend.w, rend.h);
        {
            let b = rend.back();
            b.clear();

            let bw = (l.w.saturating_sub(8)).min(74).max(50);
            // header row + each item gets 1 row + bottom border
            let bh = 2 + SHOP.len() as u16 + 1;
            let bx = l.w.saturating_sub(bw) / 2;
            let by = 1u16;
            draw_titled_box(b, by, bw, bh, bx, "ARMS DEALER");

            // column header
            let hdr = format!(
                "  {:<nw$}  {:>6}  {:>12}  ",
                "UPGRADE",
                "LVL",
                "COST",
                nw = bw as usize - 28,
            );
            let mut hdr_p: String = hdr.chars().take(bw as usize - 4).collect();
            while hdr_p.chars().count() < bw as usize - 4 { hdr_p.push(' '); }
            b.str(bx + 2, by + 1, &hdr_p, Style::fg(D3));

            for (i, item) in SHOP.iter().enumerate() {
                let y = by + 2 + i as u16;
                if y >= by + bh - 1 { break; }
                draw_row(b, save, item, y, bx + 2, bw - 4, i == sel);
            }

            // feedback / coins line just below box
            let coins_y = by + bh;
            if coins_y < l.h {
                let status = format!(" you have:  {} $    {} ", comma(save.coins), if msg.is_empty() { "" } else { &msg });
                b.str_center(coins_y, &status, Style::fg(COIN_FG));
            }

            // nav hint one below that
            let hint_y = by + bh + 1;
            if hint_y < l.h {
                b.str_center(hint_y, " up/down  ENTER buy  ESC back ", Style::fg(HINT_FG));
            }

            // selected item description further below
            let desc_y = by + bh + 2;
            if desc_y < l.h {
                let desc = format!("  >> {}", SHOP[sel].desc);
                b.str_center(desc_y, &desc, Style::fg(D2));
            }
        }
        rend.present()?;

        match next_key(rend, Duration::from_millis(500))? {
            None | Some(KeyCode::Null) => {}
            Some(KeyCode::Up) => {
                sel = if sel == 0 { SHOP.len() - 1 } else { sel - 1 };
                msg.clear();
            }
            Some(KeyCode::Down) => {
                sel = (sel + 1) % SHOP.len();
                msg.clear();
            }
            Some(KeyCode::Enter) | Some(KeyCode::Char(' ')) => {
                msg = match buy(save, &SHOP[sel]) {
                    Ok(()) => format!("acquired: {}", SHOP[sel].name),
                    Err(e) => e.to_string(),
                };
            }
            Some(KeyCode::Esc) | Some(KeyCode::Char('q')) | Some(KeyCode::Char('Q')) => {
                return Ok(());
            }
            _ => {}
        }
    }
}

fn draw_row(
    b: &mut crate::render::Buffer,
    save: &Save,
    item: &ShopItem,
    y: u16,
    x: u16,
    w: u16,
    selected: bool,
) {
    let lvl = level_of(save, item.id);
    let cost = item_cost(item, lvl);
    let level_str = if item.max_level == 1 {
        if lvl == 1 { "OWNED".to_string() } else { String::new() }
    } else {
        format!("{}/{}", lvl, item.max_level)
    };
    let cost_str = if lvl >= item.max_level {
        "MAX".to_string()
    } else {
        format!("{} $", comma(cost))
    };
    let total = w as usize;
    let nw = total.saturating_sub(28);
    let name: String = item.name.chars().take(nw).collect();
    let line = format!("  {:<nw$}  {:>6}  {:>12}  ", name, level_str, cost_str, nw = nw);
    let mut padded: String = line.chars().take(total).collect();
    while padded.chars().count() < total { padded.push(' '); }

    let st = if selected {
        Style::inv(SEL_FG, SEL_BG)
    } else if lvl >= item.max_level {
        Style::fg(D3)
    } else if save.coins >= cost {
        Style::fg(D1)
    } else {
        Style::fg(D2)
    };
    b.str(x, y, &padded, st);
}
