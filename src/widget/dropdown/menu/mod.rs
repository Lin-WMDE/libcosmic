// Copyright 2023 System76 <info@system76.com>
// Copyright 2019 Héctor Ramón, Iced contributors
// SPDX-License-Identifier: MPL-2.0 AND MIT

mod appearance;
use std::borrow::Cow;
use std::sync::{Arc, Mutex};

pub use appearance::{Appearance, StyleSheet};

use crate::widget::menu::{ICON_GAP, ICON_SIZE, ITEM_HEIGHT, ITEM_PADDING};
use crate::widget::{Container, RcWrapper, icon};
use iced_core::event::Event;
use iced_core::layout::{self, Layout};
use iced_core::text::{self, Text};
use iced_core::widget::Tree;
use iced_core::{
    Border, Clipboard, Element, Length, Padding, Pixels, Point, Rectangle, Renderer, Shadow, Shell,
    Size, Widget, alignment, mouse, overlay, renderer, svg, touch,
};
use iced_widget::scrollable::{Direction, Scrollable, Scrollbar};

// WMDE: the list of a dropdown is drawn like a menu (the menu standard of the stack): a 1 px
// frame, rows of `ITEM_HEIGHT` from frame to frame, the check mark of the chosen option in the
// leading icon column and the label after it.

/// Width of the frame around the list.
pub(crate) const BORDER: f32 = 1.0;

/// Distance from a row's leading edge to its label: item padding, icon column and gap.
pub(crate) const LABEL_INSET: f32 = ITEM_PADDING as f32 + ICON_SIZE as f32 + ICON_GAP;

/// Width of the scrollbar of a list too long for the room it has. It gets a strip of its own,
/// added to the list's width, so it never covers the labels.
pub(crate) const SCROLLBAR_WIDTH: f32 = 10.0;

/// The scrollbar of a list: embedded, it takes room only while the list scrolls.
pub(crate) fn list_scrollbar() -> Direction {
    Direction::Vertical(
        Scrollbar::new()
            .width(SCROLLBAR_WIDTH)
            .scroller_width(SCROLLBAR_WIDTH)
            .spacing(0),
    )
}

/// Width of a list of `width` laid out in `max_height` with `content_height` of rows and frame:
/// a list that has to scroll is wider by its scrollbar.
pub(crate) fn scrolled_width(width: f32, content_height: f32, max_height: f32) -> f32 {
    if content_height > max_height {
        width + SCROLLBAR_WIDTH
    } else {
        width
    }
}

/// WMDE: room kept between a list and the window's edges, so that the list's frame and
/// rounded corners stay inside the window instead of under its edge.
pub(crate) const EDGE: f32 = 8.0;

/// WMDE: on which side of its field a list opens, and how much room it has there.
pub(crate) struct Placement {
    pub below: bool,
    pub max_height: f32,
    pub max_width: f32,
}

/// WMDE: where a list `content_height` tall opens for a field `target_height` tall at
/// `position`, in a window of `bounds`. Down whenever the whole list fits there, up only when
/// it fits above and not below, otherwise on the roomier side, where it scrolls. The width
/// is the window's: a list wider than the room to the right of its field slides left (see
/// [`origin`]) rather than being cut.
pub(crate) fn placement(
    bounds: Size,
    position: Point,
    target_height: f32,
    content_height: f32,
) -> Placement {
    let space_below = (bounds.height - (position.y + target_height) - EDGE).max(0.0);
    let space_above = (position.y - EDGE).max(0.0);
    let below = content_height <= space_below
        || (content_height > space_above && space_below >= space_above);
    Placement {
        below,
        max_height: if below { space_below } else { space_above },
        max_width: (bounds.width - 2.0 * EDGE).max(0.0),
    }
}

