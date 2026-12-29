// lights - brightness controller for monitors via ddcutil
// Copyright (C) 2026  Armand Burger
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

//! Microbenchmarks & allocation profiling for `lights-core` hot paths.

use std::sync::Arc;
use std::time::Duration;

use divan::Bencher;
use lights_core::backend::Fake;
use lights_core::brightness;
use lights_core::controller::Controller;
use lights_core::grid::Grid;
use lights_core::keys::{Key, VimKeys};
use lights_core::monitors;
use lights_core::types::{Brightness, BusId};

#[global_allocator]
static ALLOC: divan::AllocProfiler = divan::AllocProfiler::system();

const DETECT_SAMPLE: &str = "\
Display 1
   I2C bus:  /dev/i2c-8
   DRM connector:           card1-HDMI-A-2
   EDID synopsis:
      Mfg id:               DEL - Dell Inc.
      Model:                DELL SE2219H
      Product code:         61711  (0xf10f)
   VCP version:         2.1

Invalid display
   I2C bus:  /dev/i2c-5
   DRM connector:           card1-DP-1
   DDC communication failed

Display 2
   I2C bus:  /dev/i2c-10
   DRM connector:           card1-DP-2
   EDID synopsis:
      Mfg id:               MSI - Microstep
      Model:                MAG 276CXF
   VCP version:         2.1
";

const GETVCP_OK: &str =
    "VCP code 0x10 (Brightness                    ): current value =    75, max value =   100";
const SETVCP_ERR: &str = "Verification failed for feature 10";

fn main() {
    divan::main();
}

#[divan::bench]
fn parse_detect() -> Vec<monitors::Display> {
    monitors::parse(divan::black_box(DETECT_SAMPLE))
}

#[divan::bench]
fn parse_getvcp() -> Option<Brightness> {
    brightness::parse_current(divan::black_box(GETVCP_OK))
}

#[divan::bench]
fn check_set_ok_empty() -> bool {
    brightness::set_ok(divan::black_box(""))
}

#[divan::bench]
fn check_set_ok_error() -> bool {
    brightness::set_ok(divan::black_box(SETVCP_ERR))
}

#[divan::bench]
fn grid_fit_all() -> usize {
    let mut sum = 0usize;
    for n in 1..=16 {
        let g = Grid::fit(divan::black_box(n));
        sum += g.columns + g.rows;
    }
    sum
}

#[divan::bench]
fn vim_keys_sequence() -> usize {
    let mut vim = VimKeys::new();
    let seq = [
        Key::Char('3'),
        Key::Char('k'),
        Key::Char('7'),
        Key::Char('0'),
        Key::Char('%'),
        Key::Char('g'),
        Key::Char('g'),
        Key::Char('G'),
        Key::Left,
        Key::Right,
    ];
    let mut hits = 0usize;
    for &k in &seq {
        if vim.feed(divan::black_box(k)).is_some() {
            hits += 1;
        }
    }
    hits
}

fn loaded_controller(monitors: u32) -> Controller {
    let fake = Arc::new(Fake::new(monitors, Duration::ZERO));
    let controller = Controller::new(fake, || {}, |_| {});
    controller.reload();
    while !controller.view().detected {
        std::thread::sleep(Duration::from_millis(1));
    }
    controller
}

#[divan::bench(args = [2, 4, 16])]
fn controller_view_snapshot(bencher: Bencher<'_, '_>, n: u32) {
    let controller = loaded_controller(n);
    bencher.bench_local(|| divan::black_box(controller.view()));
    controller.shutdown();
}

#[divan::bench(args = [2, 4])]
fn controller_slider_drag_burst(bencher: Bencher<'_, '_>, n: u32) {
    let controller = loaded_controller(n);
    let bus = BusId::new(100);
    let mut level = 0i32;
    bencher.bench_local(|| {
        level = (level + 1) % 101;
        controller.set_level(Brightness::clamped(level), Some(bus));
        divan::black_box(controller.view())
    });
    controller.shutdown();
}
