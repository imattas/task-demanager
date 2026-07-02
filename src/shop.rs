//! Upgrade catalogue and purchase logic.

use crate::save::{Save, write_save};

pub struct ShopItem {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub base_cost: u64,
    pub max_level: u32,
    pub growth: f64,
}

pub const SHOP: &[ShopItem] = &[
    // Early economy
    ShopItem {
        id: "rgb",
        name: "RGB Lighting",
        desc: "+8% coins/kill per level. Goes faster if it looks cursed.",
        base_cost: 50,
        max_level: 5,
        growth: 1.35,
    },
    ShopItem {
        id: "ram",
        name: "Download More RAM",
        desc: "+25% coins per kill (stackable)",
        base_cost: 75,
        max_level: 10,
        growth: 1.45,
    },
    ShopItem {
        id: "defrag",
        name: "Defrag Hard Drive",
        desc: "Faster spins, less click-click-click",
        base_cost: 60,
        max_level: 5,
        growth: 1.40,
    },
    ShopItem {
        id: "intern",
        name: "Hire an Intern",
        desc: "+12% coins/kill per level. They signed nothing.",
        base_cost: 80,
        max_level: 4,
        growth: 1.40,
    },
    // Spin pressure
    ShopItem {
        id: "clip",
        name: "Extended Magazine",
        desc: "+1 extra kill per trigger pull",
        base_cost: 300,
        max_level: 4,
        growth: 1.80,
    },
    ShopItem {
        id: "lucky",
        name: "Lucky Horseshoe",
        desc: "+5% chance of JACKPOT x10 payout per level",
        base_cost: 120,
        max_level: 5,
        growth: 1.50,
    },
    ShopItem {
        id: "overclock",
        name: "Overclock CPU",
        desc: "Cuts number of spin steps. May void the VM.",
        base_cost: 200,
        max_level: 3,
        growth: 1.60,
    },
    ShopItem {
        id: "turbo",
        name: "Turbo Mode",
        desc: "Shrinks spin delay further. Less time to regret it.",
        base_cost: 90,
        max_level: 5,
        growth: 1.45,
    },
    ShopItem {
        id: "darkweb",
        name: "Dark Web Access",
        desc: "Multiplies JACKPOT payout x5 per level",
        base_cost: 350,
        max_level: 3,
        growth: 1.70,
    },
    // Bad decisions
    ShopItem {
        id: "mcafee",
        name: "Install McAfee",
        desc: "Marks infected procs — worth 5x coins",
        base_cost: 500,
        max_level: 1,
        growth: 1.0,
    },
    ShopItem {
        id: "rust",
        name: "Rewrite Kernel in Rust",
        desc: "Doubles coin gains. Blazingly unsafe.",
        base_cost: 2500,
        max_level: 1,
        growth: 1.0,
    },
    ShopItem {
        id: "norton",
        name: "Install Norton Too",
        desc: "Doubles infected proc spawn rate. Requires McAfee.",
        base_cost: 800,
        max_level: 1,
        growth: 1.0,
    },
    ShopItem {
        id: "del_sys32",
        name: "Delete System32",
        desc: "Doubles ALL coin gains. No refunds.",
        base_cost: 1500,
        max_level: 1,
        growth: 1.0,
    },
    ShopItem {
        id: "nitro",
        name: "Liquid Nitrogen Cooling",
        desc: "Near-instant spin. The wheel barely has time to scream.",
        base_cost: 1200,
        max_level: 1,
        growth: 1.0,
    },
    ShopItem {
        id: "quantum",
        name: "Quantum Computing",
        desc: "15% chance to auto-kill a second proc for free.",
        base_cost: 2000,
        max_level: 1,
        growth: 1.0,
    },
    // Wheel mutations
    ShopItem {
        id: "bsod_wedge",
        name: "Add BSOD Wedge",
        desc: "Adds an OS-crash wedge: Windows critical kill or Linux panic.",
        base_cost: 3000,
        max_level: 1,
        growth: 1.0,
    },
    ShopItem {
        id: "soft_brick_wedge",
        name: "Add Soft-Brick Wedge",
        desc: "Adds a force-reboot/session-shred wedge. No disk wiping.",
        base_cost: 4500,
        max_level: 1,
        growth: 1.0,
    },
    ShopItem {
        id: "blackout_wedge",
        name: "Add Blackout Wedge",
        desc: "Adds a kill-everything wedge for processes the OS allows.",
        base_cost: 6000,
        max_level: 1,
        growth: 1.0,
    },
    ShopItem {
        id: "god_mode",
        name: "Enable God Mode",
        desc: "5x all coins. Cheat code. You know what you're doing.",
        base_cost: 9999,
        max_level: 1,
        growth: 1.0,
    },
];

pub fn level_of(s: &Save, id: &str) -> u32 {
    match id {
        "ram" => s.ram,
        "defrag" => s.defrag,
        "clip" => s.clip,
        "lucky" => s.lucky,
        "mcafee" => s.mcafee as u32,
        "rust" => s.rust_kernel as u32,
        "rgb" => s.rgb,
        "turbo" => s.turbo,
        "overclock" => s.overclock,
        "intern" => s.intern,
        "darkweb" => s.darkweb,
        "norton" => s.norton as u32,
        "del_sys32" => s.del_sys32 as u32,
        "nitro" => s.nitro as u32,
        "quantum" => s.quantum as u32,
        "bsod_wedge" => s.bsod_wedge as u32,
        "soft_brick_wedge" => s.soft_brick_wedge as u32,
        "blackout_wedge" => s.blackout_wedge as u32,
        "god_mode" => s.god_mode as u32,
        _ => 0,
    }
}

pub fn item_cost(item: &ShopItem, lvl: u32) -> u64 {
    if lvl >= item.max_level {
        return u64::MAX;
    }
    (item.base_cost as f64 * item.growth.powi(lvl as i32)).round() as u64
}

pub fn buy(s: &mut Save, item: &ShopItem) -> Result<(), &'static str> {
    let lvl = level_of(s, item.id);
    if lvl >= item.max_level {
        return Err("already maxed");
    }
    // prerequisite: norton needs mcafee
    if item.id == "norton" && !s.mcafee {
        return Err("requires McAfee first");
    }
    let cost = item_cost(item, lvl);
    if s.coins < cost {
        return Err("not enough coins");
    }
    s.coins -= cost;
    match item.id {
        "ram" => s.ram += 1,
        "defrag" => s.defrag += 1,
        "clip" => s.clip += 1,
        "lucky" => s.lucky += 1,
        "mcafee" => s.mcafee = true,
        "rust" => s.rust_kernel = true,
        "rgb" => s.rgb += 1,
        "turbo" => s.turbo += 1,
        "overclock" => s.overclock += 1,
        "intern" => s.intern += 1,
        "darkweb" => s.darkweb += 1,
        "norton" => s.norton = true,
        "del_sys32" => s.del_sys32 = true,
        "nitro" => s.nitro = true,
        "quantum" => s.quantum = true,
        "bsod_wedge" => s.bsod_wedge = true,
        "soft_brick_wedge" => s.soft_brick_wedge = true,
        "blackout_wedge" => s.blackout_wedge = true,
        "god_mode" => s.god_mode = true,
        _ => {}
    }
    write_save(s);
    Ok(())
}
