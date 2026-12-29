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

//! Elm MVU application state, message handling, and event subscriptions.

use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use iced::keyboard::{self, Key as IcedKey, Modifiers, key::Named};
use iced::mouse::ScrollDelta;
use iced::{Element, Event, Subscription, Task, event, time, window};
use lights_core::backend;
use lights_core::config::{Config, Preset};
use lights_core::controller::{Controller, View};
use lights_core::keys::{Action, Key, VimKeys};
use lights_core::types::{Brightness, BusId};

use crate::ipc::{self, InstanceGuard};
use crate::views;

const STATUS_DURATION: Duration = Duration::from_secs(4);
const DRAWER_ANIM_DURATION: Duration = Duration::from_millis(180);
/// Ignore transient `Unfocused` events emitted during X11 fullscreen map.
const STARTUP_FOCUS_GRACE: Duration = Duration::from_millis(250);
/// Brief confirmation delay so momentary X11 grabs (e.g. media keys) that
/// immediately return focus don't dismiss the overlay.
const UNFOCUS_CLOSE_DELAY: Duration = Duration::from_millis(100);

/// Signals pushed from background controller threads or the IPC listener.
#[derive(Debug, Clone)]
pub(crate) enum BackendSignal {
    Changed,
    Report(String),
    ToggleClose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DrawerPanel {
    Help,
    About,
}

#[derive(Debug, Clone, Copy)]
enum FocusState {
    /// Waiting for initial focus and startup grace to finish.
    Starting {
        opened_at: Instant,
        seen_focus: bool,
    },
    /// Window has been focused and is currently active.
    Focused,
    /// Focus was lost; closes once `deadline` elapses unless focus returns.
    Unfocused { deadline: Instant },
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Backend(BackendSignal),
    WindowOpened(window::Id),
    WindowFocused,
    WindowUnfocused,
    KeyPressed {
        key: IcedKey,
        modifiers: Modifiers,
        captured: bool,
    },
    Tick(Instant),
    AnimFrame(Instant),
    SelectBus(BusId),
    ClickStep(BusId, i32),
    SliderChanged(BusId, u8),
    TileScroll(BusId, ScrollDelta),
    ToggleDark(BusId),
    ToggleLock,
    Sync,
    Reload,
    ToggleDrawer(DrawerPanel),
    CloseDrawer,
    ApplyPreset(Brightness),
    TogglePresetManage,
    PresetLevelInput(String),
    PresetNameInput(String),
    SavePreset,
    DeletePreset(String),
    RequestQuit,
    ShutdownDone,
}

/// Hashable wrapper so `Subscription::run_with` receives the `async_channel`
/// receiver once without recreating the stream on every update.
struct SignalChannel {
    id: u64,
    rx: async_channel::Receiver<BackendSignal>,
}

impl Hash for SignalChannel {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}

pub(crate) struct App {
    controller: Controller,
    signals: async_channel::Receiver<BackendSignal>,
    instance: Option<InstanceGuard>,
    pub view: View,
    pub vim: VimKeys,
    /// Panel currently rendered inside the collapsible animated drawer.
    pub drawer_panel: Option<DrawerPanel>,
    /// Target logical open state (`None` when closing or closed).
    pub drawer_target: Option<DrawerPanel>,
    /// Eased interpolation progress (`0.0..=1.0`) for the current drawer transition.
    pub drawer_progress: f32,
    /// Monotonically incremented on each open/switch/close transition.
    pub drawer_gen: u64,
    drawer_anim_start: Option<Instant>,
    pub presets: Vec<Preset>,
    pub preset_manage: bool,
    pub preset_pick_mode: bool,
    pub preset_level_input: String,
    pub preset_name_input: String,
    pub status_message: Option<String>,
    status_deadline: Option<Instant>,
    config_path: Option<PathBuf>,
    focus: FocusState,
    quitting: bool,
}

impl App {
    pub(crate) fn boot() -> (Self, Task<Message>) {
        let (tx, rx) = async_channel::unbounded();

        let notify_tx = tx.clone();
        let report_tx = tx.clone();
        let controller = Controller::new(
            backend::from_env(),
            move || {
                let _ = notify_tx.send_blocking(BackendSignal::Changed);
            },
            move |msg| {
                let _ = report_tx.send_blocking(BackendSignal::Report(msg));
            },
        );

        let ipc_tx = tx;
        let instance = ipc::listen(move || {
            let _ = ipc_tx.send_blocking(BackendSignal::ToggleClose);
        });

        let (presets, linked, config_path, load_err) = match Config::load() {
            Ok(cfg) => (
                cfg.presets(),
                cfg.linked(),
                Some(cfg.file().to_path_buf()),
                None,
            ),
            Err(err) => (Vec::new(), false, Config::path(), Some(err.to_string())),
        };

        if linked {
            controller.set_linked_preference(true);
        }

        let view = controller.view();
        controller.start();

        let mut app = Self {
            controller,
            signals: rx,
            instance,
            view,
            vim: VimKeys::new(),
            drawer_panel: None,
            drawer_target: None,
            drawer_progress: 0.0,
            drawer_gen: 0,
            drawer_anim_start: None,
            presets,
            preset_manage: false,
            preset_pick_mode: false,
            preset_level_input: "60".to_owned(),
            preset_name_input: String::new(),
            status_message: None,
            status_deadline: None,
            config_path,
            focus: FocusState::Starting {
                opened_at: Instant::now(),
                seen_focus: false,
            },
            quitting: false,
        };

        if let Some(err) = load_err {
            app.show_status(err);
        }

        (app, Task::none())
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Backend(signal) => {
                // Drain any coalesced backend signals in one update pass.
                let mut changed = false;
                let mut close = false;
                let mut next = Some(signal);

                while let Some(sig) = next {
                    match sig {
                        BackendSignal::Changed => changed = true,
                        BackendSignal::Report(msg) => self.show_status(msg),
                        BackendSignal::ToggleClose => close = true,
                    }
                    next = self.signals.try_recv().ok();
                }

                if changed {
                    self.view = self.controller.view();
                }

                if close {
                    return self.begin_quit();
                }

                Task::none()
            }

            Message::WindowOpened(id) => {
                self.focus = FocusState::Starting {
                    opened_at: Instant::now(),
                    seen_focus: false,
                };
                Task::batch([
                    window::set_mode(id, window::Mode::Fullscreen),
                    window::gain_focus(id),
                ])
            }

            Message::WindowFocused => {
                self.focus = match self.focus {
                    FocusState::Starting { opened_at, .. }
                        if opened_at.elapsed() < STARTUP_FOCUS_GRACE =>
                    {
                        FocusState::Starting {
                            opened_at,
                            seen_focus: true,
                        }
                    }
                    _ => FocusState::Focused,
                };
                Task::none()
            }

            Message::WindowUnfocused => {
                let can_close = match self.focus {
                    FocusState::Focused => true,
                    FocusState::Starting {
                        opened_at,
                        seen_focus,
                    } => seen_focus && opened_at.elapsed() >= STARTUP_FOCUS_GRACE,
                    FocusState::Unfocused { .. } => false,
                };
                if can_close {
                    self.focus = FocusState::Unfocused {
                        deadline: Instant::now() + UNFOCUS_CLOSE_DELAY,
                    };
                }
                Task::none()
            }

            Message::RequestQuit => self.begin_quit(),

            Message::ShutdownDone => iced::exit(),

            Message::Tick(now) => {
                if self.status_deadline.is_some_and(|dl| now >= dl) {
                    self.status_message = None;
                    self.status_deadline = None;
                }
                if let FocusState::Unfocused { deadline } = self.focus
                    && now >= deadline
                {
                    return self.begin_quit();
                }
                Task::none()
            }

            Message::AnimFrame(now) => {
                self.advance_drawer(now);
                Task::none()
            }

            Message::KeyPressed {
                key,
                modifiers,
                captured,
            } => self.on_key_pressed(&key, modifiers, captured),

            Message::SelectBus(bus) => {
                self.controller.select_bus(bus);
                self.view = self.controller.view();
                Task::none()
            }

            Message::ClickStep(bus, steps) => {
                self.controller.click_step(bus, steps);
                self.view = self.controller.view();
                Task::none()
            }

            Message::SliderChanged(bus, raw) => {
                self.controller.select_bus(bus);
                self.controller
                    .set_level(Brightness::clamped(i32::from(raw)), Some(bus));
                self.view = self.controller.view();
                Task::none()
            }

            Message::TileScroll(bus, delta) => {
                let y = match delta {
                    ScrollDelta::Lines { y, .. } | ScrollDelta::Pixels { y, .. } => y,
                };
                if y.abs() > f32::EPSILON {
                    let dir = if y > 0.0 { 1 } else { -1 };
                    self.controller.click_step(bus, dir);
                    self.view = self.controller.view();
                }
                Task::none()
            }

            Message::ToggleDark(bus) => {
                self.controller.toggle_dark(bus);
                self.view = self.controller.view();
                Task::none()
            }

            Message::ToggleLock => {
                self.toggle_lock();
                Task::none()
            }

            Message::Sync => {
                self.controller.sync();
                self.view = self.controller.view();
                Task::none()
            }

            Message::Reload => {
                self.reload_presets();
                self.controller.reload();
                self.show_status("re-detecting monitors…".to_owned());
                Task::none()
            }

            Message::ToggleDrawer(panel) => {
                self.preset_pick_mode = false;
                if self.drawer_target == Some(panel) {
                    self.collapse_drawer();
                } else {
                    self.open_drawer(panel);
                }
                Task::none()
            }

            Message::CloseDrawer => {
                self.collapse_drawer();
                Task::none()
            }

            Message::ApplyPreset(level) => {
                self.preset_pick_mode = false;
                self.controller.set_all(level);
                self.view = self.controller.view();
                self.show_status(format!("preset: set all monitors to {level}"));
                Task::none()
            }

            Message::TogglePresetManage => {
                self.preset_manage = !self.preset_manage;
                self.preset_pick_mode = false;
                if self.preset_manage {
                    self.reload_presets();
                }
                Task::none()
            }

            Message::PresetLevelInput(value) => {
                // Allow only up to 3 ASCII digits in the level input.
                if value.len() <= 3 && value.bytes().all(|b| b.is_ascii_digit()) {
                    self.preset_level_input = value;
                }
                Task::none()
            }

            Message::PresetNameInput(value) => {
                self.preset_name_input = value;
                Task::none()
            }

            Message::SavePreset => {
                self.save_preset();
                Task::none()
            }

            Message::DeletePreset(name) => {
                self.delete_preset(&name);
                Task::none()
            }
        }
    }