/// WMDE: the top-left corner of a list of `size` placed by `placement`: under or over the
/// field, and slid left when it would cross the right edge, never past the left one.
pub(crate) fn origin(
    placement: &Placement,
    bounds: Size,
    position: Point,
    target_height: f32,
    size: Size,
) -> Point {
    let y = if placement.below {
        position.y + target_height
    } else {
        position.y - size.height
    };
    let right = bounds.width - EDGE - size.width;
    let x = if position.x > right {
        right.max(EDGE.min(position.x))
    } else {
        position.x
    };
    Point::new(x, y)
}

/// Width of a list whose widest label is `label_width`.
pub(crate) fn list_width(label_width: f32) -> f32 {
    (label_width + LABEL_INSET + f32::from(ITEM_PADDING) + 2.0 * BORDER).ceil()
}

/// Bounds of the leading icon column of a row.
pub(crate) fn icon_slot(row: Rectangle) -> Rectangle {
    let size = f32::from(ICON_SIZE);
    Rectangle {
        x: row.x + f32::from(ITEM_PADDING),
        y: (row.center_y() - size / 2.0).round(),
        width: size,
        height: size,
    }
}

/// A list of selectable options.
#[must_use]
pub struct Menu<'a, S, Message>
where
    S: AsRef<str>,
    [S]: std::borrow::ToOwned,
{
    state: State,
    options: Cow<'a, [S]>,
    icons: Cow<'a, [icon::Handle]>,
    hovered_option: Arc<Mutex<Option<usize>>>,
    selected_option: Option<usize>,
    on_selected: Box<dyn FnMut(usize) -> Message + 'a>,
    close_on_selected: Option<Message>,
    on_option_hovered: Option<&'a dyn Fn(usize) -> Message>,
    width: f32,
    padding: Padding,
    text_size: Option<f32>,
    text_line_height: text::LineHeight,
    style: (),
}

impl<'a, S: AsRef<str>, Message: 'a + std::clone::Clone> Menu<'a, S, Message>
where
    [S]: std::borrow::ToOwned,
{
    /// Creates a new [`Menu`] with the given [`State`], a list of options, and
    /// the message to produced when an option is selected.
    pub fn new(
        state: State,
        options: Cow<'a, [S]>,
        icons: Cow<'a, [icon::Handle]>,
        hovered_option: Arc<Mutex<Option<usize>>>,
        selected_option: Option<usize>,
        on_selected: impl FnMut(usize) -> Message + 'a,
        on_option_hovered: Option<&'a dyn Fn(usize) -> Message>,
        close_on_selected: Option<Message>,
    ) -> Self {
        Menu {
            state,
            options,
            icons,
            hovered_option,
            selected_option,
            on_selected: Box::new(on_selected),
            on_option_hovered,
            width: 0.0,
            padding: Padding::ZERO,
            text_size: None,
            text_line_height: text::LineHeight::default(),
            style: Default::default(),
            close_on_selected,
        }
    }

    /// Sets the width of the [`Menu`].
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Sets the [`Padding`] of the [`Menu`].
    ///
    /// WMDE: kept for compatibility and ignored: rows use the menu metrics.
    pub fn padding<P: Into<Padding>>(mut self, padding: P) -> Self {
        self.padding = padding.into();
        self
    }

    /// Sets the text size of the [`Menu`].
    pub fn text_size(mut self, text_size: impl Into<Pixels>) -> Self {
        self.text_size = Some(text_size.into().0);
        self
    }

    /// Sets the text [`LineHeight`] of the [`Menu`].
    pub fn text_line_height(mut self, line_height: impl Into<text::LineHeight>) -> Self {
        self.text_line_height = line_height.into();
        self
    }

    /// Turns the [`Menu`] into an overlay [`Element`] at the given target
    /// position.
    ///
    /// The `target_height` will be used to display the menu either on top
    /// of the target or under it, depending on the screen position and the
    /// dimensions of the [`Menu`].
    #[must_use]
    pub fn overlay(
        self,
        position: Point,
        target_height: f32,
    ) -> overlay::Element<'a, Message, crate::Theme, crate::Renderer> {
        overlay::Element::new(Box::new(Overlay::new(self, target_height, position)))
    }

    /// Turns the [`Menu`] into a popup [`Element`] at the given target
    /// position.
    ///
    /// The `target_height` will be used to display the menu either on top
    /// of the target or under it, depending on the screen position and the
    /// dimensions of the [`Menu`].
    #[must_use]
    pub fn popup(self, position: Point, target_height: f32) -> crate::Element<'a, Message> {
        Overlay::new(self, target_height, position).into()
    }
}

