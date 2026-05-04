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
        desc: "+5% chance of JACKPOT x10 payout",
        base_cost: 120,
        max_level: 5,
        growth: 1.50,
    },
    ShopItem {
        id: "mcafee",
        name: "Install McAfee",
        desc: "Infected procs marked, worth 5x coins",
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
];

pub fn level_of(s: &Save, id: &str) -> u32 {
    match id {
        "ram" => s.ram,
        "defrag" => s.defrag,
        "clip" => s.clip,
        "lucky" => s.lucky,
        "mcafee" => s.mcafee as u32,
        "rust" => s.rust_kernel as u32,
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
        _ => {}
    }
    write_save(s);
    Ok(())
}
