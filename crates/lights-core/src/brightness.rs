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

//! Brightness control (VCP 0x10) over `ddcutil`.
//!
//! Displays are addressed by I2C bus number (see `Display::bus`) rather than
//! by `--display N`, which would make `ddcutil` re-probe every bus per call.

use std::thread;
use std::time::Duration;

use crate::ddcutil::{self, DdcError};
use crate::types::{Brightness, BusId};

const VCP_CODE: &str = "0x10"; // Brightness
const RETRY_DELAY: Duration = Duration::from_millis(250);
const READ_RETRIES: u32 = 3;
const WRITE_RETRIES: u32 = 2;

const ERROR_MARKERS: [&[u8]; 5] = [
    b"failed",
    b"not found",
    b"unrecognized",
    b"unknown option",
    b"invalid",
];

/// Zero-allocation ASCII case-insensitive substring check.
#[inline]
fn contains_ascii_ignore_case(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    if haystack.len() < needle.len() {
        return false;
    }
    haystack
        .windows(needle.len())
        .any(|window| window.eq_ignore_ascii_case(needle))
}

/// Returns `true` when `ddcutil setvcp` output contains no error markers.
pub fn set_ok(text: &str) -> bool {
    let bytes = text.as_bytes();
    !ERROR_MARKERS
        .iter()
        .any(|marker| contains_ascii_ignore_case(bytes, marker))
}

/// Parse the current brightness from `getvcp` output:
/// `current value =   75, max ...` (zero heap allocations).
pub fn parse_current(text: &str) -> Option<Brightness> {
    let (_, rest) = text.split_once("current value")?;
    let rest = rest.trim_start().strip_prefix('=')?.trim_start();
    let digit_len = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digit_len == 0 {
        return None;
    }
    let after = rest[digit_len..].trim_start();
    after.starts_with(',').then_some(())?;
    let raw: u8 = rest[..digit_len].parse().ok()?;
    Brightness::new(raw)
}

pub const fn clamp(value: i32) -> Brightness {
    Brightness::clamped(value)
}

/// Step by `delta`, landing on a multiple of `|delta|`; not clamped.
///
/// An off-grid value settles on the next grid point first, so with a step
/// of 5: `74 +5 -> 75`, `75 +5 -> 80`, `74 -5 -> 70`, `70 -5 -> 65`.
#[inline]
pub const fn snap_step(value: i32, delta: i32) -> i32 {
    let step = delta.abs();

    if delta > 0 {
        (value.div_euclid(step) + 1) * step
    } else {
        (-(-value).div_euclid(step) - 1) * step
    }
}

/// The mean of `values` on the grid of `step`, halves rounding up: with a
/// step of 5, `82` and `70 -> 76 -> 75`, `82` and `73 -> 77.5 -> 80`.
pub fn snapped_mean(values: &[Brightness], step: i32) -> Option<Brightness> {
    let count = i32::try_from(values.len()).ok().filter(|&n| n > 0)?;
    let sum: i32 = values.iter().map(|v| v.as_i32()).sum();
    // round(sum / count / step) with halves up, in integers.
    let grid = (2 * sum + count * step).div_euclid(2 * count * step);
    Some(Brightness::clamped(grid * step))
}

pub fn get_value(bus: BusId) -> Result<Brightness, DdcError> {
    let mut text = ddcutil::run_on_bus(bus, &["getvcp", VCP_CODE])?;

    for _ in 0..READ_RETRIES {
        if let Some(value) = parse_current(&text) {
            return Ok(value);
        }

        thread::sleep(RETRY_DELAY);
        text = ddcutil::run_on_bus(bus, &["getvcp", VCP_CODE])?;
    }

    parse_current(&text).ok_or(DdcError::ReadFailed { bus, output: text })
}

/// Set brightness and return the value written.
///
/// `ddcutil` verifies the write itself and reports a mismatch as an error, so
/// there is no separate read-back. Monitors occasionally drop a write, so
/// failures are retried like reads.
pub fn set_value(bus: BusId, value: Brightness) -> Result<Brightness, DdcError> {
    let mut buf = [0u8; 3];
    let value_arg = format_percent_digits(value.get(), &mut buf);
    let mut text = String::new();

    for attempt in 0..=WRITE_RETRIES {
        if attempt > 0 {
            thread::sleep(RETRY_DELAY);
        }

        text = ddcutil::run_on_bus(bus, &["--verify", "setvcp", VCP_CODE, value_arg])?;

        if set_ok(&text) {
            return Ok(value);
        }
    }

    Err(DdcError::WriteFailed { bus, output: text })
}

pub fn bump_value(bus: BusId, delta: i32) -> Result<Brightness, DdcError> {
    let current = get_value(bus)?;
    set_value(bus, Brightness::clamped(current.as_i32() + delta))
}

fn format_percent_digits(val: u8, buf: &mut [u8; 3]) -> &str {
    let len = if val >= 100 {
        buf[0] = b'1';
        buf[1] = b'0';
        buf[2] = b'0';
        3
    } else if val >= 10 {
        buf[0] = b'0' + (val / 10);
        buf[1] = b'0' + (val % 10);
        2
    } else {
        buf[0] = b'0' + val;
        1
    };
    std::str::from_utf8(&buf[..len]).unwrap_or("0")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(v: i32) -> Brightness {
        Brightness::clamped(v)
    }

    #[test]
    fn snaps_to_the_step_grid() {
        assert_eq!(snap_step(74, 5), 75);
        assert_eq!(snap_step(75, 5), 80);
        assert_eq!(snap_step(74, -5), 70);
        assert_eq!(snap_step(70, -5), 65);
        assert_eq!(snap_step(98, 5), 100);
        assert_eq!(snap_step(100, 5), 105);
        assert_eq!(snap_step(3, -5), 0);
        assert_eq!(snap_step(-3, 5), 0);
        assert_eq!(snap_step(0, -5), -5);
        assert_eq!(snap_step(33, 10), 40);
        assert_eq!(snap_step(33, -10), 30);
    }

    #[test]
    fn averages_onto_the_grid() {
        assert_eq!(snapped_mean(&[b(82), b(70)], 5), Some(b(75)));
        assert_eq!(snapped_mean(&[b(82), b(73)], 5), Some(b(80)));
        assert_eq!(snapped_mean(&[b(77)], 5), Some(b(75)));
        assert_eq!(snapped_mean(&[b(78)], 5), Some(b(80)));
        assert_eq!(snapped_mean(&[b(20), b(35), b(41)], 5), Some(b(30)));
        assert_eq!(snapped_mean(&[], 5), None);
    }

    #[test]
    fn parses_getvcp_output() {
        let line = "VCP code 0x10 (Brightness                    ): current value =    75, max value =   100";
        assert_eq!(parse_current(line), Some(b(75)));
        assert_eq!(parse_current("Maximum retries exceeded"), None);
        assert_eq!(parse_current("current value = 105, max = 100"), None);
    }

    #[test]
    fn detects_write_errors() {
        assert!(set_ok(""));
        assert!(!set_ok("Verification FAILED for feature 10"));
        assert!(!set_ok("Display not found"));
        assert!(!set_ok("Invalid value"));
    }
}
