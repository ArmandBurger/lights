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

//! Typed error definitions for `lights-core`.

use std::io;
use std::path::PathBuf;

use thiserror::Error;

use crate::types::BusId;

/// Errors returned when communicating with monitors via `ddcutil` or a backend.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DdcError {
    #[error("cannot run ddcutil ({message}); is ddcutil installed?")]
    SpawnFailed { message: String },
    #[error("cannot read brightness on bus {bus}: {output:?}")]
    ReadFailed { bus: BusId, output: String },
    #[error("cannot set brightness on bus {bus}: {output:?}")]
    WriteFailed { bus: BusId, output: String },
    #[error("no fake monitor on bus {bus}")]
    MissingMonitor { bus: BusId },
    #[error("worker thread panicked")]
    WorkerPanicked,
}

/// Errors returned when loading, parsing, or saving `~/.config/lights/config.toml`.
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("cannot find the config directory: HOME is not set")]
    NoConfigDir,
    #[error("cannot read {}: {source}", path.display())]
    Read { path: PathBuf, source: io::Error },
    #[error("{}: {source}", path.display())]
    Parse {
        path: PathBuf,
        source: toml_edit::TomlError,
    },
    #[error("cannot save {}: {source}", path.display())]
    Write { path: PathBuf, source: io::Error },
}
