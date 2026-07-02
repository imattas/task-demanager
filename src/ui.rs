//! UI primitives — faithful to the original Python TUI.
//!
//! White-on-red TASK UNMANAGER banner, dim grey ╔═╗║╚╝ box, bright-red >>>
//! and <<< arrows pointing at the centered wheel row, black-on-yellow
//! selection bar, cyan status line, kill/miss banners, dim footer that
//! flips to a black-on-yellow `SPINNING...` while the wheel turns.
//!
//! Everything is recomputed from the current renderer size each frame, so
//! the layout reflows instantly on terminal resize.

use crate::procs::Proc;
use crate::render::{
    ARROW_FG, BOX_FG, Buffer, COIN_FG, CRIT_FG, D1, D2, D3, HINT_FG, INF_FG, KILL_BG, KILL_FG,
    MISS_BG, MISS_FG, SEL_BG, SEL_FG, SPIN_BG, SPIN_FG, STATUS_FG, Style, TITLE_BG, TITLE_FG,
};
use crate::save::Save;
use crate::util::comma;

// ───────────────────────────── layout ─────────────────────────────

pub struct Layout {
    pub w: u16,
    pub h: u16,
    pub box_top: u16,
    pub box_left: u16,
    pub box_w: u16,
    pub wheel_h: u16,
    pub mid_y: u16,
    pub status_y: u16,
    pub message_y: u16,
    pub footer_y: u16,
}

impl Layout {
    pub fn compute(w: u16, h: u16) -> Self {
        let cols = w.max(60);
        let rows = h.max(18);

        // wheel fits from row 1 (inside box) downward; leave room for status/message/footer
        let mut wheel_h = (rows as i32 - 7).min(15);
        if wheel_h < 3 {
            wheel_h = 3;
        }
        if wheel_h % 2 == 0 {
            wheel_h -= 1;
        }
        let wheel_h = wheel_h as u16;

        let box_w = (cols.saturating_sub(8)).min(70).max(40);
        let box_left = (cols - box_w) / 2;

        // box_top = 0: the top border IS the title line
        let box_top = 0u16;
        let mid_y = box_top + 1 + wheel_h / 2;
        let box_bottom = box_top + 1 + wheel_h;
        let status_y = box_bottom + 2;
        let message_y = status_y + 2;
        let footer_y = rows - 1;

        Layout {
            w: cols,
            h: rows,
            box_top,
            box_left,
            box_w,
            wheel_h,
            mid_y,
            status_y,
            message_y,
            footer_y,
        }
    }
}

// ───────────────────────────── chrome ─────────────────────────────

/// Draw the ╔═══ TITLE ═══╗ / ║ / ╚═════╝ box.
/// `title` is embedded centered in the top border with TITLE_FG/TITLE_BG styling.
pub fn draw_box(b: &mut Buffer, l: &Layout, title: &str) {
    let st = Style::fg(BOX_FG);
    let x0 = l.box_left;
    let x1 = l.box_left + l.box_w - 1;
    let y0 = l.box_top;
    let y1 = l.box_top + 1 + l.wheel_h;
    b.set(x0, y0, '\u{2554}', st); // ╔
    b.set(x1, y0, '\u{2557}', st); // ╗
    b.set(x0, y1, '\u{255A}', st); // ╚
    b.set(x1, y1, '\u{255D}', st); // ╝

    // top border: embed title
    let inner_w = (x1 - x0 - 1) as usize;
    if !title.is_empty() {
        let padded = format!(" {} ", title);
        let tlen = padded.chars().count();
        let left_fill = inner_w.saturating_sub(tlen) / 2;
        let right_fill = inner_w.saturating_sub(tlen + left_fill);
        let mut cx = x0 + 1;
        for _ in 0..left_fill {
            b.set(cx, y0, '\u{2550}', st);
            cx += 1;
        }
        let st_t = Style::inv(TITLE_FG, TITLE_BG);
        for c in padded.chars() {
            if cx < x1 {
                b.set(cx, y0, c, st_t);
                cx += 1;
            }
        }
        for _ in 0..right_fill {
            if cx < x1 {
                b.set(cx, y0, '\u{2550}', st);
                cx += 1;
            }
        }
    } else {
        for x in (x0 + 1)..x1 {
            b.set(x, y0, '\u{2550}', st);
        }
    }

    for x in (x0 + 1)..x1 {
        b.set(x, y1, '\u{2550}', st);
    }
    for y in (y0 + 1)..y1 {
        b.set(x0, y, '\u{2551}', st);
        b.set(x1, y, '\u{2551}', st);
    }
}

