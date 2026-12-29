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

//! Brightness state shared by the TUI and the Iced desktop overlay.
//!
//! Every `ddcutil` call takes a few hundred milliseconds, so all of them run on
//! worker threads. Input updates the shown value immediately and updates a
//! per-bus deadline handled by a **single dedicated debounce scheduler thread**
//! (zero per-input thread spawning, even during rapid 1% slider drags). One
//! writer thread per bus applies the latest target. A polling thread refreshes
//! idle monitors every `REFRESH`.
//!
//! State is guarded by one mutex so lock ordering is trivially deadlock-free.
//! `notify` and `report` are never called while holding the mutex.

mod link;
mod state;
mod view;

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::backend::Backend;
use crate::brightness;
use crate::grid::Grid;
use crate::monitors::Display;
use crate::types::{Brightness, BusId};

use link::Link;
use state::{LinkState, Readings, State, bus_of};
pub use view::{MonitorView, View};

const REFRESH: Duration = Duration::from_millis(1500);
/// Quiet input time before a target is written.
const DEBOUNCE: Duration = Duration::from_millis(300);

type Notify = Box<dyn Fn() + Send + Sync>;
type Report = Box<dyn Fn(String) + Send + Sync>;

struct Inner {
    backend: Arc<dyn Backend>,
    notify: Notify,
    report: Report,
    state: Mutex<State>,
    debounce_wake: Condvar,
    poll_wake: Condvar,
}

/// Cheap to clone; clones share the same state.
#[derive(Clone)]
pub struct Controller {
    inner: Arc<Inner>,
}

impl Controller {
    /// Brightness change per key press, button click, or scroll tick, in percent.
    pub const STEP: i32 = 5;

