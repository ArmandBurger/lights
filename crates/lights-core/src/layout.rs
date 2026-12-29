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

//! Physical monitor geometry detection and spatial ordering.
//!
//! Queries the active display layout (`xrandr --props` on X11/XWayland, or
//! `wlr-randr` on wlroots Wayland compositors), matches each `ddcutil` display
//! by raw EDID (via `/sys/class/drm/<connector>/edid`) with normalized
//! connector-name and model fallbacks, and orders displays top-to-bottom by
//! physical row and left-to-right within each row.
//!
//! This ensures:
//! - Left/right monitors appear on the left/right in the UI.
//! - 2×2, 3×3, and 4×4 physical grids match their corners in `Grid::fit`.
//! - Monitors in a single horizontal line wrap cleanly in reading order
//!   (`1, 2` / `3, 4`).
//! - Unmatched or headless environments fall back gracefully to `ddcutil` order.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::monitors::Display;

/// Physical monitor rectangle in desktop coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    const fn top(self) -> i64 {
        self.y as i64
    }

    const fn bottom(self) -> i64 {
        self.y as i64 + self.height as i64
    }

    /// Double the vertical center (avoids fractional rounding).
    const fn center_y2(self) -> i64 {
        self.top() + self.bottom()
    }

    /// Double the horizontal center (avoids fractional rounding).
    const fn center_x2(self) -> i64 {
        (self.x as i64) * 2 + self.width as i64
    }
}

/// An active output reported by the display server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputLayout {
    pub name: String,
    pub description: String,
    pub rect: Rect,
    /// Raw EDID bytes if provided by the display server (e.g. `xrandr --props`).
    pub edid: Vec<u8>,
}

/// Query active display geometries from the running display server.
///
/// Returns an empty list if no supported display server is reachable (e.g. TTY
/// or headless sessions), allowing callers to keep `ddcutil`'s default order.
pub fn detect_outputs() -> Vec<OutputLayout> {
    if let Some(stdout) = run_capture("xrandr", &["--props"]) {
        let parsed = parse_xrandr_props(&stdout);
        if !parsed.is_empty() {
            return parsed;
        }
    }

    if let Some(stdout) = run_capture("wlr-randr", &[]) {
        let parsed = parse_wlr_randr(&stdout);
        if !parsed.is_empty() {
            return parsed;
        }
    }

    Vec::new()
}

