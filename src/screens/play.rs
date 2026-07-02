//! The killing floor — original Python aesthetic.

use std::time::Duration;

use crossterm::event::KeyCode;
use rand::RngExt;
use sysinfo::System;

use crate::input::{next_key, pump_resize};
use crate::procs::{self, Proc};
use crate::render::{Renderer, Style};
use crate::save::{Save, write_save};
use crate::screens::shop;
use crate::ui::{
    Layout, build_status, draw_box, draw_chrome, draw_kill_overlay, draw_message, draw_status,
    draw_wheel, kill_msg, miss_msg,
};
use crate::util::comma;

const SUB: &str = "no safe-list. no mercy. VM-only.";
const BASE_SPIN_MIN: i32 = 35;
const BASE_SPIN_MAX: i32 = 60;
const KILL_FLASH_FRAMES: usize = 6;
const KILL_FLASH_MS: u64 = 110;

pub fn show(rend: &mut Renderer, save: &mut Save) -> std::io::Result<()> {
    let mut sys = System::new();
    let mut last_msg: String = "Press SPACE to pull the trigger.".to_string();
    let mut last_st: Style = Style::default();

    loop {
        pump_resize(rend)?;
        let procs = collect_targets(&mut sys, save);
        if procs.is_empty() {
            empty_screen(rend)?;
            return Ok(());
        }

        let offset: usize = rand::rng().random_range(0..procs.len());
        draw_idle(rend, save, &procs, offset, &last_msg, last_st)?;

        match next_key(rend, Duration::from_millis(220))? {
            None | Some(KeyCode::Null) => continue,
            Some(KeyCode::Char('q')) | Some(KeyCode::Char('Q')) | Some(KeyCode::Esc) => {
                return Ok(());
            }
            Some(KeyCode::Char('s')) | Some(KeyCode::Char('S')) => {
                shop::show(rend, save)?;
                continue;
            }
            Some(KeyCode::Char(' ')) | Some(KeyCode::Enter) => {}
            _ => continue,
        }

        let shots = save.clip + 1;
        for shot in 0..shots {
            pump_resize(rend)?;
            let procs = collect_targets(&mut sys, save);
            if procs.is_empty() {
                break;
            }
            let landed = spin(rend, save, &procs, shot, shots)?;
            let target = procs[landed].clone();
            let (ok, msg) = procs::fire(&sys, &target);

            kill_flash(rend, save, &procs, landed, &target, ok, &msg)?;

            if ok {
                let mut jackpot = false;
                let coins = payout(save, &target, &mut jackpot);
                save.coins = save.coins.saturating_add(coins);
                save.total_kills += 1;
                write_save(save);
                let raw = if jackpot {
                    let jmult = 10 + 5 * save.darkweb;
                    format!(
                        "{}    >>> JACKPOT x{} <<<    +{} $",
                        msg,
                        jmult,
                        comma(coins)
                    )
                } else {
                    format!("{}    +{} $", msg, comma(coins))
                };
                let (m, st) = kill_msg(&raw);
                last_msg = m;
                last_st = st;

                // quantum computing: 15% chance of a free bonus kill
                if save.quantum && rand::rng().random::<f64>() < 0.15 {
                    let fresh = collect_targets(&mut sys, save);
                    if !fresh.is_empty() {
                        let bi = rand::rng().random_range(0..fresh.len());
                        let bonus = fresh[bi].clone();
                        let (bok, bmsg) = procs::fire(&sys, &bonus);
                        if bok {
                            let mut bjackpot = false;
                            let bcoins = payout(save, &bonus, &mut bjackpot);
                            save.coins = save.coins.saturating_add(bcoins);
                            save.total_kills += 1;
                            write_save(save);
                            let braw = format!("QUANTUM BONUS: {}    +{} $", bmsg, comma(bcoins));
                            let (bm, bst) = kill_msg(&braw);
                            kill_flash(rend, save, &fresh, bi, &bonus, true, &bmsg)?;
                            last_msg = bm;
                            last_st = bst;
                        }
                    }
                }
            } else {
                let (m, st) = miss_msg(&msg);
                last_msg = m;
                last_st = st;
            }
        }
    }
}

fn collect_targets(sys: &mut System, save: &Save) -> Vec<Proc> {
    let mut targets = if save.mcafee {
        procs::collect_with_norton(sys, save.norton)
    } else {
        procs::collect(sys, false)
    };
    procs::append_special_targets(
        &mut targets,
        save.bsod_wedge,
        save.soft_brick_wedge,
        save.blackout_wedge,
    );
    targets
}

// ───────────────────────────── frames ─────────────────────────────

fn draw_idle(
    rend: &mut Renderer,
    save: &Save,
    procs: &[Proc],
    offset: usize,
    msg: &str,
    msg_st: Style,
) -> std::io::Result<()> {
    let l = Layout::compute(rend.w, rend.h);
    {
        let b = rend.back();
        b.clear();
        draw_chrome(b, &l, "TASK UNMANAGER", SUB, false);
        draw_wheel(b, &l, procs, offset);
        draw_status(b, &l, &build_status(save, procs));
        if !msg.is_empty() {
            draw_message(b, &l, msg, msg_st);
        }
    }
    rend.present()
}

