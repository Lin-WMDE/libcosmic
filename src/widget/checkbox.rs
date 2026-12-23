//! WMDE: iced's checkbox with its label in the interface font of the theme.
//!
//! Left to itself, the label takes the font the window was opened with, so a font chosen in the
//! settings reached the rest of an open window and not it.

pub use iced::widget::checkbox::*;

/// Creates a new [`Checkbox`].
#[must_use]
pub fn checkbox<'a, Message>(
    is_checked: bool,
) -> Checkbox<'a, Message, crate::Theme, crate::Renderer> {
    Checkbox::new(is_checked).font(crate::font::default())
}
