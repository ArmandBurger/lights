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

//! Single-instance toggle over a Unix domain socket in `$XDG_RUNTIME_DIR`.
//!
//! Launching `lights gui` / `lights-gui` while an overlay is already open
//! connects to the socket, asks the existing instance to close (flushing any
//! pending DDC writes), and exits immediately—ideal for a global hotkey.

use std::fs;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

const TOGGLE_CMD: &[u8] = b"toggle";

/// Holds the active single-instance socket and unlinks it on drop.
pub(crate) struct InstanceGuard {
    path: PathBuf,
    alive: Arc<AtomicBool>,
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Relaxed);
        // Poke listener out of accept() cleanly.
        let _ = UnixStream::connect(&self.path);
        let _ = fs::remove_file(&self.path);
    }
}

fn socket_path() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        return dir.join("io.github.armandburger.lights.sock");
    }

    let user = std::env::var("USER").unwrap_or_else(|_| "user".to_owned());
    std::env::temp_dir().join(format!("lights-gui-{user}.sock"))
}

/// If another overlay instance is running, signal it to close and return `true`.
pub(crate) fn toggle_existing() -> bool {
    let path = socket_path();
    let Ok(mut stream) = UnixStream::connect(&path) else {
        return false;
    };
    let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));
    stream.write_all(TOGGLE_CMD).is_ok()
}

/// Bind the single-instance socket and invoke `on_toggle` if a second instance
/// connects. Returns `None` if binding fails (overlay still runs normally).
pub(crate) fn listen(on_toggle: impl Fn() + Send + 'static) -> Option<InstanceGuard> {
    let path = socket_path();

    // Remove a stale socket left behind by an unclean crash.
    if path.exists() {
        let _ = fs::remove_file(&path);
    }

    let listener = UnixListener::bind(&path).ok()?;
    let alive = Arc::new(AtomicBool::new(true));
    let flag = alive.clone();

    thread::spawn(move || {
        for stream in listener.incoming() {
            if !flag.load(Ordering::Relaxed) {
                break;
            }
            let Ok(mut stream) = stream else {
                continue;
            };
            let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
            let mut buf = [0u8; 16];
            if let Ok(n) = stream.read(&mut buf)
                && &buf[..n] == TOGGLE_CMD
            {
                on_toggle();
                break;
            }
        }
    });

    Some(InstanceGuard { path, alive })
}