/// The local state of a [`Menu`].
#[must_use]
#[derive(Debug, Clone)]
pub struct State {
    pub(crate) tree: RcWrapper<Tree>,
}

impl State {
    /// Creates a new [`State`] for a [`Menu`].
    pub fn new() -> Self {
        Self {
            tree: RcWrapper::new(Tree::empty()),
        }
    }
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

struct Overlay<'a, Message> {
    state: RcWrapper<Tree>,
    container: Container<'a, Message, crate::Theme, crate::Renderer>,
    width: f32,
    /// Height of all rows and the frame, unscrolled.
    content_height: f32,
    target_height: f32,
    style: (),
    position: Point,
}

impl<'a, Message: Clone + 'a> Overlay<'a, Message> {
    pub fn new<S: AsRef<str>>(
        menu: Menu<'a, S, Message>,
        target_height: f32,
        position: Point,
    ) -> Self
    where
        [S]: ToOwned,
    {
        let Menu {
            state,
            options,
            icons,
            hovered_option,
            selected_option,
            on_selected,
            on_option_hovered,
            width,
            padding: _,
            text_size,
            text_line_height,
            style,
            close_on_selected,
        } = menu;

        let content_height = ITEM_HEIGHT.mul_add(options.len() as f32, 2.0 * BORDER);
        let mut container = Container::new(
            Scrollable::new(List {
                options,
                icons,
                hovered_option,
                selected_option,
                on_selected,
                close_on_selected,
                on_option_hovered,
                text_size,
                text_line_height,
            })
            .direction(list_scrollbar()),
        )
        .padding(BORDER)
        .class(crate::style::Container::Dropdown);

        state
            .tree
            .with_data_mut(|tree| tree.diff(&mut container as &mut dyn Widget<_, _, _>));

        Self {
            state: state.tree,
            container,
            width,
            content_height,
            target_height,
            style,
            position,
        }
    }

    fn _layout(&mut self, renderer: &crate::Renderer, bounds: Size) -> layout::Node {
        let place = placement(
            bounds,
            self.position,
            self.target_height,
            self.content_height,
        );
        let limits =
            layout::Limits::new(Size::ZERO, Size::new(place.max_width, place.max_height)).width(
                scrolled_width(self.width, self.content_height, place.max_height),
            );

        let node = self
            .state
            .with_data_mut(|tree| self.container.layout(tree, renderer, &limits));

        let size = node.size();
        node.move_to(origin(
            &place,
            bounds,
            self.position,
            self.target_height,
            size,
        ))
    }

    fn _update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &crate::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        let bounds = layout.bounds();

        self.state.with_data_mut(|tree| {
            self.container.update(
                tree, event, layout, cursor, renderer, clipboard, shell, &bounds,
            )
        })
    }

    fn _mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &crate::Renderer,
    ) -> mouse::Interaction {
        self.state.with_data(|tree| {
            self.container
                .mouse_interaction(tree, layout, cursor, viewport, renderer)
        })
    }

    fn _draw(
        &self,
        renderer: &mut crate::Renderer,
        theme: &crate::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        let appearance = theme.appearance(&self.style);
        let bounds = layout.bounds();

        renderer.fill_quad(
            renderer::Quad {
                bounds,
                border: Border {
                    width: appearance.border_width,
                    color: appearance.border_color,
                    radius: appearance.border_radius,
                },
                shadow: Shadow::default(),
                snap: true,
            },
            appearance.background,
        );

        self.state.with_data(|tree| {
            self.container
                .draw(tree, renderer, theme, style, layout, cursor, &bounds)
        })
    }
}

