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

//! Clean VS Code-inspired charcoal gray and white theme with a subtle light accent.

use iced::border::{self, Radius};
use iced::widget::{button, container, rule, slider, svg, text_input};
use iced::{Background, Border, Color, Shadow, Theme};

// Charcoal surfaces (VS Code Dark Modern inspired)
pub(crate) const SCRIM: Color = Color::from_rgba(0.047, 0.047, 0.047, 0.56); // #0c0c0c @ 56%
pub(crate) const ISLAND_BG: Color = Color::from_rgb(0.118, 0.118, 0.118); // #1e1e1e
pub(crate) const SURFACE_RAISED: Color = Color::from_rgb(0.145, 0.145, 0.149); // #252526
pub(crate) const INPUT_BG: Color = Color::from_rgb(0.086, 0.086, 0.090); // #161617

pub(crate) const TILE_BG: Color = ISLAND_BG;
pub(crate) const TILE_SELECTED_BG: Color = Color::from_rgb(0.145, 0.145, 0.153); // #252527

// Neutral borders & dividers
pub(crate) const BORDER_SUBTLE: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.08);
pub(crate) const BORDER_ISLAND: Color = Color::from_rgb(0.259, 0.259, 0.271); // #424245
pub(crate) const BORDER_DIVIDER: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.20);

// Crisp neutral typography
pub(crate) const TEXT_PRIMARY: Color = Color::from_rgb(0.925, 0.925, 0.925); // #ececec
pub(crate) const TEXT_SECONDARY: Color = Color::from_rgb(0.800, 0.800, 0.800); // #cccccc
pub(crate) const TEXT_MUTED: Color = Color::from_rgb(0.588, 0.588, 0.588); // #969696
pub(crate) const TEXT_DIM: Color = Color::from_rgb(0.420, 0.420, 0.420); // #6b6b6b

// Subtle light silver-white accent
pub(crate) const ACCENT: Color = Color::from_rgb(0.784, 0.816, 0.855); // #c8d0da
pub(crate) const ACCENT_BRIGHT: Color = Color::from_rgb(0.886, 0.910, 0.941); // #e2e8f0
pub(crate) const ACCENT_SOFT: Color = Color::from_rgb(0.957, 0.965, 0.976); // #f4f6f9
pub(crate) const ACCENT_TINT: Color = Color::from_rgba(0.886, 0.910, 0.941, 0.12);
pub(crate) const ACCENT_TINT_HOVER: Color = Color::from_rgba(0.886, 0.910, 0.941, 0.20);
pub(crate) const ACCENT_BORDER: Color = Color::from_rgba(0.886, 0.910, 0.941, 0.48);
pub(crate) const ACCENT_BORDER_SOFT: Color = Color::from_rgba(0.886, 0.910, 0.941, 0.28);

// Subtle neutral-warm rose for close/delete hover
pub(crate) const ROSE_TEXT: Color = Color::from_rgb(0.945, 0.655, 0.675);
pub(crate) const ROSE_TINT: Color = Color::from_rgba(0.900, 0.350, 0.400, 0.18);
pub(crate) const ROSE_TINT_HOVER: Color = Color::from_rgba(0.900, 0.350, 0.400, 0.30);

pub(crate) fn scrim(_: &Theme) -> container::Style {
    container::Style::default()
}

/// Independent floating island panel (Header, Footer Dock, Drawer, Status card).
pub(crate) fn floating_island(_: &Theme) -> container::Style {
    // Intentionally no `Shadow`: `iced_tiny_skia` 0.14 draws quad shadows
    // with `clip_mask = None`, overwriting undamaged pixels on hover redraws.
    container::Style {
        background: Some(Background::Color(ISLAND_BG)),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: BORDER_ISLAND,
            width: 1.0,
            radius: Radius::from(6.0),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub(crate) fn monitor_tile(selected: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if selected {
            TILE_SELECTED_BG
        } else {
            TILE_BG
        })),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: if selected {
                ACCENT_BORDER
            } else {
                BORDER_ISLAND
            },
            width: 1.0,
            radius: Radius::from(6.0),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub(crate) fn modal_panel(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(SURFACE_RAISED)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: Radius::from(4.0),
        },
        snap: true,
        ..container::Style::default()
    }
}