fn run_capture(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

/// Sort `displays` in place to match the physical monitor layout.
///
/// Reads sysfs EDID files (`/sys/class/drm/<connector>/edid`) to match outputs
/// accurately even when driver output names differ from DRM connector names.
pub fn sort_displays(displays: &mut Vec<Display>, outputs: &[OutputLayout]) {
    if displays.len() <= 1 || outputs.is_empty() {
        return;
    }

    let edids: Vec<Option<Vec<u8>>> = displays
        .iter()
        .map(|d| read_sysfs_edid(&d.connector))
        .collect();

    sort_displays_with_edids(displays, outputs, &edids);
}

/// Deterministic spatial sort using pre-supplied display EDIDs (used by tests
/// and `sort_displays`).
pub fn sort_displays_with_edids(
    displays: &mut Vec<Display>,
    outputs: &[OutputLayout],
    display_edids: &[Option<Vec<u8>>],
) {
    if displays.len() <= 1 || outputs.is_empty() {
        return;
    }

    let matched = match_displays_to_outputs(displays, outputs, display_edids);
    if matched.iter().all(Option::is_none) {
        return;
    }

    let mut positioned: Vec<(usize, Rect)> = Vec::with_capacity(displays.len());
    let mut unmatched: Vec<usize> = Vec::new();

    for (idx, rect) in matched.into_iter().enumerate() {
        match rect {
            Some(r) => positioned.push((idx, r)),
            None => unmatched.push(idx),
        }
    }

    let mut ordered_indices = order_by_spatial_rows(&positioned);
    ordered_indices.extend(unmatched);

    let mut slots: Vec<Option<Display>> = displays.drain(..).map(Some).collect();
    for idx in ordered_indices {
        if let Some(d) = slots[idx].take() {
            displays.push(d);
        }
    }
}

/// Match each display to at most one active output using a 3-tier cascade:
/// 1. Raw EDID bytes (disambiguating identical EDIDs by connector name).
/// 2. Exact / normalized connector name (`card1-HDMI-A-2` <-> `HDMI-2`).
/// 3. Unique model substring match against output description.
fn match_displays_to_outputs(
    displays: &[Display],
    outputs: &[OutputLayout],
    display_edids: &[Option<Vec<u8>>],
) -> Vec<Option<Rect>> {
    let mut result = vec![None; displays.len()];
    let mut claimed = vec![false; outputs.len()];

    // Pass 1: exact EDID match (preferring matching connector name if duplicate EDIDs exist).
    for (di, display) in displays.iter().enumerate() {
        let Some(edid) = display_edids.get(di).and_then(Option::as_deref) else {
            continue;
        };
        if edid.len() < 128 {
            continue;
        }

        let best = outputs
            .iter()
            .enumerate()
            .filter(|&(oi, out)| !claimed[oi] && edid_matches(edid, &out.edid))
            .max_by_key(|&(_, out)| {
                let exact_edid = u8::from(edid == out.edid.as_slice());
                let conn_score = connector_match_score(&display.connector, &out.name);
                (exact_edid, conn_score)
            })
            .map(|(oi, _)| oi);

        if let Some(oi) = best {
            claimed[oi] = true;
            result[di] = Some(outputs[oi].rect);
        }
    }

    // Pass 2: connector name match (exact stripped name > normalized kind+number).
    for (di, display) in displays.iter().enumerate() {
        if result[di].is_some() || display.connector.is_empty() {
            continue;
        }

        let best = outputs
            .iter()
            .enumerate()
            .filter_map(|(oi, out)| {
                if claimed[oi] {
                    return None;
                }
                let score = connector_match_score(&display.connector, &out.name);
                (score > 0).then_some((oi, score))
            })
            .max_by_key(|&(_, score)| score)
            .map(|(oi, _)| oi);

        if let Some(oi) = best {
            claimed[oi] = true;
            result[di] = Some(outputs[oi].rect);
        }
    }

    // Pass 3: unique model substring match against output description (e.g. wlr-randr).
    for (di, display) in displays.iter().enumerate() {
        if result[di].is_some() || display.model.is_empty() {
            continue;
        }
        let needle = display.model.to_ascii_lowercase();
        let mut candidates = outputs.iter().enumerate().filter(|&(oi, out)| {
            !claimed[oi] && out.description.to_ascii_lowercase().contains(&needle)
        });
        if let Some((oi, _)) = candidates.next()
            && candidates.next().is_none()
        {
            claimed[oi] = true;
            result[di] = Some(outputs[oi].rect);
        }
    }

    result
}

/// Cluster positioned monitors into horizontal physical rows (monitors whose
/// vertical spans overlap by >= 35% of the shorter height), sort rows
/// top-to-bottom, and sort monitors within each row left-to-right.
fn order_by_spatial_rows(positioned: &[(usize, Rect)]) -> Vec<usize> {
    struct Row {
        /// Anchor vertical span of the first (topmost) monitor in this row so
        /// a tall portrait monitor cannot transitively merge two stacked rows.
        anchor_top: i64,
        anchor_bottom: i64,
        items: Vec<(usize, Rect)>,
    }

    let mut sorted: Vec<(usize, Rect)> = positioned.to_vec();
    sorted.sort_by_key(|&(idx, r)| (r.center_y2(), r.center_x2(), idx));

    let mut rows: Vec<Row> = Vec::with_capacity(4);

    for (idx, rect) in sorted {
        let top = rect.top();
        let bottom = rect.bottom();
        let height = (bottom - top).max(1);

        let best_row = rows
            .iter()
            .enumerate()
            .filter_map(|(ri, row)| {
                let overlap = row.anchor_bottom.min(bottom) - row.anchor_top.max(top);
                if overlap <= 0 {
                    return None;
                }
                let min_h = (row.anchor_bottom - row.anchor_top).max(1).min(height);
                // Overlap >= 35% of the shorter monitor height => same physical row.
                (overlap * 100 >= min_h * 35).then_some((ri, overlap))
            })
            .max_by_key(|&(_, overlap)| overlap)
            .map(|(ri, _)| ri);

        if let Some(ri) = best_row {
            rows[ri].items.push((idx, rect));
        } else {
            rows.push(Row {
                anchor_top: top,
                anchor_bottom: bottom,
                items: vec![(idx, rect)],
            });
        }
    }

    rows.sort_by_key(|row| {
        let sum: i64 = row.items.iter().map(|(_, r)| r.center_y2()).sum();
        let count = i64::try_from(row.items.len()).unwrap_or(1).max(1);
        (sum / count, row.anchor_top)
    });

    let mut out = Vec::with_capacity(positioned.len());
    for mut row in rows {
        row.items.sort_by_key(|&(idx, r)| (r.center_x2(), r.x, idx));
        out.extend(row.items.into_iter().map(|(idx, _)| idx));
    }
    out
}

fn edid_matches(a: &[u8], b: &[u8]) -> bool {
    if a.len() < 128 || b.len() < 128 {
        return false;
    }
    a == b || a[..128] == b[..128]
}

fn read_sysfs_edid(connector: &str) -> Option<Vec<u8>> {
    if connector.is_empty() || connector.contains('/') || connector.contains("..") {
        return None;
    }
    let path = Path::new("/sys/class/drm").join(connector).join("edid");
    let bytes = fs::read(path).ok()?;
    (bytes.len() >= 128).then_some(bytes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConnectorKind {
    Hdmi,
    Dp,
    Edp,
    Dvi,
    Vga,
    Lvds,
}

/// Strip leading `cardN-` prefix from DRM connector names (e.g. `card1-DP-2` -> `DP-2`).
fn strip_card_prefix(name: &str) -> &str {
    if let Some(rest) = name.strip_prefix("card") {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0
            && let Some(after) = rest[digits..].strip_prefix('-')
        {
            return after;
        }
    }
    name
}

fn canonical_connector(raw: &str) -> Option<(ConnectorKind, u32)> {
    let s = strip_card_prefix(raw);
    let digit_start = s.rfind(|c: char| !c.is_ascii_digit()).map_or(0, |i| i + 1);
    let num: u32 = s.get(digit_start..)?.parse().ok()?;
    let prefix = s[..digit_start].trim_end_matches('-');

    let kind = if prefix.eq_ignore_ascii_case("eDP") {
        ConnectorKind::Edp
    } else if prefix.eq_ignore_ascii_case("DP") || prefix.eq_ignore_ascii_case("DisplayPort") {
        ConnectorKind::Dp
    } else if prefix.eq_ignore_ascii_case("HDMI")
        || prefix.eq_ignore_ascii_case("HDMI-A")
        || prefix.eq_ignore_ascii_case("HDMI-B")
    {
        ConnectorKind::Hdmi
    } else if prefix.eq_ignore_ascii_case("DVI")
        || prefix.eq_ignore_ascii_case("DVI-D")
        || prefix.eq_ignore_ascii_case("DVI-I")
        || prefix.eq_ignore_ascii_case("DVI-A")
    {
        ConnectorKind::Dvi
    } else if prefix.eq_ignore_ascii_case("VGA") {
        ConnectorKind::Vga
    } else if prefix.eq_ignore_ascii_case("LVDS") {
        ConnectorKind::Lvds
    } else {
        return None;
    };

    Some((kind, num))
}

fn connector_match_score(drm_connector: &str, output_name: &str) -> u8 {
    let stripped = strip_card_prefix(drm_connector);
    if stripped.eq_ignore_ascii_case(output_name) {
        return 3;
    }
    if let (Some(a), Some(b)) = (
        canonical_connector(drm_connector),
        canonical_connector(output_name),
    ) && a == b
    {
        return 2;
    }
    0
}

/// Parse `WxH+X+Y` (supporting negative offsets like `1920x1080-1920+0`).
fn parse_xrandr_geometry(token: &str) -> Option<Rect> {
    let (w_str, rest) = token.split_once('x')?;
    let width: u32 = w_str.parse().ok()?;
    let x_sign_pos = rest.find(['+', '-'])?;
    let height: u32 = rest[..x_sign_pos].parse().ok()?;
    let coords = &rest[x_sign_pos..];

    let y_sign_rel = coords[1..].find(['+', '-'])?;
    let y_sign_pos = y_sign_rel + 1;

    let x: i32 = coords[..y_sign_pos].parse().ok()?;
    let y: i32 = coords[y_sign_pos..].parse().ok()?;

    (width > 0 && height > 0).then_some(Rect {
        x,
        y,
        width,
        height,
    })
}

/// Parse `xrandr --props` output into active outputs with geometry and EDID bytes.
pub fn parse_xrandr_props(text: &str) -> Vec<OutputLayout> {
    let mut outputs = Vec::with_capacity(4);
    let mut active = false;
    let mut edid_indent: Option<usize> = None;

    for line in text.lines() {
        let indent = line.bytes().take_while(u8::is_ascii_whitespace).count();
        let trimmed = line[indent..].trim_end();

        if indent == 0 {
            edid_indent = None;
            active = false;

            let mut tokens = trimmed.split_whitespace();
            let Some(name) = tokens.next() else {
                continue;
            };
            if tokens.next() != Some("connected") {
                continue;
            }
            if let Some(rect) = tokens.find_map(parse_xrandr_geometry) {
                outputs.push(OutputLayout {
                    name: name.to_owned(),
                    description: String::new(),
                    rect,
                    edid: Vec::new(),
                });
                active = true;
            }
            continue;
        }

        if !active {
            continue;
        }

        if let Some(header_indent) = edid_indent {
            if indent > header_indent
                && !trimmed.is_empty()
                && trimmed.len().is_multiple_of(2)
                && trimmed.bytes().all(|b| b.is_ascii_hexdigit())
            {
                if let Some(current) = outputs.last_mut() {
                    append_hex_bytes(trimmed, &mut current.edid);
                }
                continue;
            }
            edid_indent = None;
        }

        if trimmed == "EDID:" {
            edid_indent = Some(indent);
        }
    }

    outputs
}

fn append_hex_bytes(hex: &str, out: &mut Vec<u8>) {
    let (pairs, _) = hex.as_bytes().as_chunks::<2>();
    out.reserve(pairs.len());
    for &[hi, lo] in pairs {
        if let (Some(h), Some(l)) = (hex_nibble(hi), hex_nibble(lo)) {
            out.push((h << 4) | l);
        }
    }
}

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Parse `wlr-randr` output for wlroots-based Wayland compositors.
pub fn parse_wlr_randr(text: &str) -> Vec<OutputLayout> {
    struct Pending {
        name: String,
        description: String,
        enabled: bool,
        pos: Option<(i32, i32)>,
        size: Option<(u32, u32)>,
        rotated: bool,
    }

    fn finish(p: Pending, out: &mut Vec<OutputLayout>) {
        if p.enabled
            && let (Some((x, y)), Some((w, h))) = (p.pos, p.size)
            && w > 0
            && h > 0
        {
            let (width, height) = if p.rotated { (h, w) } else { (w, h) };
            out.push(OutputLayout {
                name: p.name,
                description: p.description,
                rect: Rect {
                    x,
                    y,
                    width,
                    height,
                },
                edid: Vec::new(),
            });
        }
    }

    let mut outputs = Vec::with_capacity(4);
    let mut current: Option<Pending> = None;

    for line in text.lines() {
        let indent = line.bytes().take_while(u8::is_ascii_whitespace).count();
        let trimmed = line[indent..].trim_end();

        if indent == 0 {
            if let Some(prev) = current.take() {
                finish(prev, &mut outputs);
            }
            if trimmed.is_empty() {
                continue;
            }
            let (name, rest) = trimmed
                .split_once(char::is_whitespace)
                .unwrap_or((trimmed, ""));
            let description = rest.trim().trim_matches('"').to_owned();
            current = Some(Pending {
                name: name.to_owned(),
                description,
                enabled: true,
                pos: None,
                size: None,
                rotated: false,
            });
            continue;
        }

        let Some(p) = current.as_mut() else {
            continue;
        };

        if let Some(val) = trimmed.strip_prefix("Enabled:") {
            p.enabled = val.trim().eq_ignore_ascii_case("yes");
        } else if let Some(val) = trimmed.strip_prefix("Position:") {
            if let Some((xs, ys)) = val.trim().split_once(',')
                && let (Ok(x), Ok(y)) = (xs.trim().parse(), ys.trim().parse())
            {
                p.pos = Some((x, y));
            }
        } else if let Some(val) = trimmed.strip_prefix("Transform:") {
            let t = val.trim();
            p.rotated = t.contains("90") || t.contains("270");
        } else if trimmed.contains("current)")
            && let Some(dim) = trimmed.split_whitespace().next()
            && let Some((ws, hs)) = dim.split_once('x')
            && let (Ok(w), Ok(h)) = (ws.parse(), hs.parse())
        {
            p.size = Some((w, h));
        }
    }

    if let Some(prev) = current {
        finish(prev, &mut outputs);
    }

    outputs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disp(index: u32, bus: u32, connector: &str, model: &str) -> Display {
        Display {
            index: Some(index),
            i2c_bus: format!("/dev/i2c-{bus}"),
            connector: connector.to_owned(),
            model: model.to_owned(),
            ..Display::default()
        }
    }

    fn fake_edid(tag: u8) -> Vec<u8> {
        let mut bytes = vec![0u8; 128];
        bytes[1] = 0xff;
        bytes[12] = tag;
        bytes
    }

    fn output(name: &str, x: i32, y: i32, width: u32, height: u32, edid: Vec<u8>) -> OutputLayout {
        OutputLayout {
            name: name.to_owned(),
            description: String::new(),
            rect: Rect {
                x,
                y,
                width,
                height,
            },
            edid,
        }
    }

    #[test]
    fn parses_xrandr_props_with_edid_and_negative_coords() {
        let edid_hex = "00ffffffffffff00".repeat(16);
        let sample = format!(
            "Screen 0: minimum 320 x 200, current 4480 x 1440, maximum 16384 x 16384\n\
             HDMI-2 connected 1920x1080-1920+180 (normal left) 476mm x 268mm\n\
             \tEDID:\n\
             \t\t{}\n\
             \t\t{}\n\
             \tnon-desktop: 0\n\
             DP-2 connected primary 2560x1440+0+0 (normal left) 597mm x 336mm\n\
             DP-3 connected (normal left)\n\
             DP-4 disconnected (normal left)\n",
            &edid_hex[..128],
            &edid_hex[128..]
        );

        let parsed = parse_xrandr_props(&sample);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].name, "HDMI-2");
        assert_eq!(
            parsed[0].rect,
            Rect {
                x: -1920,
                y: 180,
                width: 1920,
                height: 1080,
            }
        );
        assert_eq!(parsed[0].edid.len(), 128);
        assert_eq!(parsed[1].name, "DP-2");
        assert_eq!(
            parsed[1].rect,
            Rect {
                x: 0,
                y: 0,
                width: 2560,
                height: 1440,
            }
        );
    }

    #[test]
    fn parses_wlr_randr_output() {
        let sample = "\
DP-2 \"Microstep MAG 276CXF (DP-2)\"
  Enabled: yes
  Modes:
    2560x1440 px, 165.000000 Hz (preferred, current)
  Position: 1920,0
  Transform: normal
HDMI-A-1 \"Dell Inc. DELL SE2219H\"
  Enabled: yes
  Modes:
    1920x1080 px, 60.000000 Hz (current)
  Position: 0,180
  Transform: 90
DP-3 \"Disabled Monitor\"
  Enabled: no
  Position: 0,0
";
        let parsed = parse_wlr_randr(sample);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].name, "DP-2");
        assert_eq!(parsed[0].rect.width, 2560);
        assert_eq!(parsed[0].rect.x, 1920);
        assert_eq!(parsed[1].name, "HDMI-A-1");
        // 90-degree transform swaps width and height.
        assert_eq!(parsed[1].rect.width, 1080);
        assert_eq!(parsed[1].rect.height, 1920);
    }

    #[test]
    fn orders_left_and_right_even_with_mismatched_heights() {
        // ddcutil reports right monitor first, left monitor second;
        // left is 1080p vertically centered next to a 1440p right monitor.
        let mut displays = vec![
            disp(1, 10, "card1-DP-2", "Right 1440p"),
            disp(2, 8, "card1-HDMI-A-2", "Left 1080p"),
        ];
        let outputs = vec![
            output("HDMI-2", 0, 180, 1920, 1080, vec![]),
            output("DP-2", 1920, 0, 2560, 1440, vec![]),
        ];

        sort_displays_with_edids(&mut displays, &outputs, &[None, None]);
        let names: Vec<&str> = displays.iter().map(|d| d.model.as_str()).collect();
        assert_eq!(names, ["Left 1080p", "Right 1440p"]);
    }

    #[test]
    fn matches_2x2_and_4x4_corners_via_edid_despite_driver_name_mismatch() {
        // Driver calls outputs DP-0..DP-3 while DRM calls them card1-DP-1..card1-DP-4.
        let top_left = fake_edid(1);
        let top_right = fake_edid(2);
        let bottom_left = fake_edid(3);
        let bottom_right = fake_edid(4);

        let mut displays = vec![
            disp(1, 1, "card1-DP-1", "BR"),
            disp(2, 2, "card1-DP-2", "TL"),
            disp(3, 3, "card1-DP-3", "BL"),
            disp(4, 4, "card1-DP-4", "TR"),
        ];
        let outputs = vec![
            output("DP-0", 1920, 1080, 1920, 1080, bottom_right.clone()),
            output("DP-1", 0, 0, 1920, 1080, top_left.clone()),
            output("DP-2", 0, 1080, 1920, 1080, bottom_left.clone()),
            output("DP-3", 1920, 0, 1920, 1080, top_right.clone()),
        ];

        sort_displays_with_edids(
            &mut displays,
            &outputs,
            &[
                Some(bottom_right),
                Some(top_left),
                Some(bottom_left),
                Some(top_right),
            ],
        );
        let names: Vec<&str> = displays.iter().map(|d| d.model.as_str()).collect();
        assert_eq!(names, ["TL", "TR", "BL", "BR"]);
    }

    #[test]
    fn four_in_a_straight_line_orders_1_2_3_4_for_2x2_wrapping() {
        let mut displays = vec![
            disp(1, 1, "card1-DP-3", "M3"),
            disp(2, 2, "card1-DP-1", "M1"),
            disp(3, 3, "card1-DP-4", "M4"),
            disp(4, 4, "card1-DP-2", "M2"),
        ];
        let outputs = vec![
            output("DP-1", 0, 0, 1920, 1080, vec![]),
            output("DP-2", 1920, 0, 1920, 1080, vec![]),
            output("DP-3", 3840, 0, 1920, 1080, vec![]),
            output("DP-4", 5760, 0, 1920, 1080, vec![]),
        ];

        sort_displays_with_edids(&mut displays, &outputs, &[None, None, None, None]);
        let names: Vec<&str> = displays.iter().map(|d| d.model.as_str()).collect();
        // In Grid::fit(4) (2x2), this renders as:
        //   [ M1 ] [ M2 ]
        //   [ M3 ] [ M4 ]
        assert_eq!(names, ["M1", "M2", "M3", "M4"]);
    }

    #[test]
    fn matches_4x4_grid_corners_and_cells() {
        let mut displays = Vec::new();
        let mut outputs = Vec::new();
        // Insert in scrambled order so sort must recover every (row, col) cell.
        let mut idx = 1u32;
        for row in (0..4).rev() {
            for col in (0..4).rev() {
                let name = format!("DP-{idx}");
                let model = format!("R{row}C{col}");
                displays.push(disp(idx, idx, &format!("card1-{name}"), &model));
                outputs.push(output(&name, col * 1920, row * 1080, 1920, 1080, vec![]));
                idx += 1;
            }
        }

        let no_edids = vec![None; displays.len()];
        sort_displays_with_edids(&mut displays, &outputs, &no_edids);
        let models: Vec<&str> = displays.iter().map(|d| d.model.as_str()).collect();
        assert_eq!(
            models,
            [
                "R0C0", "R0C1", "R0C2", "R0C3", "R1C0", "R1C1", "R1C2", "R1C3", "R2C0", "R2C1",
                "R2C2", "R2C3", "R3C0", "R3C1", "R3C2", "R3C3",
            ]
        );
    }

    #[test]
    fn portrait_monitor_does_not_merge_two_stacked_landscape_rows() {
        let mut displays = vec![
            disp(1, 1, "card1-DP-3", "BottomRight"),
            disp(2, 2, "card1-DP-1", "LeftPortrait"),
            disp(3, 3, "card1-DP-2", "TopRight"),
        ];
        let outputs = vec![
            output("DP-1", 0, 0, 1080, 1920, vec![]),
            output("DP-2", 1080, 0, 1920, 1080, vec![]),
            output("DP-3", 1080, 1080, 1920, 1080, vec![]),
        ];

        sort_displays_with_edids(&mut displays, &outputs, &[None, None, None]);
        let names: Vec<&str> = displays.iter().map(|d| d.model.as_str()).collect();
        assert_eq!(names, ["LeftPortrait", "TopRight", "BottomRight"]);
    }

    #[test]
    fn appends_unmatched_displays_in_original_order() {
        let mut displays = vec![
            disp(1, 1, "card1-DP-9", "Unmatched"),
            disp(2, 2, "card1-DP-2", "Right"),
            disp(3, 3, "card1-DP-1", "Left"),
        ];
        let outputs = vec![
            output("DP-1", 0, 0, 1920, 1080, vec![]),
            output("DP-2", 1920, 0, 1920, 1080, vec![]),
        ];

        sort_displays_with_edids(&mut displays, &outputs, &[None, None, None]);
        let names: Vec<&str> = displays.iter().map(|d| d.model.as_str()).collect();
        assert_eq!(names, ["Left", "Right", "Unmatched"]);
    }
}
