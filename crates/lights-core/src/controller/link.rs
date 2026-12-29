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

//! Linked monitors move together and keep their differences in brightness.

use std::collections::HashMap;

use crate::types::{Brightness, BusId};

pub(super) struct Link {
    /// The reference brightness. It may lie past 0 or 100, so a monitor
    /// pushed against a limit gets its offset back on the way out.
    level: i32,
    /// Bus -> brightness relative to `level`.
    offsets: HashMap<BusId, i32>,
}

impl Link {
    /// Link monitors at their current `values`, measured from `level`.
    pub(super) fn new(
        values: impl IntoIterator<Item = (BusId, Brightness)>,
        level: Brightness,
    ) -> Self {
        let base = level.as_i32();
        Self {
            level: base,
            offsets: values
                .into_iter()
                .map(|(bus, value)| (bus, value.as_i32() - base))
                .collect(),
        }
    }

    fn offset(&self, bus: BusId) -> i32 {
        self.offsets.get(&bus).copied().unwrap_or(0)
    }

    /// `bus`'s brightness before clamping to `0..=100`.
    pub(super) fn unclamped(&self, bus: BusId) -> i32 {
        self.level + self.offset(bus)
    }

    /// Move everything so `bus` is at `value`, stopping once every monitor
    /// is at 0 (or 100).
    pub(super) fn move_to(&mut self, bus: BusId, value: i32) {
        let lowest = -self.offsets.values().copied().max().unwrap_or(0);
        let highest = 100 - self.offsets.values().copied().min().unwrap_or(0);
        self.level = (value - self.offset(bus)).clamp(lowest, highest);
    }

    /// Bus -> clamped target brightness.
    pub(super) fn targets(&self) -> Vec<(BusId, Brightness)> {
        self.offsets
            .iter()
            .map(|(&bus, &offset)| (bus, Brightness::clamped(self.level + offset)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(v: i32) -> Brightness {
        Brightness::clamped(v)
    }

    fn sorted(link: &Link) -> Vec<(BusId, Brightness)> {
        let mut targets = link.targets();
        targets.sort_unstable();
        targets
    }

    #[test]
    fn keeps_offsets_through_the_limits() {
        let (b1, b2) = (BusId::new(1), BusId::new(2));
        let mut link = Link::new([(b1, b(20)), (b2, b(35))], b(35));
        link.move_to(b2, 100);
        assert_eq!(sorted(&link), [(b1, b(85)), (b2, b(100))]);

        link.move_to(b2, 140);
        assert_eq!(sorted(&link), [(b1, b(100)), (b2, b(100))]);
        assert_eq!(link.unclamped(b2), 115);

        link.move_to(b2, 110);
        assert_eq!(sorted(&link), [(b1, b(95)), (b2, b(100))]);

        link.move_to(b1, -50);
        assert_eq!(sorted(&link), [(b1, b(0)), (b2, b(0))]);
        assert_eq!(link.unclamped(b1), -15);
    }
}