fn empty_screen(rend: &mut Renderer) -> std::io::Result<()> {
    let l = Layout::compute(rend.w, rend.h);
    {
        let b = rend.back();
        b.clear();
        draw_chrome(b, &l, "TASK UNMANAGER", SUB, false);
        draw_box(b, &l, "");
        let mid = l.box_top + 1 + l.wheel_h / 2;
        b.str_center(
            mid,
            "machine probably crashed.  mission accomplished.",
            Style::default(),
        );
    }
    rend.present()?;
    loop {
        if let Some(k) = next_key(rend, Duration::from_secs(60))? {
            if !matches!(k, KeyCode::Null) {
                break;
            }
        }
    }
    Ok(())
}

fn spin(
    rend: &mut Renderer,
    save: &Save,
    procs: &[Proc],
    shot_idx: u32,
    shots_total: u32,
) -> std::io::Result<usize> {
    let n = procs.len();
    let target: usize = rand::rng().random_range(0..n);

    // nitro = near-instant (4 steps), overclock shaves more steps, defrag shaves some
    let base: i32 = rand::rng().random_range(BASE_SPIN_MIN..BASE_SPIN_MAX);
    let steps = if save.nitro {
        4usize
    } else {
        (base - save.defrag as i32 * 4 - save.overclock as i32 * 7 - save.turbo as i32 * 3).max(6)
            as usize
    };
    let mut offset: usize = rand::rng().random_range(0..n);

    let prefix = if shots_total > 1 {
        format!(" shot {} of {}    ", shot_idx + 1, shots_total)
    } else {
        String::new()
    };

    for i in 0..steps {
        if i == steps - 1 {
            offset = target;
        } else {
            offset = (offset + 1) % n;
        }
        pump_resize(rend)?;
        let l = Layout::compute(rend.w, rend.h);
        {
            let b = rend.back();
            b.clear();
            draw_chrome(b, &l, "TASK UNMANAGER", SUB, true);
            draw_wheel(b, &l, procs, offset);
            let critical = procs.iter().filter(|p| p.critical).count();
            let wedges = procs.iter().filter(|p| p.special.is_some()).count();
            let status = format!(
                "{}*click*  *click*  *click*    targets: {}    sys: {}    wedges: {} ",
                prefix, n, critical, wedges,
            );
            draw_status(b, &l, &status);
        }
        rend.present()?;
        let t = i as f64 / (steps - 1).max(1) as f64;
        // turbo shrinks the delay multiplier further beyond defrag
        let turbo_factor = (1.0 - 0.08 * save.defrag as f64 - 0.06 * save.turbo as f64).max(0.15);
        let delay = (0.015 + 0.22 * t.powf(2.4)) * turbo_factor;
        std::thread::sleep(Duration::from_secs_f64(delay));
    }
    Ok(offset)
}

fn kill_flash(
    rend: &mut Renderer,
    save: &Save,
    procs: &[Proc],
    offset: usize,
    target: &Proc,
    ok: bool,
    raw_msg: &str,
) -> std::io::Result<()> {
    if !ok {
        // miss: just one frame of the wheel + miss banner
        let (m, st) = miss_msg(raw_msg);
        let l = Layout::compute(rend.w, rend.h);
        {
            let b = rend.back();
            b.clear();
            draw_chrome(b, &l, "TASK UNMANAGER", SUB, false);
            draw_wheel(b, &l, procs, offset);
            draw_status(b, &l, &build_status(save, procs));
            draw_message(b, &l, &m, st);
        }
        rend.present()?;
        std::thread::sleep(Duration::from_millis(450));
        return Ok(());
    }

    let (m, st) = kill_msg(raw_msg);
    for frame in 0..KILL_FLASH_FRAMES {
        pump_resize(rend)?;
        let on = frame % 2 == 0;
        let l = Layout::compute(rend.w, rend.h);
        {
            let b = rend.back();
            b.clear();
            draw_chrome(b, &l, "TASK UNMANAGER", SUB, false);
            draw_wheel(b, &l, procs, offset);
            draw_kill_overlay(b, &l, target, on);
            draw_status(b, &l, &build_status(save, procs));
            if on {
                draw_message(b, &l, &m, st);
            }
        }
        rend.present()?;
        std::thread::sleep(Duration::from_millis(KILL_FLASH_MS));
    }
    Ok(())
}

fn payout(save: &Save, p: &Proc, jackpot: &mut bool) -> u64 {
    let base: f64 = match p.special {
        Some(kind) => kind.base_payout(),
        None => match (p.critical, p.infected) {
            (true, true) => 150.0,
            (true, false) => 75.0,
            (false, true) => 25.0,
            (false, false) => 5.0,
        },
    };
    let mut v = base;
    // stackable multipliers
    v *= 1.0 + 0.25 * save.ram as f64;
    v *= 1.0 + 0.08 * save.rgb as f64;
    v *= 1.0 + 0.12 * save.intern as f64;
    // one-time doublers
    if save.rust_kernel {
        v *= 2.0;
    }
    if save.del_sys32 {
        v *= 2.0;
    }
    if save.god_mode {
        v *= 5.0;
    }
    // jackpot roll
    if save.lucky > 0 {
        let chance = 0.05 * save.lucky as f64;
        if rand::rng().random::<f64>() < chance {
            // darkweb boosts the jackpot multiplier (base 10×, +5× per level)
            let jmult = 10.0 + 5.0 * save.darkweb as f64;
            v *= jmult;
            *jackpot = true;
        }
    }
    v.round() as u64
}
