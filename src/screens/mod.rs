//! Top-level screen modules.

pub mod menu;
pub mod play;
pub mod reset;
pub mod shop;

#[derive(Clone, Copy, Debug)]
pub enum Choice {
    Play,
    Shop,
    Reset,
    Quit,
}