    pub fn new(
        backend: Arc<dyn Backend>,
        notify: impl Fn() + Send + Sync + 'static,
        report: impl Fn(String) + Send + Sync + 'static,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                backend,
                notify: Box::new(notify),
                report: Box::new(report),
                state: Mutex::default(),
                debounce_wake: Condvar::new(),
                poll_wake: Condvar::new(),
            }),
        }
    }

    pub fn start(&self) {
        self.reload();
        let inner = self.inner.clone();
        thread::spawn(move || inner.poll_loop());
    }

    /// Re-detect monitors and read their brightness.
    pub fn reload(&self) {
        let inner = self.inner.clone();
        thread::spawn(move || inner.load());
    }

    /// Stop background loops and flush any still-debouncing targets in parallel.
    pub fn shutdown(&self) {
        let pending = {
            let mut guard = self.inner.lock();
            let st = &mut *guard;
            st.stopped = true;
            st.deadlines.clear();
            let pending: Vec<(BusId, Brightness)> = st
                .pending
                .drain()
                .filter(|(bus, _)| !st.writing.contains(bus))
                .collect();
            self.inner.debounce_wake.notify_all();
            self.inner.poll_wake.notify_all();
            pending
        };

        if pending.is_empty() {
            return;
        }

        // Flush all pending monitors concurrently to minimize close latency.
        thread::scope(|scope| {
            for (bus, value) in pending {
                let backend = &self.inner.backend;
                scope.spawn(move || {
                    let _ = backend.set(bus, value);
                });
            }
        });
    }

    pub fn view(&self) -> View {
        let st = self.inner.lock();
        let monitors = st
            .displays
            .iter()
            .enumerate()
            .map(|(pos, d)| {
                let bus = bus_of(d);

                MonitorView {
                    display: Arc::clone(d),
                    bus,
                    value: st.shown(bus),
                    busy: st.busy(bus),
                    selected: st.link.is_active() || pos == st.selected,
                }
            })
            .collect();
        View {
            detected: st.detected,
            locked: st.link.is_active() || (!st.detected && st.link.is_wanted()),
            layout: st.layout,
            monitors,
        }
    }

    pub fn select(&self, delta: i32) {
        {
            let mut st = self.inner.lock();
            let count = st.displays.len() as i32;

            if count == 0 {
                return;
            }

            st.selected = (st.selected as i32 + delta).rem_euclid(count) as usize;
        }

        (self.inner.notify)();
    }

    pub fn select_bus(&self, bus: BusId) {
        {
            let mut st = self.inner.lock();

            let Some(pos) = st.buses().iter().position(|&b| b == bus) else {
                return;
            };

            st.selected = pos;
        }

        (self.inner.notify)();
    }

    /// Move by `steps` steps of `STEP`, snapping to multiples of it.
    ///
    /// Applies to `bus` (default: the selected monitor), moving every
    /// monitor with it while locked.
    pub fn step(&self, steps: i32, bus: Option<BusId>) {
        if steps == 0 {
            return;
        }

        let delta = Self::STEP * steps.signum();
        self.inner.change(
            move |mut value| {
                for _ in 0..steps.unsigned_abs() {
                    value = brightness::snap_step(value, delta);
                }

                value
            },
            bus,
        );
    }

    /// Select `bus` and step its brightness.
    pub fn click_step(&self, bus: BusId, steps: i32) {
        self.select_bus(bus);
        self.step(steps, Some(bus));
    }

    /// Set exact brightness on `bus` (or the selected monitor), moving linked
    /// monitors relatively if locked.
    pub fn set_level(&self, value: Brightness, bus: Option<BusId>) {
        let target = value.as_i32();
        self.inner.change(move |_| target, bus);
    }

    /// Toggle a monitor between dark (`0%`) and its previous non-zero level
    /// (falling back to `50%` if it started at `0%`).
    pub fn toggle_dark(&self, bus: BusId) {
        let action = {
            let mut st = self.inner.lock();
            if let Some(pos) = st.buses().iter().position(|&b| b == bus) {
                st.selected = pos;
            }
            let model = st.model_name(bus);
            match st.shown(bus) {
                Some(current) if current.is_dark() => {
                    let restore = st
                        .saved_before_dark
                        .get(&bus)
                        .copied()
                        .filter(|b| !b.is_dark())
                        .unwrap_or(Brightness::DEFAULT_RESTORE);
                    Some((restore, format!("{model}: restored to {restore}")))
                }
                Some(current) => {
                    st.saved_before_dark.insert(bus, current);
                    Some((Brightness::MIN, format!("{model}: set to 0% (dark)")))
                }
                None => None,
            }
        };

        if let Some((target, message)) = action {
            self.set_level(target, Some(bus));
            (self.inner.report)(message);
        } else {
            let label = self.inner.lock().label(bus);
            (self.inner.report)(format!("display {label}: brightness unknown"));
        }
    }

    /// Set every monitor to exactly `value` (a preset). A link stays, with
    /// the monitors now even.
    pub fn set_all(&self, value: Brightness) {
        {
            let mut st = self.inner.lock();
            let buses = st.buses();

            if st.link.is_active() {
                st.link =
                    LinkState::Active(Link::new(buses.iter().map(|&bus| (bus, value)), value));
            }

            for bus in buses {
                if st.shown(bus) != Some(value) {
                    self.inner.queue(&mut st, bus, value);
                }
            }
        }

        (self.inner.notify)();
    }

    /// While locked and uneven, set every monitor to their average
    /// brightness, on the `STEP` grid, and keep them even from then on.
    pub fn sync(&self) {
        let level = {
            let st = self.inner.lock();

            if !st.link.is_active() {
                return;
            }

            let values: Option<Vec<Brightness>> =
                st.buses().into_iter().map(|b| st.shown(b)).collect();

            if values
                .as_ref()
                .is_some_and(|v| v.windows(2).all(|w| w[0] == w[1]))
            {
                return;
            }

            values.and_then(|values| brightness::snapped_mean(&values, Self::STEP))
        };

        match level {
            Some(level) => {
                self.set_all(level);
                (self.inner.report)(format!("synced: all monitors at {level}"));
            }
            None => (self.inner.report)("cannot sync: brightness unknown".to_owned()),
        }
    }

    /// Set the initial or persisted linked preference.
    ///
    /// If monitors are already detected and readable, links them immediately;
    /// otherwise they will be linked automatically as soon as detection finishes.
    pub fn set_linked_preference(&self, linked: bool) {
        {
            let mut st = self.inner.lock();
            if linked {
                if !st.link.is_active() {
                    st.link = LinkState::Pending;
                    st.try_enable_link();
                }
            } else {
                st.link = LinkState::Unlinked;
            }
        }

        (self.inner.notify)();
    }

    /// Lock (linking the monitors as they are now) or unlock.
    ///
    /// Returns `Some(new_linked)` when the linked preference changed so callers
    /// can persist it, or `None` if linking failed (e.g. brightness unknown).
    pub fn toggle_lock(&self) -> Option<bool> {
        let (changed, message) = {
            let mut st = self.inner.lock();

            if st.link.is_wanted() {
                st.link = LinkState::Unlinked;
                (Some(false), None)
            } else if st.displays.is_empty() {
                st.link = LinkState::Pending;
                (
                    Some(true),
                    Some("linked: will link monitors once detected".to_owned()),
                )
            } else if st.try_enable_link() {
                (
                    Some(true),
                    Some("linked: monitors move together, keeping their differences".to_owned()),
                )
            } else {
                (None, Some("cannot link: brightness unknown".to_owned()))
            }
        };

        if let Some(message) = message {
            (self.inner.report)(message);
        }

        (self.inner.notify)();
        changed
    }
}

