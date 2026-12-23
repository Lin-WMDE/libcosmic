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

use super::window_type::{WindowAction, WindowType, dialog_view};
use super::{Action, Application};
use crate::widget::popover::modal_captures;
use crate::widget::uncaptured_keys::UncapturedKeys;
use crate::{Apply, Core, Element};
use iced::{Length, window};
use std::sync::LazyLock;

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
    let mut settings = WindowType::Dialog.settings(application_id);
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

    // A dialog asking to fill gets its own size instead: there is no window to fill yet.
    let dialog = crate::widget::id_container(
        dialog.map(crate::Action::App),
        iced_core::id::Id::new("COSMIC_dialog"),
    )
    .apply(crate::widget::container)
    .width(Length::Shrink)
    .height(Length::Shrink);

    // No more room than the card had over the main window, so a dialog that fills a
    // scrollable cannot grow past what it showed there.
    let bounds = core.window_size();
    let max_size = (bounds.width > 0. && bounds.height > 0.).then_some(bounds);

    dialog_view(
        core,
        id,
        core.title.get(&id).map_or("", String::as_str),
        |action| {
            crate::Action::Cosmic(match action {
                WindowAction::Drag => Action::DialogDrag,
                // A dialog has no other button.
                _ => Action::CloseRequested(id),
            })
        },
        // The key presses nothing in the dialog took are captured, as a modal popover does for
        // its popup: they arrive at the application with this window's id, and its shortcuts
        // and type-to-search would run behind the dialog.
        UncapturedKeys::new(dialog, |event, shell| {
            if modal_captures(event) {
                shell.capture_event();
            }
        }),
        max_size,
    )
}
