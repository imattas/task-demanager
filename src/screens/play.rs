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

const SUB: &str = "keep killing processes until your machine crashes";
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
        let procs = procs::collect(&mut sys, save.mcafee);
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
            let procs = procs::collect(&mut sys, save.mcafee);
            if procs.is_empty() {
                break;
            }
            let landed = spin(rend, save, &procs, shot, shots)?;
            let target = procs[landed].clone();
            let (ok, msg) = procs::kill(&sys, target.pid, &target.name);

            kill_flash(rend, save, &procs, landed, &target, ok, &msg)?;

            if ok {
                let mut jackpot = false;
                let coins = payout(save, &target, &mut jackpot);
                save.coins = save.coins.saturating_add(coins);
                save.total_kills += 1;
                write_save(save);
                let raw = if jackpot {
                    format!("{}    >>> JACKPOT x10 <<<    +{} $", msg, comma(coins))
                } else {
                    format!("{}    +{} $", msg, comma(coins))
                };
                let (m, st) = kill_msg(&raw);
                last_msg = m;
                last_st = st;
            } else {
                let (m, st) = miss_msg(&msg);
                last_msg = m;
                last_st = st;
            }
        }
    }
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
        draw_status(b, &l, &build_status(save, procs.len()));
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
    let base: i32 = rand::rng().random_range(BASE_SPIN_MIN..BASE_SPIN_MAX);
    let steps = (base - save.defrag as i32 * 5).max(12) as usize;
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
            let status = format!(
                "{}*click*  *click*  *click*    targets: {} ",
                prefix,
                n,
            );
            draw_status(b, &l, &status);
        }
        rend.present()?;
        let t = i as f64 / (steps - 1).max(1) as f64;
        let delay = (0.015 + 0.22 * t.powf(2.4)) * (1.0 - 0.10 * save.defrag as f64).max(0.30);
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
            draw_status(b, &l, &build_status(save, procs.len()));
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
            draw_status(b, &l, &build_status(save, procs.len()));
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
    let mut v: f64 = if p.infected { 25.0 } else { 5.0 };
    v *= 1.0 + 0.25 * save.ram as f64;
    if save.rust_kernel {
        v *= 2.0;
    }
    if save.lucky > 0 {
        let chance = 0.05 * save.lucky as f64;
        if rand::rng().random::<f64>() < chance {
            v *= 10.0;
            *jackpot = true;
        }
    }
    v.round() as u64
}