impl Inner {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(self: &Arc<Self>, compute: impl Fn(i32) -> i32, bus: Option<BusId>) {
        let error = {
            let mut st = self.lock();

            if st.displays.is_empty() {
                return;
            }

            let bus = bus.unwrap_or_else(|| st.selected_bus());
            let shown = st.shown(bus);

            if let Some(link) = st.link.active_mut() {
                link.move_to(bus, compute(link.unclamped(bus)));
                let targets = link.targets();
                let mut changed = false;
                for (b, target) in targets {
                    if st.shown(b) != Some(target) {
                        self.queue(&mut st, b, target);
                        changed = true;
                    }
                }
                if !changed {
                    return;
                }
                None
            } else if let Some(base) = shown {
                let target = Brightness::clamped(compute(base.as_i32()));
                if st.shown(bus) == Some(target) {
                    return;
                }
                self.queue(&mut st, bus, target);
                None
            } else {
                Some(format!("display {}: brightness unknown", st.label(bus)))
            }
        };

        if let Some(error) = error {
            (self.report)(error);
        }

        (self.notify)();
    }

    /// Queue `value` for `bus` and schedule/refresh its deadline on the single
    /// debounce scheduler thread.
    fn queue(self: &Arc<Self>, st: &mut State, bus: BusId, value: Brightness) {
        st.pending.insert(bus, value);
        st.deadlines.insert(bus, Instant::now() + DEBOUNCE);

        if !st.debounce_started && !st.stopped {
            st.debounce_started = true;
            let inner = self.clone();
            thread::spawn(move || inner.debounce_loop());
        }

        self.debounce_wake.notify_one();
    }

