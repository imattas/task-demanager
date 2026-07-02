//! Persistent save file.
//!
//! Plaintext key=value at `%APPDATA%\TaskUnmanager\save.txt` so it's trivially
//! editable for debugging. Failures to read or write are non-fatal.

use std::path::PathBuf;

#[derive(Clone, Debug, Default)]
pub struct Save {
    pub coins: u64,
    pub total_kills: u64,
    // original 6
    pub ram: u32,
    pub mcafee: bool,
    pub rust_kernel: bool,
    pub defrag: u32,
    pub clip: u32,
    pub lucky: u32,
    // new 10
    pub rgb: u32,        // +8% coins/kill each level (max 5)
    pub turbo: u32,      // further reduces spin delay (max 5)
    pub overclock: u32,  // removes spin steps (max 3)
    pub nitro: bool,     // liquid nitrogen: near-instant spin
    pub del_sys32: bool, // delete system32: 2× all coin gains
    pub god_mode: bool,  // 5× coins, very expensive
    pub norton: bool,    // doubles infected proc rate (needs mcafee)
    pub darkweb: u32,    // jackpot multiplier ×5 per level (max 3)
    pub quantum: bool,   // 15% chance to auto-kill a second proc
    pub intern: u32,     // +12% coins/kill each level (max 4)
    // catastrophe wedges
    pub bsod_wedge: bool,       // adds OS crash wedge
    pub soft_brick_wedge: bool, // adds forced reboot/session shred wedge
    pub blackout_wedge: bool,   // adds kill-everything process wedge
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
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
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
            "rgb" => s.rgb = v.parse().unwrap_or(0),
            "turbo" => s.turbo = v.parse().unwrap_or(0),
            "overclock" => s.overclock = v.parse().unwrap_or(0),
            "nitro" => s.nitro = v == "1",
            "del_sys32" => s.del_sys32 = v == "1",
            "god_mode" => s.god_mode = v == "1",
            "norton" => s.norton = v == "1",
            "darkweb" => s.darkweb = v.parse().unwrap_or(0),
            "quantum" => s.quantum = v == "1",
            "intern" => s.intern = v.parse().unwrap_or(0),
            "bsod_wedge" => s.bsod_wedge = v == "1",
            "soft_brick_wedge" => s.soft_brick_wedge = v == "1",
            "blackout_wedge" => s.blackout_wedge = v == "1",
            _ => {}
        }
    }
    s
}

pub fn write_save(s: &Save) {
    let _ = std::fs::create_dir_all(save_dir());
    let body = format!(
        "coins={}\ntotal_kills={}\nram={}\nmcafee={}\nrust_kernel={}\ndefrag={}\nclip={}\nlucky={}\nrgb={}\nturbo={}\noverclock={}\nnitro={}\ndel_sys32={}\ngod_mode={}\nnorton={}\ndarkweb={}\nquantum={}\nintern={}\nbsod_wedge={}\nsoft_brick_wedge={}\nblackout_wedge={}\n",
        s.coins,
        s.total_kills,
        s.ram,
        s.mcafee as u8,
        s.rust_kernel as u8,
        s.defrag,
        s.clip,
        s.lucky,
        s.rgb,
        s.turbo,
        s.overclock,
        s.nitro as u8,
        s.del_sys32 as u8,
        s.god_mode as u8,
        s.norton as u8,
        s.darkweb,
        s.quantum as u8,
        s.intern,
        s.bsod_wedge as u8,
        s.soft_brick_wedge as u8,
        s.blackout_wedge as u8,
    );
    let _ = std::fs::write(save_path(), body);
}
