use super::Model;
pub use crate::widget::dropdown::menu::{Appearance, StyleSheet};

use crate::widget::Container;
use crate::widget::dropdown::menu::{
    BORDER, LABEL_INSET, icon_slot, list_scrollbar, scrolled_width,
};
use crate::widget::menu::{DIVIDER_HEIGHT, ITEM_HEIGHT};
use iced_core::event::Event;
use iced_core::layout::{self, Layout};
use iced_core::text::{self, Text};
use iced_core::widget::Tree;
use iced_core::{
    Border, Clipboard, Color, Element, Length, Padding, Pixels, Point, Rectangle, Renderer, Shadow,
    Shell, Size, Vector, Widget, alignment, mouse, overlay, renderer, svg, touch,
};
use iced_widget::scrollable::Scrollable;

/// A dropdown menu with multiple lists.
#[must_use]
pub struct Menu<'a, S, Item, Message>
where
    S: AsRef<str>,
{
    state: &'a mut State,
    options: &'a Model<S, Item>,
    hovered_option: &'a mut Option<Item>,
    selected_option: Option<&'a Item>,
    on_selected: Box<dyn FnMut(Item) -> Message + 'a>,
    on_option_hovered: Option<&'a dyn Fn(Item) -> Message>,
    width: f32,
    padding: Padding,
    text_size: Option<f32>,
    text_line_height: text::LineHeight,
    style: (),
}

impl<'a, S, Item, Message: 'a> Menu<'a, S, Item, Message>
where
    S: AsRef<str>,
    Item: Clone + PartialEq,
{
    /// Creates a new [`Menu`] with the given [`State`], a list of options, and
    /// the message to produced when an option is selected.
    pub(super) fn new(
        state: &'a mut State,
        options: &'a Model<S, Item>,
        hovered_option: &'a mut Option<Item>,
        selected_option: Option<&'a Item>,
        on_selected: impl FnMut(Item) -> Message + 'a,
        on_option_hovered: Option<&'a dyn Fn(Item) -> Message>,
    ) -> Self {
        Menu {
            state,
            options,
            hovered_option,
            selected_option,
            on_selected: Box::new(on_selected),
            on_option_hovered,
            width: 0.0,
            padding: Padding::ZERO,
            text_size: None,
            text_line_height: text::LineHeight::Absolute(Pixels::from(16.0)),
            style: Default::default(),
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
}

/// The local state of a [`Menu`].
#[must_use]
#[derive(Debug)]
pub(super) struct State {
    tree: Tree,
}

impl State {
    /// Creates a new [`State`] for a [`Menu`].
    pub fn new() -> Self {
        Self {
            tree: Tree::empty(),
        }
    }
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

struct Overlay<'a, Message> {
    state: &'a mut Tree,
    container: Container<'a, Message, crate::Theme, crate::Renderer>,
    width: f32,
    /// Height of all rows, dividers and the frame, unscrolled.
    content_height: f32,
    target_height: f32,
    style: (),
    position: Point,
}

impl<'a, Message: 'a> Overlay<'a, Message> {
    pub fn new<S: AsRef<str>, Item: Clone + PartialEq>(
        menu: Menu<'a, S, Item, Message>,
        target_height: f32,
        position: Point,
    ) -> Self {
        let Menu {
            state,
            options,
            hovered_option,
            selected_option,
            on_selected,
            on_option_hovered,
            width,
            padding: _,
            text_size,
            text_line_height,
            style,
        } = menu;

        let content_height = options.element_heights().sum::<f32>() + 2.0 * BORDER;
        // WMDE: rows run from frame to frame, as in a menu.
        let mut container = Container::new(
            Scrollable::new(InnerList {
                options,
                hovered_option,
                selected_option,
                on_selected,
                on_option_hovered,
                text_size,
                text_line_height,
            })
            .direction(list_scrollbar()),
        )
        .padding(BORDER)
        .class(crate::style::Container::Dropdown);

        state.tree.diff(&mut container as &mut dyn Widget<_, _, _>);

        Self {
            state: &mut state.tree,
            container,
            width,
            content_height,
            target_height,
            style,
            position,
        }
    }
}

impl<Message> iced_core::Overlay<Message, crate::Theme, crate::Renderer> for Overlay<'_, Message> {
    fn layout(&mut self, renderer: &crate::Renderer, bounds: Size) -> layout::Node {
        let position = self.position;
        let space_below = bounds.height - (position.y + self.target_height);
        let space_above = position.y;

        // The list is as wide as its own contents, and the room to the right of the field is
        // not what decides that: it is laid out against the whole window and slides left when
        // it would otherwise run off the edge. Clipping it to what is left to the right made a
        // field the width of its own label wrap every entry longer than that label.
        let max_height = if space_below > space_above {
            space_below
        } else {
            space_above
        };
        let limits = layout::Limits::new(Size::ZERO, Size::new(bounds.width, max_height))
            .width(scrolled_width(self.width, self.content_height, max_height));

        let node = self.container.layout(self.state, renderer, &limits);

        let node_size = node.size();
        let mut origin = if space_below > space_above {
            position + Vector::new(0.0, self.target_height)
        } else {
            position - Vector::new(0.0, node_size.height)
        };
        // What does not fit to the right is taken from the left, and never past the edge.
        origin.x = origin.x.min(bounds.width - node_size.width).max(0.0);
        node.move_to(origin)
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
        let bounds = layout.bounds();

        self.container.update(
            self.state, event, layout, cursor, renderer, clipboard, shell, &bounds,
        )
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &crate::Renderer,
    ) -> mouse::Interaction {
        self.container
            .mouse_interaction(self.state, layout, cursor, &layout.bounds(), renderer)
    }

    fn draw(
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

        self.container
            .draw(self.state, renderer, theme, style, layout, cursor, &bounds);
    }
}

