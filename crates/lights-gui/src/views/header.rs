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

//! Compact HUD header bar: identity on the left, Link/Sync + divider + utility
//! ghost icons on the right.

use iced::widget::{Space, button, container, row, rule, svg, text, tooltip};
use iced::{Alignment, Element, Font, Length, font};

use crate::app::{App, DrawerPanel, Message};
use crate::{icons, theme};

pub(crate) fn view(app: &App) -> Element<'_, Message> {
    let icon = icons::get();

    let left = row![
        svg(icon.app.clone())
            .width(11)
            .height(14)
            .style(theme::svg_color(theme::TEXT_PRIMARY)),
        text("lights")
            .size(15)
            .line_height(1.0)
            .font(Font {
                weight: font::Weight::Semibold,
                ..Font::DEFAULT
            })
            .color(theme::TEXT_PRIMARY),
    ]
    .spacing(3)
    .align_y(Alignment::Center);

    let mut right = row![].spacing(3).align_y(Alignment::Center);

    if app.view.can_sync() {
        let sync_btn = button(
            row![
                text("Sync").size(11).color(theme::ACCENT_SOFT),
                text("=")
                    .size(11)
                    .font(Font::MONOSPACE)
                    .color(theme::ACCENT),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .padding([4, 8])
        .style(theme::ghost_icon_button(true))
        .on_press(Message::Sync);

        right = right.push(tip(
            sync_btn,
            "Set linked monitors to their average brightness (=)",
        ));
    }

    let (link_handle, link_tip) = if app.view.locked {
        (
            icon.linked.clone(),
            "Linked: all monitors move together. Click to separate (s)",
        )
    } else {
        (
            icon.separate.clone(),
            "Separate: click to link monitors together (s)",
        )
    };

    let link_color = if app.view.locked {
        theme::ACCENT_SOFT
    } else {
        theme::TEXT_MUTED
    };

    right = right.push(tip(
        ghost_icon(
            link_handle,
            link_color,
            app.view.locked,
            Message::ToggleLock,
        ),
        link_tip,
    ));

    // Crisp vertical divider separating Link/Sync from utility actions.
    right = right.push(
        container(rule::vertical(1).style(theme::header_vertical_divider))
            .height(16)
            .padding([0, 5]),
    );

    right = right.push(tip(
        ghost_icon(
            icon.refresh.clone(),
            theme::TEXT_MUTED,
            false,
            Message::Reload,
        ),
        "Re-detect monitors (r)",
    ));

    let help_active = app.drawer_target == Some(DrawerPanel::Help);
    right = right.push(tip(
        ghost_icon(
            icon.help.clone(),
            if help_active {
                theme::ACCENT_SOFT
            } else {
                theme::TEXT_MUTED
            },
            help_active,
            Message::ToggleDrawer(DrawerPanel::Help),
        ),
        "Keyboard shortcuts (?)",
    ));

    let about_active = app.drawer_target == Some(DrawerPanel::About);
    right = right.push(tip(
        ghost_icon(
            icon.info.clone(),
            if about_active {
                theme::ACCENT_SOFT
            } else {
                theme::TEXT_MUTED
            },
            about_active,
            Message::ToggleDrawer(DrawerPanel::About),
        ),
        "About and licences",
    ));

    let close_btn = button(
        container(
            svg(icon.close.clone())
                .width(15)
                .height(15)
                .style(theme::svg_color(theme::TEXT_MUTED)),
        )
        .center_x(Length::Fill)
        .center_y(Length::Fill),
    )
    .width(28)
    .height(28)
    .padding(0)
    .style(theme::close_icon_button)
    .on_press(Message::RequestQuit);

    right = right.push(tip(close_btn, "Close (q or Esc)"));

    container(
        row![left, Space::new().width(Length::Fill), right]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
    )
    .padding([8, 12])
    .width(Length::Fill)
    .style(theme::floating_island)
    .into()
}

fn ghost_icon<'a>(
    handle: svg::Handle,
    tint: iced::Color,
    active: bool,
    on_press: Message,
) -> Element<'a, Message> {
    button(
        container(
            svg(handle)
                .width(15)
                .height(15)
                .style(theme::svg_color(tint)),
        )
        .center_x(Length::Fill)
        .center_y(Length::Fill),
    )
    .width(28)
    .height(28)
    .padding(0)
    .style(theme::ghost_icon_button(active))
    .on_press(on_press)
    .into()
}

pub(crate) fn tip<'a>(
    content: impl Into<Element<'a, Message>>,
    label: &'a str,
) -> Element<'a, Message> {
    tooltip(
        content,
        container(text(label).size(11).color(theme::TEXT_SECONDARY))
            .padding([4, 8])
            .style(theme::tooltip_box),
        tooltip::Position::Bottom,
    )
    .gap(6)
    .delay(std::time::Duration::from_millis(350))
    .into()
}