    pub(crate) fn view(&self) -> Element<'_, Message> {
        views::root(self)
    }

    pub(crate) fn subscription(&self) -> Subscription<Message> {
        let backend_sub = Subscription::run_with(
            SignalChannel {
                id: 1,
                rx: self.signals.clone(),
            },
            |data| data.rx.clone(),
        )
        .map(Message::Backend);

        let window_events = window::events().filter_map(|(id, ev)| match ev {
            window::Event::Opened { .. } => Some(Message::WindowOpened(id)),
            window::Event::CloseRequested => Some(Message::RequestQuit),
            window::Event::Focused => Some(Message::WindowFocused),
            window::Event::Unfocused => Some(Message::WindowUnfocused),
            _ => None,
        });

        let keyboard_sub = event::listen_with(|ev, status, _| match ev {
            Event::Keyboard(keyboard::Event::KeyPressed {
                modified_key,
                modifiers,
                ..
            }) => Some(Message::KeyPressed {
                key: modified_key,
                modifiers,
                captured: status == event::Status::Captured,
            }),
            _ => None,
        });

        let mut subs = vec![backend_sub, window_events, keyboard_sub];

        if matches!(self.focus, FocusState::Unfocused { .. }) {
            subs.push(time::every(Duration::from_millis(50)).map(Message::Tick));
        } else if self.status_deadline.is_some() {
            subs.push(time::every(Duration::from_millis(250)).map(Message::Tick));
        }

        if self.drawer_anim_start.is_some() {
            subs.push(window::frames().map(Message::AnimFrame));
        }

        Subscription::batch(subs)
    }

    fn open_drawer(&mut self, panel: DrawerPanel) {
        self.drawer_panel = Some(panel);
        self.drawer_target = Some(panel);
        self.drawer_gen = self.drawer_gen.wrapping_add(1);
        self.drawer_progress = 0.0;
        self.drawer_anim_start = Some(Instant::now());
    }

    fn collapse_drawer(&mut self) {
        if self.drawer_panel.is_none() {
            return;
        }
        self.drawer_target = None;
        self.drawer_gen = self.drawer_gen.wrapping_add(1);
        self.drawer_progress = 0.0;
        self.drawer_anim_start = Some(Instant::now());
    }

    fn advance_drawer(&mut self, now: Instant) {
        let Some(start) = self.drawer_anim_start else {
            return;
        };
        let elapsed = now.saturating_duration_since(start);
        let raw_t = (elapsed.as_secs_f32() / DRAWER_ANIM_DURATION.as_secs_f32()).clamp(0.0, 1.0);
        // Smooth ease-out cubic: quick response, gentle landing.
        self.drawer_progress = 1.0 - (1.0 - raw_t).powi(3);

        if raw_t >= 1.0 {
            self.drawer_progress = 1.0;
            self.drawer_anim_start = None;
            if self.drawer_target.is_none() {
                self.drawer_panel = None;
            }
        }
    }

    fn toggle_lock(&mut self) {
        if let Some(linked) = self.controller.toggle_lock() {
            self.persist_linked(linked);
        }
        self.view = self.controller.view();
    }

    fn persist_linked(&mut self, linked: bool) {
        let Some(path) = self.config_path.clone() else {
            return;
        };
        match Config::load_from(path) {
            Ok(mut cfg) => {
                cfg.set_linked(linked);
                if let Err(err) = cfg.save() {
                    self.show_status(err.to_string());
                }
            }
            Err(err) => self.show_status(err.to_string()),
        }
    }

    fn show_status(&mut self, msg: String) {
        self.status_message = Some(msg);
        self.status_deadline = Some(Instant::now() + STATUS_DURATION);
    }

    fn reload_presets(&mut self) {
        match Config::load() {
            Ok(cfg) => self.presets = cfg.presets(),
            Err(err) => self.show_status(err.to_string()),
        }
    }

    fn save_preset(&mut self) {
        let Ok(raw) = self.preset_level_input.trim().parse::<i32>() else {
            self.show_status("enter a brightness percentage (0–100)".to_owned());
            return;
        };
        let level = Brightness::clamped(raw);
        let trimmed_name = self.preset_name_input.trim();
        let key = if trimmed_name.is_empty() {
            format!("p{}", level.get())
        } else {
            trimmed_name.to_owned()
        };

        match Config::load() {
            Ok(mut cfg) => {
                cfg.set_preset(&key, level);
                if let Err(err) = cfg.save() {
                    self.show_status(err.to_string());
                } else {
                    self.presets = cfg.presets();
                    self.preset_name_input.clear();
                    self.show_status(format!("saved {level} preset"));
                }
            }
            Err(err) => self.show_status(err.to_string()),
        }
    }

    fn delete_preset(&mut self, name: &str) {
        match Config::load() {
            Ok(mut cfg) => {
                cfg.remove_preset(name);
                if let Err(err) = cfg.save() {
                    self.show_status(err.to_string());
                } else {
                    self.presets = cfg.presets();
                    self.show_status(format!("removed preset \"{name}\""));
                }
            }
            Err(err) => self.show_status(err.to_string()),
        }
    }

    fn on_key_pressed(
        &mut self,
        key: &IcedKey,
        modifiers: Modifiers,
        captured: bool,
    ) -> Task<Message> {
        // Always let Ctrl+Q / Ctrl+C quit cleanly.
        if modifiers.control() {
            if matches!(key, IcedKey::Character(c) if matches!(c.as_str(), "q" | "Q" | "c" | "C")) {
                return self.begin_quit();
            }
            return Task::none();
        }

        if modifiers.alt() || modifiers.logo() {
            return Task::none();
        }

        // Let text inputs own typing, except Escape cancels manage mode.
        if captured {
            if matches!(key, IcedKey::Named(Named::Escape)) && self.preset_manage {
                self.preset_manage = false;
            }
            return Task::none();
        }

        let Some(mapped) = map_key(key) else {
            return Task::none();
        };

        // Handle quick preset picking after pressing `p`.
        if self.preset_pick_mode {
            self.preset_pick_mode = false;
            if mapped == Key::Escape {
                return Task::none();
            }
            if let Key::Char(digit @ '1'..='9') = mapped {
                let idx = (digit as u8 - b'1') as usize;
                if let Some(preset) = self.presets.get(idx) {
                    let level = preset.level;
                    self.controller.set_all(level);
                    self.view = self.controller.view();
                    self.show_status(format!("preset: set all monitors to {level}"));
                }
                return Task::none();
            }
        }

        // Esc layered dismissal: vim pending -> open drawer -> preset manage -> quit overlay.
        if mapped == Key::Escape {
            if self.vim.has_pending() {
                self.vim.reset();
                return Task::none();
            }
            if self.drawer_target.is_some() {
                self.collapse_drawer();
                return Task::none();
            }
            if self.preset_manage {
                self.preset_manage = false;
                return Task::none();
            }
            return self.begin_quit();
        }

        // While a drawer is open, `?` toggles Help and `q` closes.
        if let Some(open_panel) = self.drawer_target {
            match mapped {
                Key::Char('?') if open_panel == DrawerPanel::Help => {
                    self.collapse_drawer();
                }
                Key::Char('q') => return self.begin_quit(),
                _ => {}
            }
            return Task::none();
        }

        if let Some(action) = self.vim.feed(mapped) {
            return self.run_action(action);
        }

        Task::none()
    }

    fn run_action(&mut self, action: Action) -> Task<Message> {
        match action {
            Action::Pending => {}
            Action::Select(delta) => {
                self.controller.select(delta);
                self.view = self.controller.view();
            }
            Action::Step(steps) => {
                self.controller.step(steps, None);
                self.view = self.controller.view();
            }
            Action::Set(level) => {
                self.controller.set_level(level, None);
                self.view = self.controller.view();
            }
            Action::Lock => {
                self.toggle_lock();
            }
            Action::Sync => {
                self.controller.sync();
                self.view = self.controller.view();
            }
            Action::Presets => {
                self.reload_presets();
                self.preset_pick_mode = true;
            }
            Action::Reload => {
                self.reload_presets();
                self.controller.reload();
                self.show_status("re-detecting monitors…".to_owned());
            }
            Action::Help => {
                self.open_drawer(DrawerPanel::Help);
            }
            Action::Quit => return self.begin_quit(),
        }
        Task::none()
    }

    /// Release the IPC socket immediately, flush pending debounced writes in
    /// parallel on a background thread, then exit cleanly.
    fn begin_quit(&mut self) -> Task<Message> {
        if self.quitting {
            return Task::none();
        }
        self.quitting = true;
        self.instance = None;

        let controller = self.controller.clone();
        let (done_tx, done_rx) = async_channel::bounded(1);
        thread::spawn(move || {
            controller.shutdown();
            let _ = done_tx.send_blocking(());
        });

        Task::perform(
            async move {
                let _ = done_rx.recv().await;
            },
            |()| Message::ShutdownDone,
        )
    }
}

