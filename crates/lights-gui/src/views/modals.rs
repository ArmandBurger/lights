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

//! In-card Help (`?`) and About (`i`) views.

use iced::widget::{Space, button, column, container, row, rule, svg, text};
use iced::{Alignment, Element, Font, Length, font};
use lights_core::{VERSION, legal};

use crate::app::Message;
use crate::{icons, theme};

pub(crate) fn help<'a>() -> Element<'a, Message> {
    let icon = icons::get();

    let header = row![
        column![
            text("Keyboard Shortcuts")
                .size(13)
                .font(Font {
                    weight: font::Weight::Semibold,
                    ..Font::DEFAULT
                })
                .color(theme::TEXT_PRIMARY),
            text("Vim-style motions and counts")
                .size(11)
                .color(theme::TEXT_MUTED),
        ]
        .spacing(1),
        Space::new().width(Length::Fill),
        back_button(),
    ]
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let items: [(Element<'a, Message>, &'static str); 12] = [
        (
            kbd_chip(
                row![
                    arrow(&icon.arrow_left),
                    arrow(&icon.arrow_right),
                    text("/ h l")
                        .size(11)
                        .font(Font::MONOSPACE)
                        .color(theme::ACCENT_BRIGHT),
                ]
                .spacing(3)
                .align_y(Alignment::Center),
            ),
            "Select previous / next monitor",
        ),
        (
            kbd_chip(
                row![
                    arrow(&icon.arrow_up),
                    arrow(&icon.arrow_down),
                    text("/ k j")
                        .size(11)
                        .font(Font::MONOSPACE)
                        .color(theme::ACCENT_BRIGHT),
                ]
                .spacing(3)
                .align_y(Alignment::Center),
            ),
            "Brighter / dimmer by 5% (snapped)",
        ),
        (
            kbd_chip(
                row![
                    text("3 then")
                        .size(11)
                        .font(Font::MONOSPACE)
                        .color(theme::ACCENT_BRIGHT),
                    arrow(&icon.arrow_up),
                ]
                .spacing(3)
                .align_y(Alignment::Center),
            ),
            "Count prefix repeats motion (15%)",
        ),
        (kbd_text("70 then %"), "Set brightness directly to 70%"),
        (kbd_text("gg / G"), "Full brightness (100%) / dark (0%)"),
        (kbd_text("s"), "Link / separate monitors (keeps deltas)"),
        (kbd_text("="), "Sync linked monitors to their average"),
        (kbd_text("p"), "Quick-pick a preset with 1–9"),
        (kbd_text("r"), "Re-detect monitors & refresh"),
        (kbd_text("?"), "Toggle keyboard shortcuts"),
        (
            kbd_text("q / Esc"),
            "Close overlay (flushes pending writes)",
        ),
        (kbd_text("Scroll"), "Step monitor under cursor by 5%"),
    ];

    let mut grid_col = column![].spacing(6).width(Length::Fill);
    let mut iter = items.into_iter();
    while let Some((left_k, left_desc)) = iter.next() {
        let mut r = row![help_entry(left_k, left_desc)]
            .spacing(6)
            .width(Length::Fill);
        if let Some((right_k, right_desc)) = iter.next() {
            r = r.push(help_entry(right_k, right_desc));
        }
        grid_col = grid_col.push(r);
    }

    column![header, grid_col]
        .spacing(10)
        .width(Length::Fill)
        .into()
}

pub(crate) fn about<'a>() -> Element<'a, Message> {
    let icon = icons::get();

    let header = row![
        svg(icon.app.clone())
            .width(18)
            .height(24)
            .style(theme::svg_color(theme::ACCENT_BRIGHT)),
        column![
            row![
                text("lights")
                    .size(13)
                    .font(Font {
                        weight: font::Weight::Semibold,
                        ..Font::DEFAULT
                    })
                    .color(theme::TEXT_PRIMARY),
                text(format!("v{VERSION}"))
                    .size(11)
                    .font(Font::MONOSPACE)
                    .color(theme::ACCENT_BRIGHT),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            text("Brightness controller via ddcutil · Iced UI (tiny-skia)")
                .size(11)
                .color(theme::TEXT_MUTED),
        ]
        .spacing(1),
        Space::new().width(Length::Fill),
        back_button(),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let details = container(
        column![
            text(format!("{} — {}", legal::COPYRIGHT, legal::WEBSITE))
                .size(11)
                .color(theme::TEXT_PRIMARY),
            text(
                "Free software under GNU GPL-3.0-or-later. Comes with ABSOLUTELY NO WARRANTY.\n\
                 Run `lights show w`, `lights show c`, or `lights show n` in a terminal for full texts."
            )
            .size(11)
            .color(theme::TEXT_MUTED),
            rule::horizontal(1).style(theme::horizontal_divider),
            text(
                "Icons: Fluent UI System Icons © Microsoft Corporation (MIT License).\n\
                 Backend: runs ddcutil (GPL-2.0-or-later) as a separate program."
            )
            .size(11)
            .color(theme::TEXT_MUTED),
            rule::horizontal(1).style(theme::horizontal_divider),
            text(format!("Contact: {}", legal::CONTACT))
                .size(11)
                .color(theme::ACCENT_SOFT),
        ]
        .spacing(7)
        .width(Length::Fill),
    )
    .padding([10, 12])
    .width(Length::Fill)
    .style(theme::modal_panel);

    column![header, details]
        .spacing(10)
        .width(Length::Fill)
        .into()
}

fn back_button<'a>() -> Element<'a, Message> {
    button(
        row![
            text("Back").size(11).color(theme::TEXT_SECONDARY),
            kbd_text("Esc"),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .padding([4, 8])
    .style(theme::secondary_button)
    .on_press(Message::CloseDrawer)
    .into()
}

fn help_entry<'a>(chip: Element<'a, Message>, desc: &'static str) -> Element<'a, Message> {
    container(
        row![
            chip,
            Space::new().width(Length::Fill),
            text(desc).size(11).color(theme::TEXT_SECONDARY),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .padding([5, 8])
    .width(Length::FillPortion(1))
    .style(theme::help_row)
    .into()
}

fn kbd_chip<'a>(inner: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(inner)
        .padding([2, 6])
        .style(theme::kbd_chip)
        .into()
}

fn kbd_text<'a>(label: &'static str) -> Element<'a, Message> {
    kbd_chip(
        text(label)
            .size(11)
            .font(Font::MONOSPACE)
            .color(theme::ACCENT_BRIGHT),
    )
}

fn arrow<'a>(handle: &svg::Handle) -> Element<'a, Message> {
    svg(handle.clone())
        .width(11)
        .height(11)
        .style(theme::svg_color(theme::ACCENT_BRIGHT))
        .into()
}
