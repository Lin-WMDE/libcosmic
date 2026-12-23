// Copyright 2026 WMDE
// SPDX-License-Identifier: MPL-2.0

//! WMDE: an alert, a dialog that only tells the user something.

use crate::widget::uncaptured_keys::UncapturedKeys;
use crate::widget::{self, Dialog, Id};
use crate::{Element, fl};
use iced_core::event::Event;
use iced_core::keyboard::{self, Key, key::Named};
use std::borrow::Cow;

/// An alert: it tells the user something and has one button, OK, which sends `on_ok`. Enter
/// presses the button, focused or not.
///
/// Return it from [`Application::dialog`](crate::Application::dialog), and send the same
/// message from [`Application::on_escape`](crate::Application::on_escape) while it is shown:
/// Escape and the close button of its window are its OK.
///
/// A window the user can cancel is a [`dialog`](crate::widget::dialog()), even while Cancel is
/// its only button.
pub fn alert<'a, Message>(title: impl Into<Cow<'a, str>>, on_ok: Message) -> Alert<'a, Message> {
    Alert {
        dialog: widget::dialog().title(title),
        on_ok,
        id: None,
    }
}

/// See [`alert`].
#[must_use]
pub struct Alert<'a, Message> {
    dialog: Dialog<'a, Message>,
    on_ok: Message,
    id: Option<Id>,
}

impl<'a, Message> Alert<'a, Message> {
    /// The text under the title.
    pub fn body(mut self, body: impl Into<Cow<'a, str>>) -> Self {
        self.dialog = self.dialog.body(body);
        self
    }

    /// The icon on the left of the text.
    pub fn icon(mut self, icon: impl Into<Element<'a, Message>>) -> Self {
        self.dialog = self.dialog.icon(icon);
        self
    }

    /// More content under the text, such as a table or an error to select and copy.
    pub fn control(mut self, control: impl Into<Element<'a, Message>>) -> Self {
        self.dialog = self.dialog.control(control);
        self
    }

    /// The id of the OK button, to focus it with
    /// [`button::focus`](crate::widget::button::focus).
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }
}

impl<'a, Message: Clone + 'static> From<Alert<'a, Message>> for Element<'a, Message> {
    fn from(alert: Alert<'a, Message>) -> Self {
        let on_ok = alert.on_ok;
        let mut ok = widget::button::suggested(fl!("ok")).on_press(on_ok.clone());
        if let Some(id) = alert.id {
            ok = ok.id(id);
        }
        UncapturedKeys::new(alert.dialog.primary_action(ok), move |event, shell| {
            if presses_ok(event) {
                shell.publish(on_ok.clone());
                shell.capture_event();
            }
        })
        .into()
    }
}

/// Whether a key press is Enter alone. A repeat is not: the key may still be held from what
/// brought the alert up.
fn presses_ok(event: &Event) -> bool {
    matches!(
        event,
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(Named::Enter),
            modifiers,
            repeat: false,
            ..
        }) if modifiers.is_empty()
    )
}

#[cfg(test)]
mod tests {
    use super::presses_ok;
    use iced_core::event::Event;
    use iced_core::keyboard::key::{Named, NativeCode, Physical};
    use iced_core::keyboard::{self, Key, Location, Modifiers};

    fn press(key: Named, modifiers: Modifiers, repeat: bool) -> Event {
        Event::Keyboard(keyboard::Event::KeyPressed {
            modified_key: Key::Named(key),
            key: Key::Named(key),
            physical_key: Physical::Unidentified(NativeCode::Unidentified),
            location: Location::Standard,
            modifiers,
            text: None,
            repeat,
        })
    }

    #[test]
    fn enter_alone_presses_ok() {
        assert!(presses_ok(&press(Named::Enter, Modifiers::empty(), false)));
        assert!(!presses_ok(&press(Named::Enter, Modifiers::empty(), true)));
        assert!(!presses_ok(&press(Named::Enter, Modifiers::ALT, false)));
        assert!(!presses_ok(&press(Named::Tab, Modifiers::empty(), false)));
    }
}