    /// Single timer thread servicing debounce deadlines for every bus.
    fn debounce_loop(self: &Arc<Self>) {
        loop {
            let (to_start, should_notify) = {
                let mut st = self.lock();

                loop {
                    if st.stopped {
                        return;
                    }

                    match st.next_deadline() {
                        None => {
                            st = self
                                .debounce_wake
                                .wait(st)
                                .unwrap_or_else(PoisonError::into_inner);
                        }
                        Some(deadline) => {
                            let now = Instant::now();
                            if now >= deadline {
                                break;
                            }
                            let (guard, _) = self
                                .debounce_wake
                                .wait_timeout(st, deadline.saturating_duration_since(now))
                                .unwrap_or_else(PoisonError::into_inner);
                            st = guard;
                        }
                    }
                }

                let now = Instant::now();
                let expired: Vec<BusId> = st
                    .deadlines
                    .iter()
                    .filter_map(|(&bus, &dl)| (dl <= now).then_some(bus))
                    .collect();

                let mut to_start = Vec::new();
                let mut should_notify = false;

                for bus in expired {
                    st.deadlines.remove(&bus);

                    if st.writing.contains(&bus) {
                        continue; // Running writer picks up the new target.
                    }

                    // Input that netted out (e.g. + then -) needs no write.
                    if st.pending.get(&bus).copied() == st.values.get(&bus).copied().flatten() {
                        st.pending.remove(&bus);
                        should_notify = true;
                    } else if st.pending.contains_key(&bus) {
                        st.writing.insert(bus);
                        to_start.push(bus);
                    }
                }

                (to_start, should_notify)
            };

            for bus in to_start {
                let inner = self.clone();
                thread::spawn(move || inner.write_loop(bus));
            }

            if should_notify {
                (self.notify)();
            }
        }
    }

    fn write_loop(&self, bus: BusId) {
        loop {
            let target = {
                let mut st = self.lock();
                if st.stopped {
                    st.writing.remove(&bus);
                    return;
                }
                // New input arrived during the last write: let its debounce
                // finish; debounce_loop starts a new writer.
                let target = st
                    .pending
                    .get(&bus)
                    .copied()
                    .filter(|_| !st.deadlines.contains_key(&bus));
                if target.is_none() {
                    st.writing.remove(&bus);
                }

                target
            };

            let Some(target) = target else {
                break;
            };

            if self.backend.set(bus, target).is_err() {
                let label = {
                    let mut st = self.lock();
                    st.pending.remove(&bus);
                    st.writing.remove(&bus);
                    st.label(bus)
                };

                (self.report)(format!("display {label}: cannot adjust brightness"));
                break;
            }

            {
                let mut st = self.lock();
                st.values.insert(bus, Some(target));
                *st.write_gen.entry(bus).or_default() += 1;

                // Drop the target only if no newer one arrived during the write.
                if st.pending.get(&bus) == Some(&target) {
                    st.pending.remove(&bus);
                }
            }

            (self.notify)();
        }

        (self.notify)();
    }

    fn read_all(&self, buses: &[BusId]) -> Readings {
        thread::scope(|scope| {
            let reads: Vec<_> = buses
                .iter()
                .map(|&bus| (bus, scope.spawn(move || self.backend.get(bus).ok())))
                .collect();
            reads
                .into_iter()
                .map(|(bus, read)| (bus, read.join().ok().flatten()))
                .collect()
        })
    }

    fn load(&self) {
        fn same_topology(a: &[Arc<Display>], b: &[Arc<Display>]) -> bool {
            a.len() == b.len()
                && a.iter()
                    .zip(b)
                    .all(|(x, y)| x.bus() == y.bus() && x.model == y.model)
        }

        let mut displays: Vec<Arc<Display>> = match self.backend.detect() {
            Ok(found) => found
                .into_iter()
                .filter(Display::addressable)
                .map(Arc::new)
                .collect(),
            Err(e) => {
                (self.report)(e.to_string());
                Vec::new()
            }
        };

        let max = Grid::MAX.cells();

        if displays.len() > max {
            (self.report)(format!("showing {max} of {} monitors", displays.len()));
            displays.truncate(max);
        }

        let buses: Vec<BusId> = displays.iter().map(|d| bus_of(d)).collect();
        let values = self.read_all(&buses);

        {
            let mut st = self.lock();

            if !same_topology(&displays, &st.displays) {
                st.layout += 1;
                st.link = if st.link.is_wanted() {
                    LinkState::Pending
                } else {
                    LinkState::Unlinked
                };
            }

            st.displays = displays;
            st.detected = true;

            if st.selected >= st.displays.len() {
                st.selected = 0;
            }

            st.apply_reads(values);
        }

        (self.notify)();
    }

