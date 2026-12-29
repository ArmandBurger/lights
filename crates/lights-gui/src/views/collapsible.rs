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

//! Smooth intrinsic-height collapsible container for animated drawers.
//!
//! Measures the child at its full natural height and interpolates from the
//! previous displayed height to either the full natural height (`open = true`)
//! or `0.0` (`open = false`), clipping overflow cleanly while animating.

use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer::{self, Renderer as _};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, overlay};
use iced::mouse::{self, Cursor};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};

#[derive(Debug, Default)]
struct State {
    last_height: f32,
    morph_from: f32,
    last_gen: u64,
}

/// Wraps an element so its visible height animates smoothly to/from its true
/// unconstrained natural height without hardcoded pixel heights or scrollbars.
pub(crate) struct Collapsible<'a, Message> {
    content: Element<'a, Message>,
    open: bool,
    progress: f32,
    generation: u64,
}

impl<'a, Message> Collapsible<'a, Message> {
    pub(crate) fn new(
        content: impl Into<Element<'a, Message>>,
        open: bool,
        progress: f32,
        generation: u64,
    ) -> Self {
        Self {
            content: content.into(),
            open,
            progress: progress.clamp(0.0, 1.0),
            generation,
        }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Collapsible<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &Limits) -> Node {
        let state = tree.state.downcast_mut::<State>();
        if state.last_gen != self.generation {
            state.morph_from = state.last_height;
            state.last_gen = self.generation;
        }

        let child_limits = Limits::new(
            Size::new(limits.min().width, 0.0),
            Size::new(limits.max().width, f32::INFINITY),
        );
        let child_node =
            self.content
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &child_limits);

        let natural = child_node.size();
        let target_h = if self.open {
            natural.height.min(limits.max().height)
        } else {
            0.0
        };
        let current_h = (state.morph_from + (target_h - state.morph_from) * self.progress)
            .clamp(0.0, limits.max().height)
            .round();
        state.last_height = current_h;

        Node::with_children(Size::new(natural.width, current_h), vec![child_node])
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if bounds.height < 0.5 {
            return;
        }
        let Some(child_layout) = layout.children().next() else {
            return;
        };
        if let Some(clipped) = bounds.intersection(viewport) {
            renderer.with_layer(clipped, |renderer| {
                self.content.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    child_layout,
                    cursor,
                    &clipped,
                );
            });
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if bounds.height < 0.5 {
            return;
        }
        let Some(child_layout) = layout.children().next() else {
            return;
        };
        if let Some(clipped) = bounds.intersection(viewport) {
            self.content.as_widget_mut().update(
                &mut tree.children[0],
                event,
                child_layout,
                cursor,
                renderer,
                clipboard,
                shell,
                &clipped,
            );
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let bounds = layout.bounds();
        if bounds.height < 0.5 || !cursor.is_over(bounds) {
            return mouse::Interaction::None;
        }
        let Some(child_layout) = layout.children().next() else {
            return mouse::Interaction::None;
        };
        let Some(clipped) = bounds.intersection(viewport) else {
            return mouse::Interaction::None;
        };
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            child_layout,
            cursor,
            &clipped,
            renderer,
        )
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if let Some(child_layout) = layout.children().next() {
            self.content.as_widget_mut().operate(
                &mut tree.children[0],
                child_layout,
                renderer,
                operation,
            );
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let bounds = layout.bounds();
        if bounds.height < 0.5 {
            return None;
        }
        let child_layout = layout.children().next()?;
        let clipped = bounds.intersection(viewport)?;
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            child_layout,
            renderer,
            &clipped,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<Collapsible<'a, Message>> for Element<'a, Message> {
    fn from(collapsible: Collapsible<'a, Message>) -> Self {
        Self::new(collapsible)
    }
}