impl<'a, Message: Clone + 'a> iced_core::Overlay<Message, crate::Theme, crate::Renderer>
    for Overlay<'a, Message>
{
    fn layout(&mut self, renderer: &crate::Renderer, bounds: Size) -> layout::Node {
        self._layout(renderer, bounds)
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
        self._update(event, layout, cursor, renderer, clipboard, shell)
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &crate::Renderer,
    ) -> mouse::Interaction {
        self._mouse_interaction(layout, cursor, &layout.bounds(), renderer)
    }

    fn draw(
        &self,
        renderer: &mut crate::Renderer,
        theme: &crate::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        self._draw(renderer, theme, style, layout, cursor);
    }
}

impl<'a, Message: Clone + 'a> crate::widget::Widget<Message, crate::Theme, crate::Renderer>
    for Overlay<'a, Message>
{
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.width), Length::Shrink)
    }

    fn layout(
        &mut self,
        _tree: &mut iced_core::widget::Tree,
        renderer: &crate::Renderer,
        limits: &iced::Limits,
    ) -> layout::Node {
        let limits = limits.width(scrolled_width(
            self.width,
            self.content_height,
            limits.max().height,
        ));

        self.state
            .with_data_mut(|tree| self.container.layout(tree, renderer, &limits))
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &crate::Renderer,
    ) -> mouse::Interaction {
        self._mouse_interaction(layout, cursor, viewport, renderer)
    }

    fn update(
        &mut self,
        _tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &crate::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        self._update(event, layout, cursor, renderer, clipboard, shell)
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut crate::Renderer,
        theme: &crate::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        self._draw(renderer, theme, style, layout, cursor);
    }
}

impl<'a, Message: Clone + 'a> From<Overlay<'a, Message>> for crate::Element<'a, Message> {
    fn from(widget: Overlay<'a, Message>) -> Self {
        Element::new(widget)
    }
}

struct List<'a, S: AsRef<str>, Message>
where
    [S]: std::borrow::ToOwned,
{
    options: Cow<'a, [S]>,
    icons: Cow<'a, [icon::Handle]>,
    hovered_option: Arc<Mutex<Option<usize>>>,
    selected_option: Option<usize>,
    on_selected: Box<dyn FnMut(usize) -> Message + 'a>,
    close_on_selected: Option<Message>,
    on_option_hovered: Option<&'a dyn Fn(usize) -> Message>,
    text_size: Option<f32>,
    text_line_height: text::LineHeight,
}

