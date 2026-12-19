// SPDX-License-Identifier: MPL-2.0

//! WMDE: a table builds the widgets of the rows near the screen, not of every row.
//!
//! The rows outside stand as two spacers of their height. [`Windowed`] holds the table's
//! column builder and, like iced's `responsive`, rebuilds the column inside `layout` when
//! other rows are wanted, so scrolling needs no message and no new `view`. Which rows are
//! wanted, and how far apart rows are, lives in the widget's tree state and survives every
//! `view`: `update` measures the pitch from the built rows, reads the scroll position from
//! the viewport the enclosing scrollable hands down, and invalidates the layout when the
//! rows on screen are no longer among those built.

use iced_core::layout::{Limits, Node};
use iced_core::widget::{Operation, Tree, tree};
use iced_core::{Clipboard, Layout, Length, Rectangle, Shell, Size, Vector, mouse, overlay};

use crate::Element;

/// Rows built before any row has been measured.
const FIRST_ROWS: usize = 48;
/// Distance between rows assumed until one is measured.
const GUESSED_PITCH: f32 = 32.0;
/// A measured pitch that moves by less than this keeps the built rows and spacers.
const PITCH_TOLERANCE: f32 = 0.5;

/// Rows wanted: `first..first + count`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    first: usize,
    count: usize,
}

#[derive(Debug)]
struct State {
    want: Span,
    pitch: Option<f32>,
}

/// The rows a table's column is built for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Plan {
    /// Rows built: `first..last`.
    pub first: usize,
    pub last: usize,
    /// Rows in the model.
    pub rows: usize,
    /// Distance from the top of one row to the top of the next.
    pub pitch: f32,
}

impl Plan {
    fn new(want: Span, pitch: Option<f32>, rows: usize) -> Self {
        let first = want.first.min(rows);
        Self {
            first,
            last: (first + want.count).min(rows),
            rows,
            pitch: pitch.unwrap_or(GUESSED_PITCH),
        }
    }

    /// The spacer for `rows` unbuilt rows, in a column with `spacing` between its children:
    /// from where the first of them would start to where the next built child starts is
    /// `rows * pitch`, and the spacer takes one spacing of that itself.
    pub fn spacer<'a, Message: 'a>(
        self,
        rows: usize,
        spacing: f32,
    ) -> Option<Element<'a, Message>> {
        (rows > 0).then(|| {
            crate::widget::Space::new()
                .height(Length::Fixed((rows as f32 * self.pitch - spacing).max(0.0)))
                .into()
        })
    }
}

/// A table's column, built only for the rows near the screen.
pub(super) struct Windowed<'a, Message> {
    build: Box<dyn Fn(Plan) -> Element<'a, Message> + 'a>,
    /// The column's size, known before it is built.
    size: Size<Length>,
    rows: usize,
    /// Children of the column before the place of the first row: the header.
    head: usize,
    /// Children of the column per row.
    per_row: usize,
    built: Option<(Plan, Element<'a, Message>)>,
}

