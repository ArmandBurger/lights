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

//! Strong domain newtypes shared across `lights`.

use std::fmt;

/// A validated monitor brightness percentage in `0..=100`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Brightness(u8);

impl Brightness {
    pub const MIN: Self = Self(0);
    pub const MAX: Self = Self(100);
    pub const DEFAULT_RESTORE: Self = Self(50);

    /// Create a `Brightness` if `value` is within `0..=100`.
    pub const fn new(value: u8) -> Option<Self> {
        if value <= Self::MAX.0 {
            Some(Self(value))
        } else {
            None
        }
    }

    /// Clamp an arbitrary signed integer into `0..=100`.
    pub const fn clamped(value: i32) -> Self {
        if value <= 0 {
            Self::MIN
        } else if value >= 100 {
            Self::MAX
        } else {
            Self(value as u8)
        }
    }

    pub const fn get(self) -> u8 {
        self.0
    }

    pub const fn as_i32(self) -> i32 {
        self.0 as i32
    }

    pub const fn as_f32(self) -> f32 {
        self.0 as f32
    }

    pub const fn is_dark(self) -> bool {
        self.0 == 0
    }
}

impl fmt::Display for Brightness {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}%", self.0)
    }
}

/// An I2C bus number used to address a monitor directly via `ddcutil --bus N`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusId(u32);

impl BusId {
    pub const fn new(bus: u32) -> Self {
        Self(bus)
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

impl fmt::Display for BusId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brightness_bounds_and_clamping() {
        assert_eq!(Brightness::new(0), Some(Brightness::MIN));
        assert_eq!(Brightness::new(100), Some(Brightness::MAX));
        assert_eq!(Brightness::new(101), None);
        assert_eq!(Brightness::clamped(-20), Brightness::MIN);
        assert_eq!(Brightness::clamped(140), Brightness::MAX);
        assert_eq!(Brightness::clamped(73).get(), 73);
        assert_eq!(Brightness::clamped(73).to_string(), "73%");
        assert!(Brightness::MIN.is_dark());
        assert!(!Brightness::clamped(1).is_dark());
    }
}
