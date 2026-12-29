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

//! Running the `ddcutil` program with per-bus serialization.

use std::collections::HashMap;
use std::process::Command;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

pub use crate::error::DdcError;
use crate::types::BusId;

/// Format a `u32` onto a small stack buffer without heap allocation.
struct StackU32 {
    buf: [u8; 10],
    start: usize,
}

impl StackU32 {
    fn new(mut n: u32) -> Self {
        let mut buf = [b'0'; 10];
        let mut i = buf.len();
        if n == 0 {
            i -= 1;
        } else {
            while n > 0 {
                i -= 1;
                buf[i] = b'0' + (n % 10) as u8;
                n /= 10;
            }
        }
        Self { buf, start: i }
    }

    fn as_str(&self) -> &str {
        // Digits in `buf[start..]` are strictly ASCII `'0'..='9'`.
        std::str::from_utf8(&self.buf[self.start..]).unwrap_or("0")
    }
}

/// Run `ddcutil` and return its trimmed stdout/stderr output.
pub(crate) fn run(args: &[&str]) -> Result<String, DdcError> {
    run_command(Command::new("ddcutil").args(args))
}

fn run_command(cmd: &mut Command) -> Result<String, DdcError> {
    let output = cmd.output().map_err(|e| DdcError::SpawnFailed {
        message: e.to_string(),
    })?;

    Ok(combine_output(&output.stdout, &output.stderr))
}

fn combine_output(stdout: &[u8], stderr: &[u8]) -> String {
    let out = String::from_utf8_lossy(stdout);
    let err = String::from_utf8_lossy(stderr);
    let out = out.trim();
    let err = err.trim();

    match (out.is_empty(), err.is_empty()) {
        (true, true) => String::new(),
        (false, true) => out.to_owned(),
        (true, false) => err.to_owned(),
        (false, false) => {
            let mut combined = String::with_capacity(out.len() + 1 + err.len());
            combined.push_str(out);
            combined.push('\n');
            combined.push_str(err);
            combined
        }
    }
}

// One ddcutil call per bus at a time: overlapping calls on the same bus
// (e.g. a background read during a write) make the monitor drop commands.
static BUS_LOCKS: LazyLock<Mutex<HashMap<BusId, Arc<Mutex<()>>>>> = LazyLock::new(Mutex::default);

/// Run `ddcutil` against one I2C bus (`ddcutil --bus N ...`).
pub(crate) fn run_on_bus(bus: BusId, args: &[&str]) -> Result<String, DdcError> {
    let bus_arg = StackU32::new(bus.get());
    let lock = BUS_LOCKS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .entry(bus)
        .or_default()
        .clone();
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    run_command(
        Command::new("ddcutil")
            .arg("--bus")
            .arg(bus_arg.as_str())
            .args(args),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stack_u32_formats_without_heap() {
        assert_eq!(StackU32::new(0).as_str(), "0");
        assert_eq!(StackU32::new(8).as_str(), "8");
        assert_eq!(StackU32::new(1024).as_str(), "1024");
        assert_eq!(StackU32::new(u32::MAX).as_str(), "4294967295");
    }

    #[test]
    fn combines_streams_without_extra_newlines() {
        assert_eq!(combine_output(b"", b""), "");
        assert_eq!(combine_output(b"  ok\n", b""), "ok");
        assert_eq!(combine_output(b"", b"  warn \n"), "warn");
        assert_eq!(combine_output(b"out\n", b"err\n"), "out\nerr");
    }
}