pub fn draw_arrows(b: &mut Buffer, l: &Layout) {
    let st = Style::bold(ARROW_FG);
    if l.box_left >= 4 {
        b.str(l.box_left - 4, l.mid_y, ">>>", st);
    }
    if l.box_left + l.box_w + 4 <= l.w {
        b.str(l.box_left + l.box_w + 1, l.mid_y, "<<<", st);
    }
}

pub fn draw_status(b: &mut Buffer, l: &Layout, status: &str) {
    let mut padded = String::from(status);
    while (padded.chars().count() as u16) < l.box_w {
        padded.push(' ');
    }
    b.str(l.box_left, l.status_y, &padded, Style::fg(STATUS_FG));
}

pub fn draw_message(b: &mut Buffer, l: &Layout, msg: &str, st: Style) {
    // wipe row first
    for x in 0..l.w {
        b.set(x, l.message_y, ' ', Style::default());
    }
    let cx = l.w.saturating_sub(msg.chars().count() as u16) / 2;
    b.str(cx, l.message_y, msg, st);
}

pub fn draw_footer(b: &mut Buffer, l: &Layout, spinning: bool) {
    for x in 0..l.w {
        b.set(x, l.footer_y, ' ', Style::default());
    }
    if spinning {
        let s = " SPINNING... ";
        b.str_center(l.footer_y, s, Style::inv(SPIN_FG, SPIN_BG));
    } else {
        let s = " [SPACE] pull trigger     [S] shop     [Q] quit ";
        b.str_center(l.footer_y, s, Style::fg(HINT_FG));
    }
}

pub fn draw_chrome(b: &mut Buffer, l: &Layout, label: &str, _sub: &str, spinning: bool) {
    draw_box(b, l, label);
    draw_arrows(b, l);
    draw_footer(b, l, spinning);
}

// ───────────────────────────── wheel ─────────────────────────────

fn fmt_row(p: &Proc, width: usize) -> String {
    let mut tags = Vec::new();
    if p.critical {
        tags.push("[SYS]");
    }
    if p.special.is_some() {
        tags.push("[WEDGE]");
    }
    if p.infected {
        tags.push("[!]");
    }
    let tag = if tags.is_empty() {
        String::new()
    } else {
        format!("  {}", tags.join(" "))
    };
    let ident = if p.special.is_some() {
        "ACTION".to_string()
    } else {
        format!("PID {:>6}", p.pid)
    };
    let raw = format!("  {:<10} |  {}{}", ident, p.name, tag);
    let mut s: String = if raw.chars().count() > width.saturating_sub(2) {
        let take = width.saturating_sub(5);
        let mut t: String = raw.chars().take(take).collect();
        t.push_str("...");
        t
    } else {
        raw
    };
    while s.chars().count() < width.saturating_sub(2) {
        s.push(' ');
    }
    s
}

pub fn draw_wheel(b: &mut Buffer, l: &Layout, procs: &[Proc], offset: usize) {
    if procs.is_empty() {
        return;
    }
    let n = procs.len();
    let mid = (l.wheel_h / 2) as i32;
    for i in 0..l.wheel_h {
        let y = l.box_top + 1 + i;
        let dist = (i as i32 - mid).unsigned_abs() as u16;
        let idx = ((offset as i32 + i as i32 - mid).rem_euclid(n as i32)) as usize;
        let p = &procs[idx];
        let text = fmt_row(p, l.box_w as usize);
        let st = if i as i32 == mid {
            Style::inv(SEL_FG, SEL_BG)
        } else if p.critical {
            if dist == 1 {
                Style::bold(CRIT_FG)
            } else {
                Style::fg(CRIT_FG)
            }
        } else if p.infected {
            if dist == 1 {
                Style::fg(INF_FG)
            } else {
                Style::dim(INF_FG)
            }
        } else {
            match dist {
                1 => Style::fg(D1),
                2 => Style::fg(D2),
                _ => Style::fg(D3),
            }
        };
        b.str(l.box_left + 1, y, &text, st);
    }
}