fn map_key(key: &IcedKey) -> Option<Key> {
    match key {
        IcedKey::Named(Named::ArrowLeft) => Some(Key::Left),
        IcedKey::Named(Named::ArrowRight) => Some(Key::Right),
        IcedKey::Named(Named::ArrowUp) => Some(Key::Up),
        IcedKey::Named(Named::ArrowDown) => Some(Key::Down),
        IcedKey::Named(Named::Escape) => Some(Key::Escape),
        IcedKey::Character(s) => {
            let mut chars = s.chars();
            let c = chars.next()?;
            (chars.next().is_none() && !c.is_control()).then_some(Key::Char(c))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lights_core::backend::Fake;
    use std::sync::Arc;

    fn test_app(monitors: u32) -> App {
        let (tx, rx) = async_channel::unbounded();
        let notify = tx.clone();
        let controller = Controller::new(
            Arc::new(Fake::new(monitors, Duration::ZERO)),
            move || {
                let _ = notify.send_blocking(BackendSignal::Changed);
            },
            move |msg| {
                let _ = tx.send_blocking(BackendSignal::Report(msg));
            },
        );
        controller.reload();
        let deadline = Instant::now() + Duration::from_secs(5);
        while !controller.view().detected {
            assert!(Instant::now() < deadline, "detection timed out");
            thread::sleep(Duration::from_millis(5));
        }
        let view = controller.view();
        App {
            controller,
            signals: rx,
            instance: None,
            view,
            vim: VimKeys::new(),
            drawer_panel: None,
            drawer_target: None,
            drawer_progress: 0.0,
            drawer_gen: 0,
            drawer_anim_start: None,
            presets: vec![
                Preset {
                    name: "day".to_owned(),
                    level: Brightness::clamped(80),
                },
                Preset {
                    name: "night".to_owned(),
                    level: Brightness::clamped(30),
                },
            ],
            preset_manage: false,
            preset_pick_mode: false,
            preset_level_input: "60".to_owned(),
            preset_name_input: String::new(),
            status_message: None,
            status_deadline: None,
            config_path: None,
            focus: FocusState::Starting {
                opened_at: Instant::now()
                    .checked_sub(Duration::from_secs(1))
                    .unwrap_or_else(Instant::now),
                seen_focus: false,
            },
            quitting: false,
        }
    }

    #[test]
    fn auto_closes_after_sustained_unfocus_but_survives_brief_grab() {
        let mut app = test_app(1);

        // Unfocus before ever gaining focus is ignored.
        let _ = app.update(Message::WindowUnfocused);
        assert!(!matches!(app.focus, FocusState::Unfocused { .. }));

        // Gain focus, then briefly lose and regain focus (e.g. X11 media key grab).
        let _ = app.update(Message::WindowFocused);
        let _ = app.update(Message::WindowUnfocused);
        assert!(matches!(app.focus, FocusState::Unfocused { .. }));
        let _ = app.update(Message::WindowFocused);
        assert!(matches!(app.focus, FocusState::Focused));
        assert!(!app.quitting);

        // Sustained focus loss closes after UNFOCUS_CLOSE_DELAY.
        let _ = app.update(Message::WindowUnfocused);
        let after = Instant::now() + UNFOCUS_CLOSE_DELAY + Duration::from_millis(10);
        let _ = app.update(Message::Tick(after));
        assert!(app.quitting);
    }

    #[test]
    fn slider_dark_toggle_and_preset_pick_update_state() {
        let mut app = test_app(2);
        let bus0 = app.view.monitors[0].bus;

        // Smooth 1% slider update
        let _ = app.update(Message::SliderChanged(bus0, 63));
        assert_eq!(app.view.monitors[0].value, Some(Brightness::clamped(63)));

        // Dark toggle -> 0% -> restore 63%
        let _ = app.update(Message::ToggleDark(bus0));
        assert_eq!(app.view.monitors[0].value, Some(Brightness::MIN));
        let _ = app.update(Message::ToggleDark(bus0));
        assert_eq!(app.view.monitors[0].value, Some(Brightness::clamped(63)));

        // Keyboard `p` then `1` applies the first loaded preset to all monitors
        let _ = app.update(Message::KeyPressed {
            key: IcedKey::Character("p".into()),
            modifiers: Modifiers::empty(),
            captured: false,
        });
        assert!(app.preset_pick_mode);
        let expected_level = app.presets.first().map(|p| p.level);
        let _ = app.update(Message::KeyPressed {
            key: IcedKey::Character("1".into()),
            modifiers: Modifiers::empty(),
            captured: false,
        });
        assert!(!app.preset_pick_mode);
        if let Some(level) = expected_level {
            assert!(app.view.all_at(level));
        }

        // Help drawer animates open to full intrinsic height and collapses on Esc
        let _ = app.update(Message::KeyPressed {
            key: IcedKey::Character("?".into()),
            modifiers: Modifiers::empty(),
            captured: false,
        });
        assert_eq!(app.drawer_target, Some(DrawerPanel::Help));
        assert!(app.drawer_anim_start.is_some());
        let later = Instant::now() + DRAWER_ANIM_DURATION + Duration::from_millis(20);
        let _ = app.update(Message::AnimFrame(later));
        assert!((app.drawer_progress - 1.0).abs() < 0.01);
        assert!(app.drawer_anim_start.is_none());

        let _ = app.update(Message::KeyPressed {
            key: IcedKey::Named(Named::Escape),
            modifiers: Modifiers::empty(),
            captured: false,
        });
        assert_eq!(app.drawer_target, None);
        assert!(app.drawer_anim_start.is_some());
        assert!(!app.quitting);
        let later = Instant::now() + DRAWER_ANIM_DURATION + Duration::from_millis(20);
        let _ = app.update(Message::AnimFrame(later));
        assert!((app.drawer_progress - 1.0).abs() < 0.01);
        assert_eq!(app.drawer_panel, None);

        // Idle Esc triggers quit + shutdown
        let _ = app.update(Message::KeyPressed {
            key: IcedKey::Named(Named::Escape),
            modifiers: Modifiers::empty(),
            captured: false,
        });
        assert!(app.quitting);
    }
}