struct InnerList<'a, S, Item, Message> {
    options: &'a Model<S, Item>,
    hovered_option: &'a mut Option<Item>,
    selected_option: Option<&'a Item>,
    on_selected: Box<dyn FnMut(Item) -> Message + 'a>,
    on_option_hovered: Option<&'a dyn Fn(Item) -> Message>,
    text_size: Option<f32>,
    text_line_height: text::LineHeight,
}

impl<S, Item, Message> Widget<Message, crate::Theme, crate::Renderer>
    for InnerList<'_, S, Item, Message>
where
    S: AsRef<str>,
    Item: Clone + PartialEq,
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
        let intrinsic = Size::new(0.0, self.options.element_heights().sum());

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
        let bounds = layout.bounds();

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if cursor.is_over(bounds)
                    && let Some(item) = self.hovered_option.as_ref()
                {
                    shell.publish((self.on_selected)(item.clone()));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(cursor_position) = cursor.position_in(bounds) {
                    let heights = self.options.element_heights();

                    let mut current_offset = 0.0;

                    let previous_hover_option = self.hovered_option.clone();
                    *self.hovered_option = None;

                    for (element, elem_height) in self.options.elements().zip(heights) {
                        let bounds = Rectangle {
                            x: 0.0,
                            y: 0.0 + current_offset,
                            width: bounds.width,
                            height: elem_height,
                        };

                        if bounds.contains(cursor_position) {
                            if let OptionElement::Option((_, item)) = element {
                                *self.hovered_option = Some(item.clone());
                                if previous_hover_option.as_ref() != Some(item)
                                    && let Some(on_option_hovered) = self.on_option_hovered
                                {
                                    shell.publish(on_option_hovered(item.clone()));
                                }
                            }

                            break;
                        }
                        current_offset += elem_height;
                    }

                    if *self.hovered_option != previous_hover_option {
                        shell.request_redraw();
                    }
                } else if self.hovered_option.is_some() {
                    *self.hovered_option = None;
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                if self.hovered_option.is_some() {
                    *self.hovered_option = None;
                    shell.request_redraw();
                }
            }
            Event::Touch(touch::Event::FingerPressed { .. }) => {
                if let Some(cursor_position) = cursor.position_in(bounds) {
                    let heights = self.options.element_heights();

                    let mut current_offset = 0.0;

                    let previous_hover_option = self.hovered_option.take();

                    for (element, elem_height) in self.options.elements().zip(heights) {
                        let bounds = Rectangle {
                            x: 0.0,
                            y: 0.0 + current_offset,
                            width: bounds.width,
                            height: elem_height,
                        };

                        if bounds.contains(cursor_position) {
                            *self.hovered_option = if let OptionElement::Option((_, item)) = element
                            {
                                if previous_hover_option.as_ref() == Some(item) {
                                    previous_hover_option
                                } else {
                                    Some(item.clone())
                                }
                            } else {
                                None
                            };

                            if let Some(item) = self.hovered_option {
                                shell.publish((self.on_selected)(item.clone()));
                            }

                            break;
                        }
                        current_offset += elem_height;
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

    #[allow(clippy::too_many_lines)]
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
        let visible_options = self.options.visible_options(offset, viewport.height);

        let label =
            |renderer: &mut crate::Renderer, content: &str, row: Rectangle, color: Color| {
                let bounds = Rectangle {
                    x: row.x + LABEL_INSET,
                    y: row.center_y(),
                    width: f32::INFINITY,
                    height: row.height,
                };
                text::Renderer::fill_text(
                    renderer,
                    Text {
                        content: content.to_string(),
                        bounds: bounds.size(),
                        size: iced::Pixels(text_size),
                        line_height: self.text_line_height,
                        font: crate::font::default(),
                        align_x: text::Alignment::Left,
                        align_y: alignment::Vertical::Center,
                        shaping: text::Shaping::Advanced,
                        wrapping: text::Wrapping::default(),
                        ellipsize: text::Ellipsize::default(),
                    },
                    bounds.position(),
                    color,
                    *viewport,
                );
            };

        for (elem, elem_height, elem_offset) in visible_options {
            let row = Rectangle {
                x: bounds.x,
                y: bounds.y + elem_offset,
                width: bounds.width,
                height: elem_height,
            };

            match elem {
                OptionElement::Option((option, item)) => {
                    // WMDE: a menu item: square hover from frame to frame, no fill of the
                    // chosen option, its check mark in the icon column.
                    let color = if self.hovered_option.as_ref() == Some(item) {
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

                    if self.selected_option == Some(item) {
                        let slot = icon_slot(row);
                        let check = svg::Svg::new(crate::widget::common::object_select().clone())
                            .color(appearance.selected_text_color);
                        svg::Renderer::draw_svg(renderer, check, slot, slot);
                    }

                    label(renderer, option.as_ref(), row, color);
                }

                // WMDE: the menu divider: 3 + a 1 px line + 3, the full inner width.
                OptionElement::Separator => {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: Rectangle {
                                y: row.y + ((DIVIDER_HEIGHT - 1.0) / 2.0).floor(),
                                height: 1.0,
                                ..row
                            },
                            border: Border::default(),
                            shadow: Shadow::default(),
                            snap: true,
                        },
                        Color::from(
                            theme
                                .cosmic()
                                .background(theme.transparent)
                                .component
                                .divider,
                        ),
                    );
                }

                // WMDE: a group header sits in the label column, dimmed like an inactive item.
                OptionElement::Description(description) => {
                    label(
                        renderer,
                        description.as_ref(),
                        row,
                        appearance.description_color,
                    );
                }
            }
        }
    }
}

impl<'a, S, Item, Message: 'a> From<InnerList<'a, S, Item, Message>>
    for Element<'a, Message, crate::Theme, crate::Renderer>
where
    S: AsRef<str>,
    Item: Clone + PartialEq,
{
    fn from(list: InnerList<'a, S, Item, Message>) -> Self {
        Element::new(list)
    }
}

pub(super) enum OptionElement<'a, S, Item> {
    Description(&'a S),
    Option(&'a (S, Item)),
    Separator,
}

impl<S, Message> Model<S, Message> {
    pub(super) fn elements(&self) -> impl Iterator<Item = OptionElement<'_, S, Message>> + '_ {
        // WMDE: a divider stands only between two lists, never at the edge of the menu.
        let last = self.lists.len().saturating_sub(1);
        self.lists.iter().enumerate().flat_map(move |(i, list)| {
            let description = list
                .description
                .as_ref()
                .into_iter()
                .map(OptionElement::Description);

            let options = list.options.iter().map(OptionElement::Option);

            description
                .chain(options)
                .chain((i < last).then_some(OptionElement::Separator))
        })
    }

    fn element_heights(&self) -> impl Iterator<Item = f32> + '_ {
        self.elements().map(|element| match element {
            OptionElement::Option(_) | OptionElement::Description(_) => ITEM_HEIGHT,
            OptionElement::Separator => DIVIDER_HEIGHT,
        })
    }

    /// Elements that fit in the viewport, with their height and offset from the list top.
    fn visible_options(
        &self,
        offset: f32,
        height: f32,
    ) -> impl Iterator<Item = (OptionElement<'_, S, Message>, f32, f32)> + '_ {
        let mut current = 0.0;
        self.elements()
            .zip(self.element_heights())
            .filter_map(move |(element, element_height)| {
                let start = current;
                let end = current + element_height;
                current = end;
                (end > offset && start < offset + height).then_some((
                    element,
                    element_height,
                    start,
                ))
            })
    }
}