/// Strikethrough overlay on the centered row during the post-kill flash.
pub fn draw_kill_overlay(b: &mut Buffer, l: &Layout, p: &Proc, on: bool) {
    let text = fmt_row(p, l.box_w as usize);
    if on {
        b.str(l.box_left + 1, l.mid_y, &text, Style::strike(KILL_FG));
    } else {
        // blank — re-draw a black-on-yellow blank bar to keep the slot visible
        let blank: String = " ".repeat(text.chars().count());
        b.str(l.box_left + 1, l.mid_y, &blank, Style::inv(SEL_FG, SEL_BG));
    }
}

// ───────────────────────────── status / message helpers ─────────────────

pub fn build_status(save: &Save, procs: &[Proc]) -> String {
    let targets = procs.len();
    let critical = procs.iter().filter(|p| p.critical).count();
    let wedges = procs.iter().filter(|p| p.special.is_some()).count();
    format!(
        " kills: {}    coins: {}    targets: {}    sys: {}    wedges: {} ",
        comma(save.total_kills),
        comma(save.coins),
        targets,
        critical,
        wedges,
    )
}

pub fn kill_msg(msg: &str) -> (String, Style) {
    (format!("  BANG!  {}  ", msg), Style::inv(KILL_FG, KILL_BG))
}

pub fn miss_msg(msg: &str) -> (String, Style) {
    (
        format!("  *click*  {}  ", msg),
        Style::inv(MISS_FG, MISS_BG),
    )
}

// ───────────────────────────── small reusable widgets ─────────────────

/// Draw a box and optionally embed `title` in the top border.
pub fn draw_titled_box(b: &mut Buffer, top: u16, w: u16, h: u16, x: u16, title: &str) {
    let st = Style::fg(BOX_FG);
    let x1 = x + w - 1;
    let y0 = top;
    let y1 = top + h - 1;
    b.set(x, y0, '\u{2554}', st);
    b.set(x1, y0, '\u{2557}', st);
    b.set(x, y1, '\u{255A}', st);
    b.set(x1, y1, '\u{255D}', st);

    let inner_w = (x1 - x - 1) as usize;
    if !title.is_empty() {
        let padded = format!(" {} ", title);
        let tlen = padded.chars().count();
        let left_fill = inner_w.saturating_sub(tlen) / 2;
        let right_fill = inner_w.saturating_sub(tlen + left_fill);
        let mut cx = x + 1;
        for _ in 0..left_fill {
            b.set(cx, y0, '\u{2550}', st);
            cx += 1;
        }
        let st_t = Style::inv(TITLE_FG, TITLE_BG);
        for c in padded.chars() {
            if cx < x1 {
                b.set(cx, y0, c, st_t);
                cx += 1;
            }
        }
        for _ in 0..right_fill {
            if cx < x1 {
                b.set(cx, y0, '\u{2550}', st);
                cx += 1;
            }
        }
    } else {
        for cx in (x + 1)..x1 {
            b.set(cx, y0, '\u{2550}', st);
        }
    }
    for cx in (x + 1)..x1 {
        b.set(cx, y1, '\u{2550}', st);
    }
    for cy in (y0 + 1)..y1 {
        b.set(x, cy, '\u{2551}', st);
        b.set(x1, cy, '\u{2551}', st);
    }
}

pub fn draw_ribbon(b: &mut Buffer, _l: &Layout, save: &Save, y: u16) {
    let mut parts: Vec<String> = Vec::new();
    if save.ram > 0 {
        parts.push(format!("RAM x{}", save.ram));
    }
    if save.defrag > 0 {
        parts.push(format!("DEFRAG x{}", save.defrag));
    }
    if save.clip > 0 {
        parts.push(format!("CLIP +{}", save.clip));
    }
    if save.lucky > 0 {
        parts.push(format!("LUCK x{}", save.lucky));
    }
    if save.mcafee {
        parts.push("McAFEE".into());
    }
    if save.rust_kernel {
        parts.push("RUST KERNEL".into());
    }
    if save.bsod_wedge {
        parts.push("BSOD WEDGE".into());
    }
    if save.soft_brick_wedge {
        parts.push("BRICK WEDGE".into());
    }
    if save.blackout_wedge {
        parts.push("BLACKOUT".into());
    }
    if parts.is_empty() {
        return;
    }
    let s = format!("[ {} ]", parts.join("  ::  "));
    b.str_center(y, &s, Style::fg(COIN_FG));
}