    /// Wait up to `REFRESH`; false once shut down.
    fn wait_poll(&self) -> bool {
        let st = self.lock();
        let (st, _) = self
            .poll_wake
            .wait_timeout_while(st, REFRESH, |s| !s.stopped)
            .unwrap_or_else(PoisonError::into_inner);
        !st.stopped
    }

    fn poll_loop(&self) {
        while self.wait_poll() {
            let gens: HashMap<BusId, u64> = {
                let st = self.lock();
                st.buses()
                    .into_iter()
                    .filter(|&b| !st.busy(b))
                    .map(|b| (b, st.write_gen(b)))
                    .collect()
            };

            if gens.is_empty() {
                continue;
            }

            let buses: Vec<BusId> = gens.keys().copied().collect();
            let values = self.read_all(&buses);

            {
                let mut st = self.lock();
                if st.stopped {
                    return;
                }
                // A write that finished while reading makes that reading stale.
                let fresh = values
                    .into_iter()
                    .filter(|(b, _)| st.write_gen(*b) == gens[b])
                    .collect();
                st.apply_reads(fresh);
            }

            (self.notify)();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::Fake;
    use crate::error::DdcError;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn b(v: i32) -> Brightness {
        Brightness::clamped(v)
    }

    /// A controller over two fake monitors (buses 100, 101 at 20% and 35%)
    /// with the given call delay, loaded and ready.
    fn loaded(delay: Duration) -> (Controller, Arc<Fake>) {
        let fake = Arc::new(Fake::new(2, delay));
        let c = Controller::new(fake.clone(), || {}, |_| {});
        c.inner.load();
        (c, fake)
    }

    fn wait_until(what: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(5);

        while !what() {
            assert!(Instant::now() < deadline, "timed out");
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn idle(c: &Controller) -> bool {
        c.view().monitors.iter().all(|m| !m.busy)
    }

    fn values(c: &Controller) -> Vec<Option<Brightness>> {
        c.view().monitors.iter().map(|m| m.value).collect()
    }

    #[test]
    fn burst_of_input_and_slider_drag_become_one_write() {
        struct Counting(Arc<Fake>, Arc<AtomicUsize>);

        impl Backend for Counting {
            fn detect(&self) -> Result<Vec<Display>, DdcError> {
                self.0.detect()
            }

            fn get(&self, bus: BusId) -> Result<Brightness, DdcError> {
                self.0.get(bus)
            }

            fn set(&self, bus: BusId, value: Brightness) -> Result<Brightness, DdcError> {
                self.1.fetch_add(1, Ordering::SeqCst);
                self.0.set(bus, value)
            }
        }

        let writes = Arc::new(AtomicUsize::new(0));

        let fake = Arc::new(Fake::new(2, Duration::ZERO));
        let c = Controller::new(
            Arc::new(Counting(fake.clone(), writes.clone())),
            || {},
            |_| {},
        );
        c.inner.load();

        // Simulate rapid 1% slider drag from 21% -> 75% (55 events).
        for level in 21..=75 {
            c.set_level(b(level), None);
        }

        assert_eq!(c.view().monitors[0].value, Some(b(75)));
        wait_until(|| idle(&c));
        assert_eq!(writes.load(Ordering::SeqCst), 1);
        assert_eq!(fake.value(BusId::new(100)), Some(b(75)));

        // Input that nets to zero writes nothing.
        c.step(1, None);
        c.step(-1, None);
        wait_until(|| idle(&c));
        assert_eq!(writes.load(Ordering::SeqCst), 1);
        c.shutdown();
    }

    #[test]
    fn lock_keeps_differences() {
        let (c, fake) = loaded(Duration::ZERO);
        c.select_bus(BusId::new(101)); // 20% and 35%
        c.toggle_lock();
        assert!(c.view().locked);
        c.step(1, None);
        assert_eq!(values(&c), [Some(b(25)), Some(b(40))]);

        c.set_level(b(100), None);
        c.step(3, None);
        assert_eq!(values(&c), [Some(b(100)), Some(b(100))]);
        c.step(1, None);
        assert_eq!(values(&c), [Some(b(100)), Some(b(100))]);
        c.step(-1, None);
        assert_eq!(values(&c), [Some(b(95)), Some(b(100))]);
        wait_until(|| idle(&c));
        assert_eq!(
            (fake.value(BusId::new(100)), fake.value(BusId::new(101))),
            (Some(b(95)), Some(b(100)))
        );

        c.set_all(b(50));
        c.step(1, None);
        assert_eq!(values(&c), [Some(b(55)), Some(b(55))]);
        c.shutdown();
    }

    #[test]
    fn toggle_dark_drops_to_zero_and_restores() {
        let (c, _) = loaded(Duration::ZERO);
        let bus = BusId::new(100);
        assert_eq!(c.view().monitors[0].value, Some(b(20)));

        c.toggle_dark(bus);
        assert_eq!(c.view().monitors[0].value, Some(b(0)));
        assert!(c.view().monitors[0].is_dark());

        c.toggle_dark(bus);
        assert_eq!(c.view().monitors[0].value, Some(b(20)));
        c.shutdown();
    }

    #[test]
    fn sync_evens_out_linked_monitors() {
        let (c, _) = loaded(Duration::ZERO);
        c.sync();
        assert_eq!(values(&c), [Some(b(20)), Some(b(35))]);

        c.toggle_lock();
        assert!(c.view().can_sync());
        c.sync(); // 27.5 -> 30
        assert_eq!(values(&c), [Some(b(30)), Some(b(30))]);
        assert!(!c.view().can_sync());
        c.step(1, None);
        assert_eq!(values(&c), [Some(b(35)), Some(b(35))]);
        c.shutdown();
    }

    #[test]
    fn stepping_past_the_limits_does_nothing() {
        let (c, _) = loaded(Duration::ZERO);
        c.set_level(b(100), Some(BusId::new(100)));
        c.set_level(b(0), Some(BusId::new(101)));
        wait_until(|| idle(&c));
        c.step(1, Some(BusId::new(100)));
        c.step(-1, Some(BusId::new(101)));
        assert!(idle(&c));
        c.shutdown();
    }

    #[test]
    fn shutdown_flushes_pending_targets_in_parallel() {
        let (c, fake) = loaded(Duration::from_millis(80));
        c.set_level(b(70), Some(BusId::new(100)));
        c.set_level(b(45), Some(BusId::new(101)));
        let start = Instant::now();
        c.shutdown();
        let elapsed = start.elapsed();
        assert_eq!(fake.value(BusId::new(100)), Some(b(70)));
        assert_eq!(fake.value(BusId::new(101)), Some(b(45)));
        // Parallel flush of 2x 80ms writes should complete well under 150ms.
        assert!(elapsed < Duration::from_millis(150), "elapsed: {elapsed:?}");
    }

    #[test]
    fn linked_preference_auto_links_on_load_and_reload() {
        let fake = Arc::new(Fake::new(2, Duration::ZERO));
        let c = Controller::new(fake, || {}, |_| {});
        c.set_linked_preference(true);
        // Shows linked before detection completes so UI doesn't flicker.
        assert!(c.view().locked);

        c.inner.load();
        assert!(c.view().locked);
        assert!(c.view().can_sync());

        // Stepping one monitor moves both while keeping their 20%/35% offset.
        c.step(1, Some(BusId::new(100)));
        assert_eq!(values(&c), [Some(b(25)), Some(b(40))]);

        // Unlinking clears both link and preference.
        assert_eq!(c.toggle_lock(), Some(false));
        assert!(!c.view().locked);
        c.inner.load();
        assert!(!c.view().locked);
        c.shutdown();
    }

    #[test]
    fn selection_wraps() {
        let (c, _) = loaded(Duration::ZERO);
        c.select(-1);
        assert!(c.view().monitors[1].selected);
        c.select(1);
        assert!(c.view().monitors[0].selected);
        c.shutdown();
    }
}
