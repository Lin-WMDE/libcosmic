// Copyright 2026 WMDE
// SPDX-License-Identifier: MPL-2.0

//! The window an application's dialog is shown in, built and owned by the framework.
//!
//! [`Application::dialog`] used to be drawn as a card over the main window. The card took
//! the mouse from the window behind it, but not the keyboard. Now the dialog gets a window
//! of its own, with the dialog title bar, sized to the dialog, and the main window keeps
//! only a modal layer. Applications are not involved: the framework opens the window when
//! `dialog` starts returning `Some` and closes it when it returns `None` again, and closing
//! the window is the application's Escape ([`Application::on_escape`]), as its Cancel.
//!
//! `WMDE_DIALOG_OVERLAY=1` in the environment brings the card over the main window back,
//! a way around a dialog that breaks in a window of its own without a rebuild.

use super::window_preset::{Chrome, WindowPreset, frame_class};
use super::{Action, Application};
use crate::{Apply, Core, Element};
use iced::{Length, Size, window};
use iced_core::event::Event;
use iced_core::widget::{Operation, Tree};
use iced_core::{Clipboard, Layout, Rectangle, Shell, Vector, Widget, layout, mouse, overlay};
use std::sync::LazyLock;

/// Size the window opens at, before it fits itself to the dialog: a dialog card of the
/// default width in the window frame.
const INITIAL_SIZE: Size = Size::new(572.0, 240.0);

/// Whether dialogs go back to the card over the main window; see the module docs.
static OVERLAY: LazyLock<bool> =
    LazyLock::new(|| std::env::var("WMDE_DIALOG_OVERLAY").is_ok_and(|value| value == "1"));

/// Whether [`Application::dialog`] is shown in a window of its own. Only the main window
/// template draws the dialog, so an application without a main window, or with its own
/// `view` in place of the template, keeps what it had.
pub(crate) fn enabled(core: &Core) -> bool {
    !*OVERLAY && core.window.use_template && core.main_window_id().is_some()
}

/// Title of the dialog window: [`Application::dialog_title`], else the main window's.
///
/// Must be in `core.title` before the window opens: the title is read once, when the
/// window is created.
pub(crate) fn title<App: Application>(app: &App) -> String {
    app.dialog_title().unwrap_or_else(|| {
        let core = app.core();
        core.main_window_id()
            .and_then(|id| core.title.get(&id))
            .cloned()
            .unwrap_or_default()
    })
}

/// Settings for the dialog window of an application whose main window is `parent`.
pub(crate) fn settings(application_id: &str, parent: Option<window::Id>) -> window::Settings {
    // The preset's size is only where the window starts: `autosize` in `view` sets the
    // size, and the equal minimum and maximum with it.
    let mut settings = WindowPreset::dialog(INITIAL_SIZE).settings(application_id);
    // A close goes to the application, as Cancel: see `Action::CloseRequested`.
    settings.exit_on_close_request = false;
    // A modal child of the main window: the compositor centres it on its parent when it maps.
    settings.platform_specific.parent = parent;
    settings.platform_specific.modal = true;
    settings
}

/// View for the dialog window `id`.
pub(crate) fn view<App: Application>(
    app: &App,
    id: window::Id,
) -> Element<'_, crate::Action<App::Message>> {
    let core = app.core();

    // A window on its way out shows nothing: one closed, or one whose dialog has a new
    // window since.
    let dialog = if core.dialog_window == Some(id) {
        crate::widget::dialog::in_window(|| app.dialog())
    } else {
        None
    };
    let Some(dialog) = dialog else {
        return crate::widget::space::horizontal().into();
    };

    let header = Chrome::dialog(
        core.title.get(&id).map_or("", String::as_str),
        crate::Action::Cosmic(Action::CloseRequested(id)),
        crate::Action::Cosmic(Action::DialogDrag),
    )
    .header(core, id);

    // A dialog asking to fill gets its own size instead: there is no window to fill yet.
    let dialog = crate::widget::id_container(
        dialog.map(crate::Action::App),
        iced_core::id::Id::new("COSMIC_dialog"),
    )
    .apply(crate::widget::container)
    .width(Length::Shrink)
    .height(Length::Shrink);

    // Shrink, not the Fill the title bar would make it: the title bar then takes the
    // dialog's width rather than all the room `autosize` offers.
    let content = crate::widget::column::with_capacity(2)
        .push(header)
        .push(dialog)
        .width(Length::Shrink)
        .height(Length::Shrink)
        .apply(crate::widget::container)
        .padding(1)
        .class(frame_class());

    // No more room than the card had over the main window, so a dialog that fills a
    // scrollable cannot grow past what it showed there.
    let bounds = core.window_size();
    let mut sized = crate::widget::autosize::autosize(
        ModalKeys {
            content: content.into(),
        },
        iced_core::id::Id::new("COSMIC_dialog_window"),
    )
    .min_width(1.)
    .min_height(1.);
    if bounds.width > 0. && bounds.height > 0. {
        sized = sized.max_width(bounds.width).max_height(bounds.height);
    }

    sized.into()
}

/// Captures the key presses nothing in the dialog took, as a modal popover does for its
/// popup ([`crate::widget::popover::modal_captures`]): the dialog's keys arrive at the
/// application with this window's id, and its shortcuts and type-to-search would run
/// behind the dialog.
struct ModalKeys<'a, Message> {
    content: Element<'a, Message>,
}

impl<Message> Widget<Message, crate::Theme, crate::Renderer> for ModalKeys<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &crate::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &crate::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &crate::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );

        if !shell.is_event_captured() && crate::widget::popover::modal_captures(event) {
            shell.capture_event();
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &crate::Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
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
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &crate::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, crate::Theme, crate::Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }

    fn drag_destinations(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        renderer: &crate::Renderer,
        dnd_rectangles: &mut iced_core::clipboard::DndDestinationRectangles,
    ) {
        self.content.as_widget().drag_destinations(
            &tree.children[0],
            layout,
            renderer,
            dnd_rectangles,
        );
    }

    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        self.content
            .as_widget()
            .a11y_nodes(layout, &tree.children[0], cursor)
    }
}

impl<'a, Message: 'a> From<ModalKeys<'a, Message>> for Element<'a, Message> {
    fn from(keys: ModalKeys<'a, Message>) -> Self {
        Element::new(keys)
    }
}