impl<S: AsRef<str>, Message> Widget<Message, crate::Theme, crate::Renderer> for List<'_, S, Message>
where
    [S]: std::borrow::ToOwned,
    Message: Clone,
{
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &crate::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let limits = limits.width(Length::Fill).height(Length::Shrink);
        let intrinsic = Size::new(0.0, ITEM_HEIGHT * self.options.len() as f32);

        layout::Node::new(limits.resolve(Length::Fill, Length::Shrink, intrinsic))
    }

    fn update(
        &mut self,
        _state: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &crate::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let hovered_guard = self.hovered_option.lock().unwrap();
                if cursor.is_over(layout.bounds())
                    && let Some(index) = *hovered_guard
                {
                    shell.publish((self.on_selected)(index));
                    if let Some(close_on_selected) = self.close_on_selected.as_ref() {
                        shell.publish(close_on_selected.clone());
                    }
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(cursor_position) = cursor.position_in(layout.bounds()) {
                    let new_hovered_option = (cursor_position.y / ITEM_HEIGHT) as usize;
                    let mut hovered_guard = self.hovered_option.lock().unwrap();

                    if *hovered_guard != Some(new_hovered_option) {
                        shell.request_redraw();

                        if let Some(on_option_hovered) = self.on_option_hovered {
                            shell.publish(on_option_hovered(new_hovered_option));
                        }
                    }

                    *hovered_guard = Some(new_hovered_option);
                } else {
                    let mut hovered_guard = self.hovered_option.lock().unwrap();

                    if hovered_guard.is_some() {
                        *hovered_guard = None;
                        shell.request_redraw();
                    }
                }
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                let mut hovered_guard = self.hovered_option.lock().unwrap();

                if hovered_guard.is_some() {
                    *hovered_guard = None;
                    shell.request_redraw();
                }
            }
            Event::Touch(touch::Event::FingerPressed { .. }) => {
                if let Some(cursor_position) = cursor.position_in(layout.bounds()) {
                    let mut hovered_guard = self.hovered_option.lock().unwrap();

                    *hovered_guard = Some((cursor_position.y / ITEM_HEIGHT) as usize);

                    if let Some(index) = *hovered_guard {
                        shell.publish((self.on_selected)(index));
                        if let Some(close_on_selected) = self.close_on_selected.as_ref() {
                            shell.publish(close_on_selected.clone());
                        }
                        shell.capture_event();
                    }
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        _state: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &crate::Renderer,
    ) -> mouse::Interaction {
        let is_mouse_over = cursor.is_over(layout.bounds());

        if is_mouse_over {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _state: &Tree,
        renderer: &mut crate::Renderer,
        theme: &crate::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let appearance = theme.appearance(&());
        let bounds = layout.bounds();

        let text_size = self
            .text_size
            .unwrap_or_else(|| text::Renderer::default_size(renderer).0);

        let offset = viewport.y - bounds.y;
        let start = (offset / ITEM_HEIGHT).max(0.0) as usize;
        let end =
            (((offset + viewport.height) / ITEM_HEIGHT).ceil() as usize).min(self.options.len());

        let hovered = *self.hovered_option.lock().unwrap();

        for (i, option) in self.options.iter().enumerate().take(end).skip(start) {
            let row = Rectangle {
                x: bounds.x,
                y: ITEM_HEIGHT.mul_add(i as f32, bounds.y),
                width: bounds.width,
                height: ITEM_HEIGHT,
            };

            // Hover fills the whole row, square, as a menu item does; the chosen option has no
            // fill of its own.
            let color = if hovered == Some(i) {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: row,
                        border: Border::default(),
                        shadow: Shadow::default(),
                        snap: true,
                    },
                    appearance.hovered_background,
                );
                appearance.hovered_text_color
            } else {
                appearance.text_color
            };

            // The check mark takes the icon's place.
            let slot = icon_slot(row);
            if self.selected_option == Some(i) {
                let check = iced_core::Svg::new(crate::widget::common::object_select().clone())
                    .color(appearance.selected_text_color);
                svg::Renderer::draw_svg(renderer, check, slot, slot);
            } else if let Some(handle) = self.icons.get(i) {
                icon::draw(renderer, handle, slot);
            }

            let label = Rectangle {
                x: row.x + LABEL_INSET,
                y: row.center_y(),
                width: f32::INFINITY,
                height: row.height,
            };

            text::Renderer::fill_text(
                renderer,
                Text {
                    content: option.as_ref().to_string(),
                    bounds: label.size(),
                    size: Pixels(text_size),
                    line_height: self.text_line_height,
                    font: crate::font::default(),
                    align_x: text::Alignment::Left,
                    align_y: alignment::Vertical::Center,
                    shaping: text::Shaping::Advanced,
                    wrapping: text::Wrapping::default(),
                    ellipsize: text::Ellipsize::default(),
                },
                label.position(),
                color,
                *viewport,
            );
        }
    }
}

impl<'a, S: AsRef<str>, Message: 'a> From<List<'a, S, Message>>
    for Element<'a, Message, crate::Theme, crate::Renderer>
where
    [S]: std::borrow::ToOwned,
    Message: Clone,
{
    fn from(list: List<'a, S, Message>) -> Self {
        Element::new(list)
    }
}
