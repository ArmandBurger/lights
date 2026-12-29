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

//! The brightness state behind the controller's mutex.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

use crate::monitors::Display;
use crate::types::{Brightness, BusId};

use super::link::Link;

/// Bus -> brightness (`None`: unreadable).
pub(super) type Readings = HashMap<BusId, Option<Brightness>>;

/// Whether monitors are linked together.
#[derive(Default)]
pub(super) enum LinkState {
    #[default]
    Unlinked,
    /// User wants monitors linked; engages once monitors are detected and readable.
    Pending,
    /// Actively linked across all detected monitors.
    Active(Link),
}

impl LinkState {
    pub(super) const fn is_active(&self) -> bool {
        matches!(self, Self::Active(_))
    }

    pub(super) const fn is_wanted(&self) -> bool {
        !matches!(self, Self::Unlinked)
    }

    pub(super) const fn active_mut(&mut self) -> Option<&mut Link> {
        match self {
            Self::Active(link) => Some(link),
            Self::Unlinked | Self::Pending => None,
        }
    }
}

#[derive(Default)]
pub(super) struct State {
    /// Addressable displays only, shared via `Arc` so `Controller::view`
    /// snapshots perform zero per-display string allocations.
    pub displays: Vec<Arc<Display>>,
    pub detected: bool,
    pub layout: u64,
    pub selected: usize,
    pub link: LinkState,
    pub values: Readings,
    /// Targets waiting to be written.
    pub pending: HashMap<BusId, Brightness>,
    /// Buses whose writer thread is currently active.
    pub writing: HashSet<BusId>,
    /// Per-bus debounce deadline driven by the single scheduler thread.
    pub deadlines: HashMap<BusId, Instant>,
    /// Whether the single debounce scheduler thread has been started.
    pub debounce_started: bool,
    /// Signals background scheduler & polling loops to exit cleanly.
    pub stopped: bool,
    /// Bumped per completed write so reads that started earlier are dropped.
    pub write_gen: HashMap<BusId, u64>,
    /// Last non-zero brightness per bus before toggling dark (0%).
    pub saved_before_dark: HashMap<BusId, Brightness>,
}

pub(super) fn bus_of(d: &Display) -> BusId {
    d.bus().expect("only addressable displays are kept")
}

impl State {
    pub(super) fn shown(&self, bus: BusId) -> Option<Brightness> {
        self.pending
            .get(&bus)
            .copied()
            .or_else(|| self.values.get(&bus).copied().flatten())
    }

    pub(super) fn buses(&self) -> Vec<BusId> {
        self.displays.iter().map(|d| bus_of(d)).collect()
    }

    /// The selected monitor's bus; there must be at least one monitor.
    pub(super) fn selected_bus(&self) -> BusId {
        bus_of(&self.displays[self.selected])
    }

    pub(super) fn busy(&self, bus: BusId) -> bool {
        self.pending.contains_key(&bus) || self.writing.contains(&bus)
    }

    pub(super) fn write_gen(&self, bus: BusId) -> u64 {
        self.write_gen.get(&bus).copied().unwrap_or(0)
    }

    pub(super) fn label(&self, bus: BusId) -> String {
        self.displays
            .iter()
            .find(|d| d.bus() == Some(bus))
            .map_or_else(|| "?".to_owned(), |d| d.label())
    }

    pub(super) fn model_name(&self, bus: BusId) -> String {
        self.displays
            .iter()
            .find(|d| d.bus() == Some(bus))
            .map_or_else(|| "display".to_owned(), |d| d.model_name().to_owned())
    }

    /// Earliest pending debounce deadline, if any.
    pub(super) fn next_deadline(&self) -> Option<Instant> {
        self.deadlines.values().copied().min()
    }

    /// Establish a `Link` across all detected monitors if every monitor has a
    /// known brightness. Returns `true` if linked.
    pub(super) fn try_enable_link(&mut self) -> bool {
        if self.displays.is_empty() {
            return false;
        }
        let values: Option<Vec<(BusId, Brightness)>> = self
            .buses()
            .into_iter()
            .map(|bus| self.shown(bus).map(|value| (bus, value)))
            .collect();

        if let (Some(values), Some(level)) = (values, self.shown(self.selected_bus())) {
            self.link = LinkState::Active(Link::new(values, level));
            true
        } else {
            false
        }
    }

    /// Readings, unless the bus has a write queued or running.
    pub(super) fn apply_reads(&mut self, values: Readings) {
        for (bus, value) in values {
            if !self.busy(bus) {
                self.values.insert(bus, value);
            }
        }
        if matches!(self.link, LinkState::Pending) {
            self.try_enable_link();
        }
    }
}
