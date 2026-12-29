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

//! Ultra-compact percentage-only preset controls rendered inside the unified
//! floating footer dock.

use iced::widget::{button, container, row, svg, text, text_input};
use iced::{Alignment, Element, Font, Length, font};

use crate::app::{App, Message};
use crate::views::header::tip;
use crate::{icons, theme};

/// Left-side preset pills + inline `+` manage toggle for the unified footer dock.
pub(crate) fn strip(app: &App) -> Element<'_, Message> {
    let icon = icons::get();
    let mut pills = row![].spacing(4).align_y(Alignment::Center);

    if app.preset_pick_mode {
        pills = pills.push(
            container(
                text("1–9 · Esc")
                    .size(10)
                    .font(Font::MONOSPACE)
                    .color(theme::ACCENT_SOFT),
            )
            .padding([2, 5])
            .style(theme::pick_badge),
        );
    }

    if app.presets.is_empty() {
        pills = pills.push(text("No presets").size(11).color(theme::TEXT_DIM));
    } else {
        for (idx, preset) in app.presets.iter().enumerate() {
            let active = app.view.all_at(preset.level);
            let mut label_row = row![].spacing(4).align_y(Alignment::Center);

            if app.preset_pick_mode && idx < 9 {
                label_row = label_row.push(
                    container(
                        text(format!("{}", idx + 1))
                            .size(9)
                            .font(Font {
                                family: font::Family::Monospace,
                                weight: font::Weight::Bold,
                                ..Font::DEFAULT
                            })
                            .color(iced::Color::from_rgb(0.05, 0.05, 0.06)),
                    )
                    .padding([1, 4])
                    .style(theme::pick_num_chip),
                );
            }

            label_row = label_row.push(
                text(preset.level.to_string())
                    .size(11)
                    .font(Font::MONOSPACE)
                    .color(if active {
                        theme::ACCENT_SOFT
                    } else {
                        theme::TEXT_SECONDARY
                    }),
            );

            let pill_btn = button(label_row)
                .padding([3, 8])
                .style(theme::preset_pill(active))
                .on_press(Message::ApplyPreset(preset.level));

            let mut item = row![pill_btn].spacing(2).align_y(Alignment::Center);

            if app.preset_manage {
                let name = preset.name.clone();
                let del_btn = button(
                    container(text("×").size(12).color(theme::ROSE_TEXT))
                        .center_x(Length::Fill)
                        .center_y(Length::Fill),
                )
                .width(20)
                .height(20)
                .padding(0)
                .style(theme::preset_delete_button)
                .on_press(Message::DeletePreset(name));

                item = item.push(del_btn);
            }

            pills = pills.push(item);
        }
    }

    let manage_tint = if app.preset_manage {
        theme::ACCENT_SOFT
    } else {
        theme::TEXT_MUTED
    };

    let manage_btn = tip(
        button(
            container(
                svg(icon.add.clone())
                    .width(12)
                    .height(12)
                    .style(theme::svg_color(manage_tint)),
            )
            .center_x(Length::Fill)
            .center_y(Length::Fill),
        )
        .width(24)
        .height(24)
        .padding(0)
        .style(theme::ghost_icon_button(app.preset_manage))
        .on_press(Message::TogglePresetManage),
        "Add or delete presets",
    );

    pills.push(manage_btn).wrap().into()
}

/// Inline preset creation row shown inside the unified footer dock in manage mode.
pub(crate) fn editor(app: &App) -> Element<'_, Message> {
    let level_input = text_input("60", &app.preset_level_input)
        .on_input(Message::PresetLevelInput)
        .on_submit(Message::SavePreset)
        .size(12)
        .font(Font::MONOSPACE)
        .padding([4, 7])
        .width(52)
        .style(theme::compact_input);

    let name_input = text_input("optional key (config.toml)", &app.preset_name_input)
        .on_input(Message::PresetNameInput)
        .on_submit(Message::SavePreset)
        .size(11)
        .padding([4, 8])
        .width(Length::Fill)
        .style(theme::compact_input);

    let add_btn = button(
        text("Add")
            .size(11)
            .font(Font {
                weight: font::Weight::Semibold,
                ..Font::DEFAULT
            })
            .color(iced::Color::from_rgb(0.05, 0.05, 0.06)),
    )
    .padding([4, 10])
    .style(theme::primary_accent_button)
    .on_press(Message::SavePreset);

    let done_btn = button(text("Done").size(11).color(theme::TEXT_SECONDARY))
        .padding([4, 8])
        .style(theme::secondary_button)
        .on_press(Message::TogglePresetManage);

    row![
        level_input,
        text("%").size(11).color(theme::TEXT_MUTED),
        name_input,
        add_btn,
        done_btn,
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}