pub(crate) fn help_row(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(SURFACE_RAISED)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: Radius::from(4.0),
        },
        snap: true,
        ..container::Style::default()
    }
}

pub(crate) fn kbd_chip(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.07))),
        text_color: Some(ACCENT_BRIGHT),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
            width: 1.0,
            radius: Radius::from(3.0),
        },
        snap: true,
        ..container::Style::default()
    }
}

pub(crate) fn pick_badge(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(ACCENT_TINT)),
        text_color: Some(ACCENT_SOFT),
        border: Border {
            color: ACCENT_BORDER_SOFT,
            width: 1.0,
            radius: Radius::from(3.0),
        },
        snap: true,
        ..container::Style::default()
    }
}

pub(crate) fn pick_num_chip(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(ACCENT_BRIGHT)),
        text_color: Some(INPUT_BG),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: Radius::from(2.0),
        },
        snap: true,
        ..container::Style::default()
    }
}

pub(crate) fn busy_dot(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(ACCENT_BRIGHT)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: Radius::from(99.0),
        },
        snap: true,
        ..container::Style::default()
    }
}

pub(crate) fn tooltip_box(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgb(0.125, 0.125, 0.129))),
        text_color: Some(TEXT_SECONDARY),
        border: Border {
            color: BORDER_ISLAND,
            width: 1.0,
            radius: Radius::from(4.0),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub(crate) fn horizontal_divider(_: &Theme) -> rule::Style {
    rule::Style {
        color: BORDER_SUBTLE,
        radius: Radius::from(0.0),
        fill_mode: rule::FillMode::Full,
        snap: true,
    }
}

pub(crate) fn header_vertical_divider(_: &Theme) -> rule::Style {
    rule::Style {
        color: BORDER_DIVIDER,
        radius: Radius::from(1.0),
        fill_mode: rule::FillMode::Full,
        snap: true,
    }
}

/// Ghost icon button (Refresh, Help, About, Separate, Manage `+`).
pub(crate) fn ghost_icon_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, text) = if active {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    (ACCENT_TINT_HOVER, ACCENT_SOFT)
                }
                _ => (ACCENT_TINT, ACCENT_SOFT),
            }
        } else {
            match status {
                button::Status::Hovered => (Color::from_rgba(1.0, 1.0, 1.0, 0.08), TEXT_PRIMARY),
                button::Status::Pressed => (Color::from_rgba(1.0, 1.0, 1.0, 0.14), TEXT_PRIMARY),
                _ => (Color::TRANSPARENT, TEXT_MUTED),
            }
        };

        button::Style {
            background: Some(Background::Color(bg)),
            text_color: text,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: Radius::from(4.0),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

/// Close ghost icon button with subtle muted rose hover.
pub(crate) fn close_icon_button(_: &Theme, status: button::Status) -> button::Style {
    let (bg, text) = match status {
        button::Status::Hovered | button::Status::Pressed => (ROSE_TINT, ROSE_TEXT),
        _ => (Color::TRANSPARENT, TEXT_MUTED),
    };

    button::Style {
        background: Some(Background::Color(bg)),
        text_color: text,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: Radius::from(4.0),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Left brightness/moon dark-toggle button on each monitor tile.
pub(crate) fn dark_toggle_button(
    is_dark: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = if is_dark {
            match status {
                button::Status::Hovered | button::Status::Pressed => ACCENT_TINT_HOVER,
                _ => ACCENT_TINT,
            }
        } else {
            match status {
                button::Status::Hovered => Color::from_rgba(1.0, 1.0, 1.0, 0.08),
                button::Status::Pressed => Color::from_rgba(1.0, 1.0, 1.0, 0.14),
                _ => Color::TRANSPARENT,
            }
        };

        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if is_dark { ACCENT_SOFT } else { ACCENT_BRIGHT },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: Radius::from(4.0),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

/// Monitor tile `−` and `+` step buttons (32×32 px).
pub(crate) fn step_button(_: &Theme, status: button::Status) -> button::Style {
    let (bg, border_color, text) = match status {
        button::Status::Hovered => (ACCENT_TINT, ACCENT_BORDER_SOFT, ACCENT_SOFT),
        button::Status::Pressed => (ACCENT_TINT_HOVER, ACCENT_BORDER, ACCENT_SOFT),
        _ => (
            Color::from_rgba(1.0, 1.0, 1.0, 0.05),
            BORDER_SUBTLE,
            TEXT_SECONDARY,
        ),
    };

    button::Style {
        background: Some(Background::Color(bg)),
        text_color: text,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: Radius::from(4.0),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Compact percentage-only preset pill button.
pub(crate) fn preset_pill(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, border_color, text) = if active {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    (ACCENT_TINT_HOVER, ACCENT_BORDER, ACCENT_SOFT)
                }
                _ => (ACCENT_TINT, ACCENT_BORDER_SOFT, ACCENT_SOFT),
            }
        } else {
            match status {
                button::Status::Hovered => (
                    Color::from_rgba(1.0, 1.0, 1.0, 0.10),
                    Color::from_rgba(1.0, 1.0, 1.0, 0.18),
                    TEXT_PRIMARY,
                ),
                button::Status::Pressed => (
                    Color::from_rgba(1.0, 1.0, 1.0, 0.15),
                    ACCENT_BORDER_SOFT,
                    TEXT_PRIMARY,
                ),
                _ => (
                    Color::from_rgba(1.0, 1.0, 1.0, 0.04),
                    BORDER_SUBTLE,
                    TEXT_SECONDARY,
                ),
            }
        };

        button::Style {
            background: Some(Background::Color(bg)),
            text_color: text,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: Radius::from(4.0),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

/// Tiny `×` delete button shown next to preset pills while in manage mode.
pub(crate) fn preset_delete_button(_: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => ROSE_TINT_HOVER,
        _ => ROSE_TINT,
    };

    button::Style {
        background: Some(Background::Color(bg)),
        text_color: ROSE_TEXT,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: Radius::from(3.0),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Primary light-accent action button (Add preset).
pub(crate) fn primary_accent_button(_: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => ACCENT_SOFT,
        _ => ACCENT_BRIGHT,
    };

    button::Style {
        background: Some(Background::Color(bg)),
        text_color: INPUT_BG,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: Radius::from(4.0),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Secondary subtle button (Done / Back).
pub(crate) fn secondary_button(_: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Color::from_rgba(1.0, 1.0, 1.0, 0.12),
        button::Status::Pressed => Color::from_rgba(1.0, 1.0, 1.0, 0.18),
        _ => Color::from_rgba(1.0, 1.0, 1.0, 0.06),
    };

    button::Style {
        background: Some(Background::Color(bg)),
        text_color: TEXT_SECONDARY,
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: Radius::from(4.0),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Clean charcoal & subtle light brightness slider (10px rail, 20px thumb).
pub(crate) fn brightness_slider(_: &Theme, status: slider::Status) -> slider::Style {
    let (fill, handle_border, handle_radius) = match status {
        slider::Status::Hovered => (ACCENT_BRIGHT, ACCENT_SOFT, 10.5),
        slider::Status::Dragged => (ACCENT_SOFT, Color::WHITE, 10.5),
        slider::Status::Active => (ACCENT, ACCENT_BRIGHT, 10.0),
    };

    slider::Style {
        rail: slider::Rail {
            backgrounds: (
                Background::Color(fill),
                Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.12)),
            ),
            width: 10.0,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: border::Radius::from(99.0),
            },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle {
                radius: handle_radius,
            },
            background: Background::Color(Color::WHITE),
            border_width: 2.0,
            border_color: handle_border,
        },
    }
}

/// Compact dark input for inline preset editing.
pub(crate) fn compact_input(_: &Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused { .. } => ACCENT_BORDER,
        text_input::Status::Hovered => Color::from_rgba(1.0, 1.0, 1.0, 0.24),
        _ => Color::from_rgba(1.0, 1.0, 1.0, 0.12),
    };

    text_input::Style {
        background: Background::Color(INPUT_BG),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: Radius::from(4.0),
        },
        icon: TEXT_MUTED,
        placeholder: TEXT_DIM,
        value: TEXT_PRIMARY,
        selection: ACCENT_TINT_HOVER,
    }
}

/// Helper to tint any monochrome SVG icon cleanly.
pub(crate) fn svg_color(color: Color) -> impl Fn(&Theme, svg::Status) -> svg::Style {
    move |_, _| svg::Style { color: Some(color) }
}
