//! Persistent save file.
//!
//! Plaintext key=value at `%APPDATA%\TaskUnmanager\save.txt` so it's trivially
//! editable for debugging. Failures to read or write are non-fatal.

use std::path::PathBuf;

#[derive(Clone, Debug, Default)]
pub struct Save {
    pub coins: u64,
    pub total_kills: u64,
    pub ram: u32,
    pub mcafee: bool,
    pub rust_kernel: bool,
    pub defrag: u32,
    pub clip: u32,
    pub lucky: u32,
}

pub fn save_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("TaskUnmanager")
}

pub fn save_path() -> PathBuf {
    save_dir().join("save.txt")
}

pub fn load_save() -> Save {
    let mut s = Save::default();
    let Ok(text) = std::fs::read_to_string(save_path()) else {
        return s;
    };
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim());
        match k {
            "coins" => s.coins = v.parse().unwrap_or(0),
            "total_kills" => s.total_kills = v.parse().unwrap_or(0),
            "ram" => s.ram = v.parse().unwrap_or(0),
            "mcafee" => s.mcafee = v == "1",
            "rust_kernel" => s.rust_kernel = v == "1",
            "defrag" => s.defrag = v.parse().unwrap_or(0),
            "clip" => s.clip = v.parse().unwrap_or(0),
            "lucky" => s.lucky = v.parse().unwrap_or(0),
            _ => {}
        }
    }
    s
}

pub fn write_save(s: &Save) {
    let _ = std::fs::create_dir_all(save_dir());
    let body = format!(
        "coins={}\ntotal_kills={}\nram={}\nmcafee={}\nrust_kernel={}\ndefrag={}\nclip={}\nlucky={}\n",
        s.coins,
        s.total_kills,
        s.ram,
        s.mcafee as u8,
        s.rust_kernel as u8,
        s.defrag,
        s.clip,
        s.lucky,
    );
    let _ = std::fs::write(save_path(), body);
}
