//! Diff-based double-buffered TUI renderer.
//!
//! - `Style` is a tiny POD with foreground/background + a few attributes.
//! - `Buffer` is a flat grid of `Cell { ch, st }`.
//! - `Renderer` owns a front (last-presented) and back (in-progress) buffer
//!   and on `present()` walks runs of cells that differ, emitting only the
//!   minimum required cursor moves, color changes, and characters.
//!
//! No frame-wide `Clear`s ever happen during normal operation, which is what
//! actually kills flicker on Windows consoles.

use std::io::{Write, stdout};

use crossterm::{
    cursor, queue,
    style::{
        Attribute, Color, Print, ResetColor, SetAttribute, SetBackgroundColor, SetForegroundColor,
    },
    terminal::{Clear, ClearType},
};

// ───────────────────────────── palette ─────────────────────────────
// Matches the original Python ANSI palette:
//   title   white on red bold       (fg 97 / bg 41)
//   box     dim grey                (fg 90)
//   arrows  bright red bold         (fg 91)
//   center  black on bright yellow  (fg 30 / bg 103)
//   d1/d2/d3 white tiers            (fg 97 / 37 / 90)
//   status  cyan                    (fg 96)
//   kill    white on red bold       (fg 97 / bg 41)
//   miss    black on white          (fg 30 / bg 47)
//   spin    black on yellow bold    (fg 30 / bg 43)

pub const TITLE_FG: Color = Color::Rgb {
    r: 240,
    g: 240,
    b: 240,
};
pub const TITLE_BG: Color = Color::Rgb {
    r: 180,
    g: 40,
    b: 40,
};
pub const BOX_FG: Color = Color::Rgb {
    r: 120,
    g: 120,
    b: 120,
};
pub const ARROW_FG: Color = Color::Rgb {
    r: 235,
    g: 80,
    b: 80,
};
pub const SEL_FG: Color = Color::Rgb { r: 0, g: 0, b: 0 };
pub const SEL_BG: Color = Color::Rgb {
    r: 240,
    g: 210,
    b: 60,
};
pub const D1: Color = Color::Rgb {
    r: 230,
    g: 230,
    b: 230,
};
pub const D2: Color = Color::Rgb {
    r: 180,
    g: 180,
    b: 180,
};
pub const D3: Color = Color::Rgb {
    r: 110,
    g: 110,
    b: 110,
};
pub const STATUS_FG: Color = Color::Rgb {
    r: 90,
    g: 210,
    b: 230,
};
pub const KILL_FG: Color = Color::Rgb {
    r: 240,
    g: 240,
    b: 240,
};
pub const KILL_BG: Color = Color::Rgb {
    r: 180,
    g: 40,
    b: 40,
};
pub const MISS_FG: Color = Color::Rgb { r: 0, g: 0, b: 0 };
pub const MISS_BG: Color = Color::Rgb {
    r: 200,
    g: 200,
    b: 200,
};
pub const SPIN_FG: Color = Color::Rgb { r: 0, g: 0, b: 0 };
pub const SPIN_BG: Color = Color::Rgb {
    r: 220,
    g: 180,
    b: 30,
};
pub const HINT_FG: Color = Color::Rgb {
    r: 110,
    g: 110,
    b: 110,
};
pub const COIN_FG: Color = Color::Rgb {
    r: 230,
    g: 190,
    b: 70,
};
pub const INF_FG: Color = Color::Rgb {
    r: 215,
    g: 110,
    b: 235,
};
pub const CRIT_FG: Color = Color::Rgb {
    r: 255,
    g: 80,
    b: 80,
};

// ───────────────────────────── style ─────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Style {
    pub fg: Color,
    pub bg: Color,
    pub bold: bool,
    pub dim: bool,
    pub strike: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            fg: Color::Reset,
            bg: Color::Reset,
            bold: false,
            dim: false,
            strike: false,
        }
    }
}

impl Style {
    pub fn fg(c: Color) -> Self {
        Self {
            fg: c,
            ..Self::default()
        }
    }
    pub fn bold(c: Color) -> Self {
        Self {
            fg: c,
            bold: true,
            ..Self::default()
        }
    }
    pub fn dim(c: Color) -> Self {
        Self {
            fg: c,
            dim: true,
            ..Self::default()
        }
    }
    pub fn inv(fg: Color, bg: Color) -> Self {
        Self {
            fg,
            bg,
            bold: true,
            ..Self::default()
        }
    }
    pub fn strike(c: Color) -> Self {
        Self {
            fg: c,
            strike: true,
            bold: true,
            ..Self::default()
        }
    }
}

// ───────────────────────────── buffer ─────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub st: Style,
}

impl Default for Cell {
    fn default() -> Self {
        Cell {
            ch: ' ',
            st: Style::default(),
        }
    }
}

