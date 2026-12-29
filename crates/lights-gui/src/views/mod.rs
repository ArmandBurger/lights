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

//! Root overlay layout: fullscreen transparent dimmed scrim with centered
//! modular floating islands (Header, edge-to-edge Monitor Cards, optional
//! Drawer, and Unified Footer Dock).

pub(crate) mod collapsible;
pub(crate) mod header;
pub(crate) mod modals;
pub(crate) mod monitors;
pub(crate) mod presets;
pub(crate) mod status_bar;

use iced::widget::{Space, column, container, mouse_area, opaque, scrollable, stack};
use iced::{Element, Length};
use lights_core::grid::Grid;

use crate::app::{App, DrawerPanel, Message};
use crate::theme;
use crate::views::collapsible::Collapsible;

pub(crate) fn root(app: &App) -> Element<'_, Message> {
    let cols = Grid::fit(app.view.monitors.len().max(1)).columns;
    let max_width = match cols {
        1 => 460.0,
        2 => 590.0,
        3 => 840.0,
        _ => 980.0,
    };

    let monitors_area = container(scrollable(monitors::view(app)).height(Length::Shrink))
        .max_height(520.0)
        .width(Length::Fill);

    let mut hud_stack = column![header::view(app), monitors_area]
        .spacing(8)
        .width(Length::Fill);

    if let Some(panel) = app.drawer_panel {
        let drawer_content: Element<'_, Message> = match panel {
            DrawerPanel::Help => modals::help(),
            DrawerPanel::About => modals::about(),
        };

        let drawer = container(Collapsible::new(
            container(drawer_content)
                .padding([10, 12])
                .width(Length::Fill),
            app.drawer_target.is_some(),
            app.drawer_progress,
            app.drawer_gen,
        ))
        .width(Length::Fill)
        .style(theme::floating_island);

        hud_stack = hud_stack.push(drawer);
    }

    hud_stack = hud_stack.push(status_bar::view(app));

    let hud = container(hud_stack)
        .width(Length::Fill)
        .max_width(max_width);

    let scrim = mouse_area(
        container(Space::new().width(Length::Fill).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::scrim),
    )
    .on_press(Message::RequestQuit);

    let centered_hud = container(opaque(hud))
        .padding(24)
        .center_x(Length::Fill)
        .center_y(Length::Fill);

    stack![scrim, centered_hud]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
