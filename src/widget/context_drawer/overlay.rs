// Copyright 2023 System76 <info@system76.com>
// SPDX-License-Identifier: MPL-2.0

use crate::Element;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{self, Operation};
use iced::advanced::{Clipboard, Shell, overlay, renderer};
use iced::{Event, Point, Size, mouse};
use iced_core::{Renderer, touch};

/// WMDE: the bounds of the pane itself. The drawer element fills the content's width and puts
/// the pane at its end, so the overlay's own bounds cover the whole content: taking the mouse
/// over those left the content, its menu bar included, without a cursor while the drawer was
/// open.
fn pane_bounds(layout: Layout<'_>) -> iced::Rectangle {
    layout
        .children()
        .next()
        .map_or_else(|| layout.bounds(), |pane| pane.bounds())
}

pub(super) struct Overlay<'a, 'b, Message> {
    pub(crate) position: Point,
    pub(super) content: &'b mut Element<'a, Message>,
    pub(super) tree: &'b mut widget::Tree,
    pub(super) width: f32,
}

impl<Message> overlay::Overlay<Message, crate::Theme, crate::Renderer> for Overlay<'_, '_, Message>
where
    Message: Clone,
{
    fn layout(&mut self, renderer: &crate::Renderer, bounds: Size) -> layout::Node {
        let position = self.position;
        let limits = layout::Limits::new(Size::ZERO, bounds)
            .width(self.width)
            .height(bounds.height - 8.0 - position.y);

        let node = self
            .content
            .as_widget_mut()
            .layout(self.tree, renderer, &limits);
        let node_size = node.size();

        node.move_to(Point {
            x: if bounds.width > node_size.width - 8.0 {
                bounds.width - node_size.width - 8.0
            } else {
                0.0
            },
            y: if bounds.height > node_size.height - 8.0 {
                bounds.height - node_size.height - 8.0
            } else {
                0.0
            },
        })
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &crate::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        self.content.as_widget_mut().update(
            self.tree,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            &layout.bounds(),
        );
        let pane = pane_bounds(layout);
        match event {
            Event::Mouse(e) if !matches!(e, mouse::Event::CursorLeft) => {
                if cursor.is_over(pane) {
                    shell.capture_event();
                }
            }
            Event::Touch(e)
                if !matches!(e, touch::Event::FingerLost { .. }) && cursor.is_over(pane) =>
            {
                shell.capture_event();
            }
            _ => {}
        }
    }

    fn draw(
        &self,
        renderer: &mut crate::Renderer,
        theme: &crate::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        renderer.with_layer(layout.bounds(), |renderer| {
            self.content.as_widget().draw(
                self.tree,
                renderer,
                theme,
                style,
                layout,
                cursor,
                &layout.bounds(),
            );
        });
    }

    fn operate(
        &mut self,
        layout: Layout<'_>,
        renderer: &crate::Renderer,
        operation: &mut dyn Operation<()>,
    ) {
        self.content
            .as_widget_mut()
            .operate(self.tree, layout, renderer, operation);
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &crate::Renderer,
    ) -> mouse::Interaction {
        // TODO how to handle viewport here?
        let viewport = &layout.bounds();
        let interaction = self
            .content
            .as_widget()
            .mouse_interaction(self.tree, layout, cursor, viewport, renderer);
        if let mouse::Interaction::None = interaction
            && cursor.is_over(pane_bounds(layout))
        {
            return mouse::Interaction::Idle;
        }
        interaction
    }

    fn overlay<'c>(
        &'c mut self,
        layout: Layout<'c>,
        renderer: &crate::Renderer,
    ) -> Option<overlay::Element<'c, Message, crate::Theme, crate::Renderer>> {
        let viewport = &layout.bounds();

        self.content.as_widget_mut().overlay(
            self.tree,
            layout,
            renderer,
            viewport,
            iced::Vector::default(),
        )
    }
}

/// WMDE: the drawer together with the overlays of the content under it. Those of the content -
/// the menus of a menu bar, dropdowns, context menus - are drawn above the drawer and get an
/// event first; the drawer gets only an event they did not capture, so a click on a menu item
/// over the drawer does not reach the drawer as well.
pub(super) struct Stacked<'a, Message> {
    pub(super) drawer: overlay::Element<'a, Message, crate::Theme, crate::Renderer>,
    pub(super) content: overlay::Element<'a, Message, crate::Theme, crate::Renderer>,
}

impl<Message> overlay::Overlay<Message, crate::Theme, crate::Renderer> for Stacked<'_, Message> {
    fn layout(&mut self, renderer: &crate::Renderer, bounds: Size) -> layout::Node {
        layout::Node::with_children(
            bounds,
            vec![
                self.drawer.as_overlay_mut().layout(renderer, bounds),
                self.content.as_overlay_mut().layout(renderer, bounds),
            ],
        )
    }

    fn draw(
        &self,
        renderer: &mut crate::Renderer,
        theme: &crate::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        let mut children = layout.children();
        let (Some(drawer), Some(content)) = (children.next(), children.next()) else {
            return;
        };
        self.drawer
            .as_overlay()
            .draw(renderer, theme, style, drawer, cursor);
        self.content
            .as_overlay()
            .draw(renderer, theme, style, content, cursor);
    }

    fn operate(
        &mut self,
        layout: Layout<'_>,
        renderer: &crate::Renderer,
        operation: &mut dyn Operation,
    ) {
        let mut children = layout.children();
        let (Some(drawer), Some(content)) = (children.next(), children.next()) else {
            return;
        };
        operation.traverse(&mut |operation| {
            self.drawer
                .as_overlay_mut()
                .operate(drawer, renderer, operation);
            self.content
                .as_overlay_mut()
                .operate(content, renderer, operation);
        });
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &crate::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        let mut children = layout.children();
        let (Some(drawer), Some(content)) = (children.next(), children.next()) else {
            return;
        };
        self.content
            .as_overlay_mut()
            .update(event, content, cursor, renderer, clipboard, shell);
        if shell.is_event_captured() {
            return;
        }
        self.drawer
            .as_overlay_mut()
            .update(event, drawer, cursor, renderer, clipboard, shell);
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &crate::Renderer,
    ) -> mouse::Interaction {
        let mut children = layout.children();
        let (Some(drawer), Some(content)) = (children.next(), children.next()) else {
            return mouse::Interaction::default();
        };
        self.content
            .as_overlay()
            .mouse_interaction(content, cursor, renderer)
            .max(
                self.drawer
                    .as_overlay()
                    .mouse_interaction(drawer, cursor, renderer),
            )
    }

    fn overlay<'c>(
        &'c mut self,
        layout: Layout<'c>,
        renderer: &crate::Renderer,
    ) -> Option<overlay::Element<'c, Message, crate::Theme, crate::Renderer>> {
        let mut children = layout.children();
        let (drawer, content) = (children.next()?, children.next()?);
        let nested: Vec<_> = [
            self.drawer.as_overlay_mut().overlay(drawer, renderer),
            self.content.as_overlay_mut().overlay(content, renderer),
        ]
        .into_iter()
        .flatten()
        .collect();
        (!nested.is_empty()).then(|| overlay::Group::with_children(nested).overlay())
    }

    fn index(&self) -> f32 {
        self.drawer.as_overlay().index()
    }
}
