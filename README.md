# lights

A brightness controller for monitors, driven over `ddcutil` (VCP code
`0x10`, 0–100 scale). One Rust binary provides a small CLI, an interactive
terminal UI (ratatui) and a fullscreen transparent Iced desktop overlay
(`tiny-skia`), both fully keyboard-driven with vim-style keys.

## Installation

On Debian, Ubuntu, Linux Mint and other distributions based on Ubuntu 24.04
or newer, download the `.deb` from the
[latest release](https://github.com/ArmandBurger/lights/releases/latest)
and install it:

```bash
sudo apt install ./lights_*_amd64.deb
```

apt pulls in `ddcutil`. The desktop overlay is self-contained (Iced with
`tiny-skia` software rendering, no GTK runtime required). The package puts
`lights` and `lights-gui` in `/usr/bin`, which is already on your `PATH`, so
`lights` works from any terminal (`lights up`, `lights preset night`, …). It
also adds *lights* to the app menu and installs the Cinnamon panel applet.
ddcutil gives the logged-in user access to the monitors, so nothing else
needs setting up. `sudo apt remove lights` uninstalls it; your presets in
`~/.config/lights/config.toml` are kept.

### From source

Runtime requirements: `ddcutil` (≥ 1.4.1) with your monitors reachable on
their I2C/EDID DDC bus (e.g. `/dev/i2c-8`, `/dev/i2c-10`).

Building needs Rust (≥ 1.92, e.g. via [rustup](https://rustup.rs)):

```bash
sudo apt install ddcutil build-essential   # Debian / Ubuntu / Mint
cargo install --locked --path crates/lights
```

This installs `lights` and `lights-gui` into `~/.cargo/bin` (on your `PATH`
once rustup is set up), without the app menu entry or the applet. `--locked`
builds exactly the dependency versions recorded in `Cargo.lock` (direct
dependencies are also pinned to exact versions in `Cargo.toml`); without it,
`cargo install` would resolve newer ones. The SVG icons and licence texts are
compiled directly into the binary, so it can be copied anywhere.
For a terminal-only build without the Iced desktop UI:

```bash
cargo install --locked --path crates/lights --no-default-features --features tui
```

## CLI

```bash
lights --help
```

| Command | Description |
|---------|-------------|
| `lights detect` | Raw `ddcutil detect` output (for debugging). |
| `lights info`   | Parsed list of detected displays (index, model, i2c bus, status). |
| `lights get [target] [--json]` | Show current brightness of one or all displays. |
| `lights set <target> <percent>` | Set brightness (0–100) on a display. |
| `lights up <target> [step]`    | Raise brightness by `step` (default 10). |
| `lights down <target> [step]`  | Lower brightness by `step` (default 10). |
| `lights preset [name] [--json]` | List the presets, or set every display to one. |
| `lights` or `lights tui` | Launch the interactive TUI. |
| `lights gui`     | Launch the desktop UI (also `lights-gui`). |

### Targeting displays

`target` can be:

- **numeric index** — `1`, `2` — the `Display N` number from `detect`
  (re-detected on every command; numbering can shift if a link drops).
- **keyword** — any substring of a display's *model* or *manufacturer*,
  case-insensitive. For the current setup: `dell` (→ DELL SE2219H),
  `msi` / `mag` (→ MAG 276CXF).
- **`all`** (default) or `*` — every addressable display.

Examples:

```bash
lights get                     # both
lights get --json              # machine-readable
lights get dell
lights get 2
lights set dell 70
lights up mag 15
lights down 1 5
```

An unknown target prints a clean `error: unknown target '...'` (exit 1).

## Desktop Overlay (`lights gui`) and TUI (`lights tui`)

`lights gui` opens a borderless, transparent, always-on-top fullscreen overlay
with a compact dark floating HUD centered over a dimmed scrim. Clicking outside
the card, pressing `Esc` / `q`, or launching `lights-gui` a second time (for
example via a global shortcut) toggles the overlay closed and flushes any
pending brightness writes in parallel.

**Layout:** monitors are arranged in the most square grid that fits them,
up to 4×4 — 1 → 1×1, 2 → 2×1, 3–4 → 2×2, 5–6 → 3×2, 7–9 → 3×3,
10–12 → 4×3, 13–16 → 4×4. Beyond 16, the first 16 are shown.

**Mouse:** in the desktop overlay, drag a monitor's slider for smooth 1%
control, click **−** / **+** or scroll over a tile to step by **5%** (snapping
to multiples of 5), or click the brightness icon on the left of a monitor tile
to toggle that display dark (**0%**) and restore its previous level. In the
TUI, click the left (**−**) or right (**+**) half of a screen to step by **5**.

**Link:** the link icon button (or `s`) links the monitors: every change, by
mouse or keyboard, moves all of them together while preserving their relative
differences. While linked and uneven, *Sync* (or `=`) sets them all to their
average on the 5% grid with halves rounding up.

**Presets:** named levels such as *day* or *night* that set every monitor
at once, stored in `~/.config/lights/config.toml` (`$XDG_CONFIG_HOME` is
honoured):

```toml
[presets]
day = 80
evening = 50
night = 30
dark = 10
```

Until the file exists, these defaults are used. The desktop overlay shows
compact one-click percentage buttons along the bottom of the card (`+` toggles
inline add/delete, preserving comments and layout in `config.toml`), and `p`
enables `1`–`9` keyboard quick-pick in both UIs.

Values refresh automatically every 1.5 s in the background. Input updates the
screen immediately; a single deadline-driven debounce scheduler writes once
input has been quiet for 300 ms, so even a rapid 1% slider drag costs a single
`ddcutil` call. Pending changes are flushed in parallel on quit.

To try either UI without touching real monitors, set
`LIGHTS_FAKE_MONITORS=N` to show N simulated monitors.

**Keys** (vim-style; a count repeats a motion, as in vim):

| Key | Action |
|-----|--------|
| `←` / `→` (`h` / `l`) | Select the previous / next monitor (wraps). |
| `↑` / `↓` (`k` / `j`, `K` / `J`) | Brighter / dimmer by **5** (snaps to multiples of 5). |
| `3` then `↑` | A number first repeats the step: 3 × 5 = 15% brighter. |
| `70` then `%` | Set brightness to 70%. |
| `gg` / `G` | Full brightness / off (100% / 0%; `40gg` also sets 40%). |
| `s` | Link or separate the monitors. |
| `=` | While linked, sync the monitors at their average. |
| `p` | Pick a preset (`1`–`9` or `j` / `k` and Enter in the TUI). |
| `r` | Look for monitors again and refresh now. |
| `?` | Show the keys. |
| `q` | Quit. |
| `Esc` | Cancel a number you started typing. |

Both UIs show a pending count at the bottom right (like vim's showcmd).
The desktop UI's About dialog (ⓘ) shows the copyright, licence and
third-party notices. In the TUI, click the copyright line for the same, or
press `w` / `c` / `n` for the warranty, licence and third-party notices.

```bash
lights gui   # desktop UI (or lights-gui)
lights       # TUI, from a real terminal (or lights tui)
```

## Panel applet (Cinnamon)

`applet/lights@armandburger/` is a Cinnamon panel applet. Its menu has a
slider per monitor, the presets and *Open lights*. Scrolling on its icon
steps every monitor by 5%. It runs the `lights` command (from `PATH`, else
`~/.cargo/bin`), one call at a time. The `.deb` installs it: right-click
the panel, choose *Applets* and add *lights*. From a source checkout, link
it into place first:

```bash
ln -s "$PWD/applet/lights@armandburger" ~/.local/share/cinnamon/applets/
```

## Releasing

Bump `version` in `Cargo.toml`, commit, then tag and push:

```bash
git tag v0.2.0 && git push origin v0.2.0
```

The release workflow checks the tag matches the version, runs the tests,
builds the `.deb` with [cargo-deb](https://github.com/kornelski/cargo-deb)
on Ubuntu 24.04 and attaches it to a GitHub release. To build one locally:

```bash
cargo install --locked cargo-deb
cargo deb -p lights --locked     # target/debian/lights_<version>-1_amd64.deb
```

## Notes

- Brightness uses the standard **VCP code `0x10`** ("Brightness", 0–100).
  Some panels also expose a manufacturer-specific code (e.g. `0xE2`); this
  project deliberately sticks to the standard code for portability.
- `ddcutil` is flaky under load: reads of `getvcp 0x10` are retried (3×, 0.25 s)
  to handle transient "Maximum retries exceeded" responses, and failed
  writes are retried (2×, 0.25 s) since monitors occasionally drop one.
- Display **indexing is recomputed on every CLI command** (via `ddcutil detect`)
  so a monitor that reconnects is always addressable by its current number.
  The TUI and desktop UI detect once at startup and again on `r`.
- After detection, monitors are addressed by I2C bus (`ddcutil --bus N`)
  rather than `--display N`, which would make ddcutil re-probe every bus on
  each call (~0.75 s vs ~0.35 s per call). Commands on several displays run
  in parallel. Calls on the same bus are serialised, since overlapping
  calls make the monitor drop commands.

## File layout

A Cargo workspace:

```
lights/
├── Cargo.toml               # workspace
└── crates/
    ├── lights-core/         # shared library
    │   └── src/
    │       ├── ddcutil.rs     # runs ddcutil, one call per bus at a time
    │       ├── brightness.rs  # get/set via ddcutil (VCP 0x10), retries, step maths
    │       ├── monitors.rs    # `ddcutil detect` parser
    │       ├── backend/       # ddcutil or fake monitors
    │       ├── config.rs      # ~/.config/lights/config.toml (presets)
    │       ├── controller/    # shared state: debounce, link, polling, writers
    │       ├── grid.rs        # how monitors are arranged on screen
    │       ├── keys.rs        # vim-style key handling shared by both UIs
    │       └── legal.rs       # copyright, licence and notice texts
    ├── lights-tui/          # ratatui + crossterm terminal UI
    ├── lights-gui/          # Iced (tiny-skia) fullscreen transparent overlay UI
    │   └── assets/          # Fluent UI System Icons (MIT), embedded via include_bytes!
    └── lights/              # the `lights` and `lights-gui` binaries (clap CLI),
                             # .deb packaging and the desktop entry
applet/
└── lights@armandburger/     # Cinnamon panel applet (runs the `lights` command)
```

Run the tests with `cargo test --locked --workspace`.

## Roadmap

Done: brightness CLI, interactive TUI and Iced fullscreen overlay desktop UI,
in Rust; relative linking, presets, per-display dark toggle, single-instance
hotkey toggling, a Cinnamon panel applet and a `.deb` package.

## License

Copyright (C) 2026 Armand Burger

This program is free software: you can redistribute it and/or modify it
under the terms of the GNU General Public License as published by the Free
Software Foundation, either version 3 of the License, or (at your option)
any later version. See [LICENSE](LICENSE) for the full text.

This program is distributed in the hope that it will be useful, but
WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY
or FITNESS FOR A PARTICULAR PURPOSE.

`lights show w` prints the warranty disclaimer, `lights show c` the license
conditions and `lights show n` the third-party notices; in the TUI, press
`w` / `c` / `n`. `lights --version` shows the copyright notice.

### Third-party material

The icons in `crates/lights-gui/assets/icons/` are from
[Fluent UI System Icons](https://github.com/microsoft/fluentui-system-icons),
Copyright (c) 2020 Microsoft Corporation, used under the MIT License
(recoloured). See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and
[crates/lights-gui/assets/icons/LICENSE-fluentui-system-icons](crates/lights-gui/assets/icons/LICENSE-fluentui-system-icons).
`lights` is not affiliated with or endorsed by Microsoft.

Contact: [@ArmandBurger](https://github.com/ArmandBurger) on GitHub, [@ghastly_dev](https://x.com/ghastly_dev) on Twitter/X.

`lights` runs [ddcutil](https://www.ddcutil.com/) (GPL-2.0-or-later) as a
separate program; it is not bundled.
