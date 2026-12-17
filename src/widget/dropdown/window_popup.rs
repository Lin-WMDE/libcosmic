// Copyright 2026 WMDE
// SPDX-License-Identifier: MPL-2.0

//! The list of a dropdown that has a window but no route for surface actions - a dropdown in
//! the window an application dialog is shown in - opened as a popup of that window by the
//! framework.
//!
//! An overlay cannot leave its window, and a dialog window is only as big as its dialog: the
//! list was cut to it, with a scrollbar. A popup is not. The application has no part in that
//! window's surfaces, so the dropdown queues its popup here and `Cosmic::update` opens it, and
//! the choice made in the popup comes back through shared state, which the dropdown turns
//! into its own message when it next updates.

use iced::window;
use iced_runtime::platform_specific::wayland::popup::SctkPopupSettings;
use std::cell::RefCell;
use std::sync::{Arc, Mutex};

/// What the list in a popup reports.
#[derive(Clone, Debug)]
pub(crate) enum Choice {
    Selected(usize),
    Close,
}

/// A popup a dropdown asked for, waiting for `Cosmic::update`.
pub(crate) struct PopupRequest {
    pub(crate) settings: SctkPopupSettings,
    pub(crate) view: Box<dyn Fn() -> crate::Element<'static, Choice> + Send + Sync>,
    /// Where the popup leaves the chosen option for the dropdown.
    pub(crate) chosen: Arc<Mutex<Option<usize>>>,
}

thread_local! {
    static REQUESTS: RefCell<Vec<PopupRequest>> = const { RefCell::new(Vec::new()) };
    static DESTROYS: RefCell<Vec<window::Id>> = const { RefCell::new(Vec::new()) };
}

/// Queues a popup to open. A widget updates where no task can be issued, so the runtime is
/// woken to have `Cosmic::update` open it.
pub(crate) fn open(request: PopupRequest) {
    REQUESTS.with(|requests| requests.borrow_mut().push(request));
    crate::widget::text_context_menu::wake_runtime();
}

/// Queues popup `id` to close.
pub(crate) fn close(id: window::Id) {
    DESTROYS.with(|destroys| destroys.borrow_mut().push(id));
    crate::widget::text_context_menu::wake_runtime();
}

/// Drains the popups queued to open.
pub(crate) fn take_requests() -> Vec<PopupRequest> {
    REQUESTS.with(|requests| std::mem::take(&mut *requests.borrow_mut()))
}

/// Drains the popups queued to close.
pub(crate) fn take_destroys() -> Vec<window::Id> {
    DESTROYS.with(|destroys| std::mem::take(&mut *destroys.borrow_mut()))
}

/// The settings and the view a [`PopupRequest`] opens with, for an application with messages
/// `Message`.
#[allow(clippy::type_complexity)]
pub(crate) fn into_popup_view<Message: 'static>(
    request: PopupRequest,
) -> (
    SctkPopupSettings,
    Box<dyn Fn() -> crate::Element<'static, crate::Action<Message>> + Send + Sync>,
) {
    let PopupRequest {
        settings,
        view,
        chosen,
    } = request;
    let id = settings.id;

    let view = Box::new(move || {
        let chosen = chosen.clone();
        view().map(move |choice| match choice {
            // The message itself has the runtime redraw every window, and the dropdown picks
            // the choice up in that update.
            Choice::Selected(index) => {
                if let Ok(mut slot) = chosen.lock() {
                    *slot = Some(index);
                }
                crate::Action::None
            }
            Choice::Close => crate::Action::Surface(crate::surface::action::destroy_popup(id)),
        })
    });

    (settings, view)
}