impl<'a, Message: 'a> Windowed<'a, Message> {
    pub fn new(
        size: Size<Length>,
        rows: usize,
        head: usize,
        per_row: usize,
        build: impl Fn(Plan) -> Element<'a, Message> + 'a,
    ) -> Self {
        Self {
            build: Box::new(build),
            size,
            rows,
            head,
            per_row,
            built: None,
        }
    }

    /// Builds the column for the rows the tree's state wants, unless it is built for them.
    /// Returns whether it was built anew.
    fn sync(&mut self, tree: &Tree) -> bool {
        let state = tree.state.downcast_ref::<State>();
        let plan = Plan::new(state.want, state.pitch, self.rows);
        if self.built.as_ref().is_some_and(|(built, _)| *built == plan) {
            return false;
        }
        self.built = Some((plan, (self.build)(plan)));
        true
    }

    fn content(&self) -> &Element<'a, Message> {
        &self
            .built
            .as_ref()
            .expect("table column built in diff or layout")
            .1
    }

    /// Measures the pitch and asks for other rows when the screen has left the built ones.
    fn track(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        viewport: &Rectangle,
        shell: &mut Shell<'_, Message>,
    ) {
        let Some((plan, _)) = self.built.as_ref() else {
            return;
        };
        let built = plan.last - plan.first;
        if built == 0 {
            return;
        }
        let state = tree.state.downcast_mut::<State>();
        let bounds: Vec<Rectangle> = layout.children().map(|child| child.bounds()).collect();
        let top_spacer = usize::from(plan.first > 0);
        let place = |row: usize| self.head + top_spacer + row * self.per_row;

        let mut pitch = state.pitch;
        if built >= 2
            && let (Some(a), Some(b)) = (bounds.get(place(0)), bounds.get(place(built - 1)))
        {
            let measured = (b.y - a.y) / (built - 1) as f32;
            if measured > 0.0 {
                pitch = Some(measured);
            }
        }
        // Where row 0 starts: the top spacer, or the first row when there is none.
        let Some(origin) = bounds.get(self.head).map(|b| b.y) else {
            return;
        };

        let step = pitch.unwrap_or(GUESSED_PITCH);
        let top = viewport.y - origin;
        let bottom = top + viewport.height;
        let visible_first = ((top / step).floor().max(0.0) as usize).min(plan.rows);
        let visible_last = ((bottom / step).ceil().max(0.0) as usize).min(plan.rows);

        let pitch_moved = match (state.pitch, pitch) {
            (Some(old), Some(new)) => (old - new).abs() > PITCH_TOLERANCE,
            (None, Some(_)) => true,
            _ => false,
        };
        let covered = visible_first >= visible_last
            || (visible_first >= plan.first && visible_last <= plan.last);
        if covered && !pitch_moved {
            return;
        }

        if !covered {
            // A screen's worth of rows on either side, so that scrolling by less than a
            // screen stays within the built rows.
            let screen = (visible_last - visible_first).max(1);
            let first = visible_first.saturating_sub(screen);
            let last = (visible_last + screen).min(plan.rows);
            state.want = Span {
                first,
                count: last - first,
            };
        }
        state.pitch = pitch;
        shell.invalidate_layout();
        shell.request_redraw();
    }
}

impl<'a, Message: Clone + 'a> iced_core::Widget<Message, crate::Theme, crate::Renderer>
    for Windowed<'a, Message>
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            want: Span {
                first: 0,
                count: FIRST_ROWS,
            },
            pitch: None,
        })
    }

    fn children(&self) -> Vec<Tree> {
        // The column is built by `diff` or `layout`, from the state this tree gets.
        vec![Tree::empty()]
    }

    fn diff(&mut self, tree: &mut Tree) {
        self.sync(tree);
        let content = &mut self.built.as_mut().expect("built by sync").1;
        tree.diff_children(std::slice::from_mut(content));
    }

    fn size(&self) -> Size<Length> {
        self.size
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &crate::Renderer, limits: &Limits) -> Node {
        if self.sync(tree) {
            let content = &mut self.built.as_mut().expect("built by sync").1;
            tree.diff_children(std::slice::from_mut(content));
        }
        let content = &mut self.built.as_mut().expect("built by sync").1;
        content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut crate::Renderer,
        theme: &crate::Theme,
        style: &iced_core::renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content().as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &crate::Renderer,
    ) -> mouse::Interaction {
        self.content().as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn drag_destinations(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        renderer: &crate::Renderer,
        dnd_rectangles: &mut iced_core::clipboard::DndDestinationRectangles,
    ) {
        self.content().as_widget().drag_destinations(
            &tree.children[0],
            layout,
            renderer,
            dnd_rectangles,
        );
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &crate::Renderer,
        operation: &mut dyn Operation<()>,
    ) {
        if let Some((_, content)) = self.built.as_mut() {
            content
                .as_widget_mut()
                .operate(&mut tree.children[0], layout, renderer, operation);
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &iced::Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &crate::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if let Some((_, content)) = self.built.as_mut() {
            content.as_widget_mut().update(
                &mut tree.children[0],
                event,
                layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
        self.track(tree, layout, viewport, shell);
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &crate::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, crate::Theme, crate::Renderer>> {
        let content = &mut self.built.as_mut()?.1;
        content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }

    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        state: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        self.content()
            .as_widget()
            .a11y_nodes(layout, &state.children[0], cursor)
    }
}

impl<'a, Message: Clone + 'a> From<Windowed<'a, Message>> for Element<'a, Message> {
    fn from(widget: Windowed<'a, Message>) -> Self {
        Self::new(widget)
    }
}