/// Allow a small whitelist of box / arrow / pip glyphs. Everything else gets
/// downgraded to '?' to survive crufty consoles.
fn safe_char(ch: char) -> char {
    if ch == ' ' || (ch > ' ' && ch <= '~') {
        return ch;
    }
    matches!(
        ch,
        '\u{2500}'
            | '\u{2501}'
            | '\u{2502}'
            | '\u{2503}'
            | '\u{250C}'
            | '\u{2510}'
            | '\u{2514}'
            | '\u{2518}'
            | '\u{251C}'
            | '\u{2524}'
            | '\u{252C}'
            | '\u{2534}'
            | '\u{253C}'
            | '\u{2550}'
            | '\u{2551}'
            | '\u{2554}'
            | '\u{2557}'
            | '\u{255A}'
            | '\u{255D}'
            | '\u{2560}'
            | '\u{2563}'
            | '\u{2566}'
            | '\u{2569}'
            | '\u{256C}'
            | '\u{2574}'
            | '\u{2576}'
            | '\u{2578}'
            | '\u{257A}'
            | '\u{25B6}'
            | '\u{25C0}'
            | '\u{25BA}'
            | '\u{25C4}'
            | '\u{25A0}'
            | '\u{25A1}'
            | '\u{25CF}'
            | '\u{25CB}'
            | '\u{25C9}'
            | '\u{2022}'
            | '\u{2219}'
            | '\u{2027}'
            | '\u{2014}'
            | '\u{2013}'
            | '\u{2660}'
            | '\u{2663}'
            | '\u{2665}'
            | '\u{2666}'
    )
    .then_some(ch)
    .unwrap_or('?')
}

pub struct Buffer {
    pub w: u16,
    pub h: u16,
    pub cells: Vec<Cell>,
}

impl Buffer {
    pub fn new(w: u16, h: u16) -> Self {
        Self {
            w,
            h,
            cells: vec![Cell::default(); w as usize * h as usize],
        }
    }

    pub fn clear(&mut self) {
        self.cells.fill(Cell::default());
    }

    pub fn set(&mut self, x: u16, y: u16, ch: char, st: Style) {
        if x >= self.w || y >= self.h {
            return;
        }
        let i = y as usize * self.w as usize + x as usize;
        self.cells[i] = Cell {
            ch: safe_char(ch),
            st,
        };
    }

    pub fn str(&mut self, mut x: u16, y: u16, s: &str, st: Style) {
        for ch in s.chars() {
            if x >= self.w {
                break;
            }
            self.set(x, y, ch, st);
            x += 1;
        }
    }

    pub fn str_center(&mut self, y: u16, s: &str, st: Style) {
        let len = s.chars().count() as u16;
        let x = self.w.saturating_sub(len) / 2;
        self.str(x, y, s, st);
    }
}

// ───────────────────────────── renderer ─────────────────────────────

pub struct Renderer {
    pub w: u16,
    pub h: u16,
    front: Buffer,
    back: Buffer,
    last_style: Style,
    last_pos: (i32, i32),
}

impl Renderer {
    pub fn new(w: u16, h: u16) -> Self {
        Self {
            w,
            h,
            front: Buffer::new(w, h),
            back: Buffer::new(w, h),
            last_style: Style::default(),
            last_pos: (-1, -1),
        }
    }

    /// Reset to fresh state, discard any front-buffer assumptions, and clear
    /// the physical screen so the next `present()` repaints everything.
    pub fn resize(&mut self, w: u16, h: u16) {
        self.w = w;
        self.h = h;
        self.front = Buffer::new(w, h);
        self.back = Buffer::new(w, h);
        // Sentinel value so every cell is "different" on the next present.
        for c in &mut self.front.cells {
            c.ch = '\0';
        }
        self.last_style = Style::default();
        self.last_pos = (-1, -1);
        let _ = crossterm::execute!(stdout(), Clear(ClearType::All));
    }

    pub fn back(&mut self) -> &mut Buffer {
        &mut self.back
    }

    pub fn present(&mut self) -> std::io::Result<()> {
        let mut out = stdout();
        let w = self.w as usize;
        let h = self.h as usize;
        for y in 0..h {
            let mut x = 0usize;
            while x < w {
                let i = y * w + x;
                if self.back.cells[i] == self.front.cells[i] {
                    x += 1;
                    continue;
                }
                let mut end = x;
                while end < w && self.back.cells[y * w + end] != self.front.cells[y * w + end] {
                    end += 1;
                }
                if self.last_pos != (x as i32, y as i32) {
                    queue!(out, cursor::MoveTo(x as u16, y as u16))?;
                    self.last_pos = (x as i32, y as i32);
                }
                for cx in x..end {
                    let cell = self.back.cells[y * w + cx];
                    if cell.st != self.last_style {
                        queue!(out, ResetColor)?;
                        queue!(out, SetAttribute(Attribute::Reset))?;
                        if cell.st.bold {
                            queue!(out, SetAttribute(Attribute::Bold))?;
                        }
                        if cell.st.dim {
                            queue!(out, SetAttribute(Attribute::Dim))?;
                        }
                        if cell.st.strike {
                            queue!(out, SetAttribute(Attribute::CrossedOut))?;
                        }
                        if cell.st.fg != Color::Reset {
                            queue!(out, SetForegroundColor(cell.st.fg))?;
                        }
                        if cell.st.bg != Color::Reset {
                            queue!(out, SetBackgroundColor(cell.st.bg))?;
                        }
                        self.last_style = cell.st;
                    }
                    let mut buf = [0u8; 4];
                    queue!(out, Print(cell.ch.encode_utf8(&mut buf) as &str))?;
                    self.front.cells[y * w + cx] = cell;
                    self.last_pos.0 += 1;
                }
                x = end;
            }
        }
        queue!(out, ResetColor)?;
        queue!(out, SetAttribute(Attribute::Reset))?;
        self.last_style = Style::default();
        out.flush()
    }
}
