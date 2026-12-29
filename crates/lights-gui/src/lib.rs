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

//! Iced fullscreen transparent overlay desktop UI for `lights`.
//!
//! Renders a borderless, fullscreen, always-on-top ARGB transparent window on
//! the active monitor with a dimmed click-to-dismiss scrim behind the centered
//! floating HUD.

mod app;
mod icons;
mod ipc;
mod theme;
mod views;

use iced::{Theme, window};

use crate::app::App;

pub const APP_ID: &str = "io.github.armandburger.lights";

/// Run the desktop overlay until dismissed; returns the exit status.
///
/// If an overlay is already running, signals it to close cleanly and returns
/// immediately (hotkey-friendly toggle behavior).
pub fn run() -> i32 {
    if ipc::toggle_existing() {
        return 0;
    }

    let window_settings = window::Settings {
        fullscreen: true,
        decorations: false,
        transparent: true,
        resizable: true,
        level: window::Level::AlwaysOnTop,
        exit_on_close_request: false,
        platform_specific: window::settings::PlatformSpecific {
            application_id: APP_ID.to_owned(),
            override_redirect: false,
        },
        ..window::Settings::default()
    };

    let result = iced::application(App::boot, App::update, App::view)
        .title("lights")
        .window(window_settings)
        .theme(|_: &App| Theme::Dark)
        .style(|_: &App, _: &Theme| iced::theme::Style {
            background_color: theme::SCRIM,
            text_color: theme::TEXT_PRIMARY,
        })
        .subscription(App::subscription)
        .antialiasing(true)
        .run();

    match result {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("error: {err}");
            1
        }
    }
}
