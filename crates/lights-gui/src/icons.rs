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

//! Embedded SVG icon handles compiled directly into the binary (zero disk I/O).

use std::sync::LazyLock;

use iced::widget::svg;

const BULB_SVG: &[u8] = br##"<svg width="15" height="20" viewBox="4.5 2 15 20" fill="none" xmlns="http://www.w3.org/2000/svg"><path d="M12 2a7 7 0 0 0-4 12.74V17a1 1 0 0 0 1 1h6a1 1 0 0 0 1-1v-2.26A7 7 0 0 0 12 2Zm0 4a3 3 0 0 1 3 3c0 1.3-.84 2.4-2 2.82V13h-2v-1.18A3 3 0 0 1 12 6Zm-2.5 13.5a.5.5 0 0 0 .5.5h4a.5.5 0 0 0 .5-.5V19h-5v.5ZM10.5 21a.5.5 0 0 0 .5.5h2a.5.5 0 0 0 .5-.5v-.5h-3v.5Z" fill="#ffffff"/></svg>"##;
const BRIGHTNESS_HIGH_SVG: &[u8] = include_bytes!(
    "../assets/icons/hicolor/scalable/actions/ic_fluent_brightness_high_24_filled-symbolic.svg"
);
const BRIGHTNESS_LOW_SVG: &[u8] = include_bytes!(
    "../assets/icons/hicolor/scalable/actions/ic_fluent_brightness_low_24_filled-symbolic.svg"
);
const LINKED_SVG: &[u8] = include_bytes!(
    "../assets/icons/hicolor/scalable/actions/ic_fluent_link_24_filled-symbolic.svg"
);
const SEPARATE_SVG: &[u8] = include_bytes!(
    "../assets/icons/hicolor/scalable/actions/ic_fluent_link_dismiss_24_filled-symbolic.svg"
);
const ADD_SVG: &[u8] =
    include_bytes!("../assets/icons/hicolor/scalable/actions/ic_fluent_add_24_filled-symbolic.svg");
const SUBTRACT_SVG: &[u8] = include_bytes!(
    "../assets/icons/hicolor/scalable/actions/ic_fluent_subtract_24_filled-symbolic.svg"
);

const MOON_SVG: &[u8] = br##"<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" xmlns="http://www.w3.org/2000/svg"><path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"/></svg>"##;
const REFRESH_SVG: &[u8] = br##"<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" xmlns="http://www.w3.org/2000/svg"><path d="M21 12a9 9 0 1 1-2.64-6.36"/><polyline points="21 3 21 9 15 9"/></svg>"##;
const HELP_SVG: &[u8] = br##"<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" xmlns="http://www.w3.org/2000/svg"><circle cx="12" cy="12" r="10"/><path d="M9.09 9a3 3 0 0 1 5.83 1c0 2-3 3-3 3"/><line x1="12" y1="17" x2="12.01" y2="17"/></svg>"##;
const INFO_SVG: &[u8] = br##"<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" xmlns="http://www.w3.org/2000/svg"><circle cx="12" cy="12" r="10"/><line x1="12" y1="16" x2="12" y2="12"/><line x1="12" y1="8" x2="12.01" y2="8"/></svg>"##;
const CLOSE_SVG: &[u8] = br##"<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" xmlns="http://www.w3.org/2000/svg"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg>"##;

const ARROW_LEFT_SVG: &[u8] = br##"<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="#ffffff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" xmlns="http://www.w3.org/2000/svg"><path d="M12.5 8H3.5"/><path d="M7 4.5L3.5 8L7 11.5"/></svg>"##;
const ARROW_RIGHT_SVG: &[u8] = br##"<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="#ffffff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" xmlns="http://www.w3.org/2000/svg"><path d="M3.5 8H12.5"/><path d="M9 4.5L12.5 8L9 11.5"/></svg>"##;
const ARROW_UP_SVG: &[u8] = br##"<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="#ffffff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" xmlns="http://www.w3.org/2000/svg"><path d="M8 12.5V3.5"/><path d="M4.5 7L8 3.5L11.5 7"/></svg>"##;
const ARROW_DOWN_SVG: &[u8] = br##"<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="#ffffff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" xmlns="http://www.w3.org/2000/svg"><path d="M8 3.5V12.5"/><path d="M4.5 9L8 12.5L11.5 9"/></svg>"##;

/// Cached handles so every `view()` pass clones an `Arc`-backed handle in O(1).
pub(crate) struct Handles {
    pub app: svg::Handle,
    pub brightness_high: svg::Handle,
    pub brightness_low: svg::Handle,
    pub linked: svg::Handle,
    pub separate: svg::Handle,
    pub add: svg::Handle,
    pub subtract: svg::Handle,
    pub moon: svg::Handle,
    pub refresh: svg::Handle,
    pub help: svg::Handle,
    pub info: svg::Handle,
    pub close: svg::Handle,
    pub arrow_left: svg::Handle,
    pub arrow_right: svg::Handle,
    pub arrow_up: svg::Handle,
    pub arrow_down: svg::Handle,
}

static HANDLES: LazyLock<Handles> = LazyLock::new(|| Handles {
    app: svg::Handle::from_memory(BULB_SVG),
    brightness_high: svg::Handle::from_memory(BRIGHTNESS_HIGH_SVG),
    brightness_low: svg::Handle::from_memory(BRIGHTNESS_LOW_SVG),
    linked: svg::Handle::from_memory(LINKED_SVG),
    separate: svg::Handle::from_memory(SEPARATE_SVG),
    add: svg::Handle::from_memory(ADD_SVG),
    subtract: svg::Handle::from_memory(SUBTRACT_SVG),
    moon: svg::Handle::from_memory(MOON_SVG),
    refresh: svg::Handle::from_memory(REFRESH_SVG),
    help: svg::Handle::from_memory(HELP_SVG),
    info: svg::Handle::from_memory(INFO_SVG),
    close: svg::Handle::from_memory(CLOSE_SVG),
    arrow_left: svg::Handle::from_memory(ARROW_LEFT_SVG),
    arrow_right: svg::Handle::from_memory(ARROW_RIGHT_SVG),
    arrow_up: svg::Handle::from_memory(ARROW_UP_SVG),
    arrow_down: svg::Handle::from_memory(ARROW_DOWN_SVG),
});

pub(crate) fn get() -> &'static Handles {
    &HANDLES
}
