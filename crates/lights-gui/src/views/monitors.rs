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

//! Responsive monitor grid tiles: clickable brightness/moon dark toggle on
//! the left, uncluttered percentage readout on the right, and 32px −/+ buttons
//! flanking a smooth 1% brightness slider.

use iced::widget::{Space, button, column, container, mouse_area, row, slider, svg, text};
use iced::{Alignment, Element, Font, Length, font};
use lights_core::controller::MonitorView;
use lights_core::grid::Grid;
use lights_core::types::Brightness;

use crate::app::{App, Message};
use crate::views::header::tip;
use crate::{icons, theme};

pub(crate) fn view(app: &App) -> Element<'_, Message> {
    if let Some(status) = app.view.status() {
        let subtitle = if app.view.detected {
            "Check monitor DDC/CI settings or press r to retry"
        } else {
            "Probing I2C/DDC buses in parallel"
        };

        return container(
            column![
                row![
                    container(Space::new().width(7).height(7)).style(theme::busy_dot),
                    text(status).size(13).color(theme::ACCENT_BRIGHT),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                text(subtitle).size(11).color(theme::TEXT_DIM),
            ]
            .spacing(5)
            .align_x(Alignment::Center),
        )
        .padding([28, 12])
        .center_x(Length::Fill)
        .width(Length::Fill)
        .style(theme::floating_island)
        .into();
    }

    let grid = Grid::fit(app.view.monitors.len());
    let mut rows_col = column![].spacing(8).width(Length::Fill);

    for chunk in app.view.monitors.chunks(grid.columns) {
        let mut r = row![].spacing(8).width(Length::Fill);
        for monitor in chunk {
            r = r.push(monitor_tile(monitor));
        }
        // Keep last row cells aligned with upper rows if uneven count.
        for _ in chunk.len()..grid.columns {
            r = r.push(Space::new().width(Length::FillPortion(1)));
        }
        rows_col = rows_col.push(r);
    }

    rows_col.into()
}

fn monitor_tile(monitor: &MonitorView) -> Element<'_, Message> {
    let icon = icons::get();
    let bus = monitor.bus;
    let is_dark = monitor.is_dark();

    let (dark_handle, dark_tint, dark_tooltip) = if is_dark {
        (icon.moon.clone(), theme::ACCENT_SOFT, "Restore brightness")
    } else if monitor.value.is_some_and(|v| v.get() < 50) {
        (
            icon.brightness_low.clone(),
            theme::ACCENT_BRIGHT,
            "Dark: set brightness to 0% (G)",
        )
    } else {
        (
            icon.brightness_high.clone(),
            theme::ACCENT_BRIGHT,
            "Dark: set brightness to 0% (G)",
        )
    };

    let dark_btn = tip(
        button(
            container(
                svg(dark_handle)
                    .width(16)
                    .height(16)
                    .style(theme::svg_color(dark_tint)),
            )
            .center_x(Length::Fill)
            .center_y(Length::Fill),
        )
        .width(28)
        .height(28)
        .padding(0)
        .style(theme::dark_toggle_button(is_dark))
        .on_press(Message::ToggleDark(bus)),
        dark_tooltip,
    );

    let title_block = column![
        text(monitor.display.model_name())
            .size(12)
            .font(Font {
                weight: font::Weight::Semibold,
                ..Font::DEFAULT
            })
            .color(theme::TEXT_PRIMARY)
            .wrapping(text::Wrapping::None),
        text(monitor.display.compact_summary())
            .size(10)
            .font(Font::MONOSPACE)
            .color(theme::TEXT_MUTED)
            .wrapping(text::Wrapping::None),
    ]
    .spacing(1)
    .width(Length::Fill);

    let mut readout = row![].spacing(6).align_y(Alignment::Center);
    if monitor.busy {
        readout = readout.push(container(Space::new().width(6).height(6)).style(theme::busy_dot));
    }
    readout = readout.push(
        text(monitor.compact_level_text())
            .size(18)
            .font(Font {
                family: font::Family::Monospace,
                weight: font::Weight::Bold,
                ..Font::DEFAULT
            })
            .color(theme::ACCENT_SOFT),
    );

    let top_row = row![dark_btn, title_block, readout]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill);

    let slider_val = monitor.value.map_or(0, Brightness::get);

    let minus_btn = button(
        container(
            svg(icon.subtract.clone())
                .width(14)
                .height(14)
                .style(theme::svg_color(theme::TEXT_SECONDARY)),
        )
        .center_x(Length::Fill)
        .center_y(Length::Fill),
    )
    .width(32)
    .height(32)
    .padding(0)
    .style(theme::step_button)
    .on_press(Message::ClickStep(bus, -1));

    let level_slider = slider(0u8..=100u8, slider_val, move |v| {
        Message::SliderChanged(bus, v)
    })
    .step(1u8)
    .width(Length::Fill)
    .height(22)
    .style(theme::brightness_slider);

    let plus_btn = button(
        container(
            svg(icon.add.clone())
                .width(14)
                .height(14)
                .style(theme::svg_color(theme::TEXT_SECONDARY)),
        )
        .center_x(Length::Fill)
        .center_y(Length::Fill),
    )
    .width(32)
    .height(32)
    .padding(0)
    .style(theme::step_button)
    .on_press(Message::ClickStep(bus, 1));

    let controls_row = row![minus_btn, level_slider, plus_btn]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill);

    let tile_body = container(
        column![top_row, controls_row]
            .spacing(8)
            .width(Length::Fill),
    )
    .padding([10, 12])
    .width(Length::Fill)
    .style(theme::monitor_tile(monitor.selected));

    mouse_area(tile_body)
        .on_press(Message::SelectBus(bus))
        .on_scroll(move |delta| Message::TileScroll(bus, delta))
        .into()
}
