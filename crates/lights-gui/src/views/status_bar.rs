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

//! Unified floating footer dock: compact preset pills on the left, transient
//! status or concise keyboard legend + vim pending count on the right, and an
//! inline preset editor when manage mode (`+`) is open.

use iced::widget::{column, container, row, rule, svg, text};
use iced::{Alignment, Element, Font, Length, font};

use crate::app::{App, Message};
use crate::views::presets;
use crate::{icons, theme};

pub(crate) fn view(app: &App) -> Element<'_, Message> {
    let mut right = row![].spacing(8).align_y(Alignment::Center);

    if let Some(msg) = &app.status_message {
        right = right.push(
            text(msg.as_str())
                .size(11)
                .color(theme::ACCENT_SOFT)
                .wrapping(text::Wrapping::None),
        );
    } else {
        right = right.push(compact_legend());
    }

    let pending = app.vim.pending();
    if !pending.is_empty() {
        right = right.push(
            text(pending)
                .size(11)
                .font(Font {
                    family: font::Family::Monospace,
                    weight: font::Weight::Bold,
                    ..Font::DEFAULT
                })
                .color(theme::ACCENT_BRIGHT),
        );
    }

    let main_row = row![container(presets::strip(app)).width(Length::Fill), right,]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill);

    let content: Element<'_, Message> = if app.preset_manage {
        column![
            main_row,
            rule::horizontal(1).style(theme::horizontal_divider),
            presets::editor(app),
        ]
        .spacing(8)
        .width(Length::Fill)
        .into()
    } else {
        main_row.into()
    };

    container(content)
        .padding([7, 12])
        .width(Length::Fill)
        .style(theme::floating_island)
        .into()
}

fn compact_legend<'a>() -> Element<'a, Message> {
    let icon = icons::get();
    row![
        row![
            arrow(&icon.arrow_left),
            arrow(&icon.arrow_right),
            text("select").size(11).color(theme::TEXT_MUTED),
        ]
        .spacing(3)
        .align_y(Alignment::Center),
        dot(),
        key_pair("?", "keys"),
        dot(),
        key_pair("q", "quit"),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

fn arrow<'a>(handle: &svg::Handle) -> Element<'a, Message> {
    svg(handle.clone())
        .width(11)
        .height(11)
        .style(theme::svg_color(theme::TEXT_SECONDARY))
        .into()
}

fn dot<'a>() -> Element<'a, Message> {
    text("·").size(11).color(theme::TEXT_DIM).into()
}

fn key_pair<'a>(k: &'static str, label: &'static str) -> Element<'a, Message> {
    row![
        text(k)
            .size(11)
            .font(Font::MONOSPACE)
            .color(theme::TEXT_SECONDARY),
        text(label).size(11).color(theme::TEXT_MUTED),
    ]
    .spacing(4)
    .align_y(Alignment::Center)
    .into()
}
