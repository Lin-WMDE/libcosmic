// Copyright 2026 WMDE
// SPDX-License-Identifier: MPL-2.0

//! The type of a window: the one choice its size, title bar, resize border and frame follow
//! from.
//!
//! There are four types and three templates:
//!
//! - [`Tabs`](WindowType::Tabs): the application's tabs in the title bar. Always resizable,
//!   with minimize, maximize and close.
//! - [`Normal`](WindowType::Normal): a title and no tabs. Of one size or resizable; close is
//!   always there, minimize is optional, and only a resizable window can have maximize.
//! - A dialog ([`Dialog`](WindowType::Dialog)): a title, a close button, and the size of its
//!   content. It can be cancelled, and closing it is its Cancel.
//! - An alert: the same window around [`widget::alert`](crate::widget::alert), which only
//!   tells the user something. Its one button is OK, and closing it is that OK.
//! - [`Template`]: windows whose looks and behaviour are the framework's, and the application
//!   gives only the content.
//!
//! The main window takes its type from [`Settings::window_type`]. A dialog or an alert is
//! [`Application::dialog`], which the framework shows in a window of its own. Any other
//! secondary window is opened and drawn through its type:
//!
//! ```ignore
//! const PREVIEW: WindowType =
//!     WindowType::normal(Size::new(480.0, 600.0), Size::new(360.0, 180.0));
//!
//! // In update(), when opening the window:
//! let (id, task) = window::open(PREVIEW.settings(Self::APP_ID));
//!
//! // In view_window(), when drawing it:
//! PREVIEW.view(
//!     self.core(),
//!     id,
//!     fl!("preview"),
//!     move |action| Message::Window(id, action),
//!     content,
//! )
//!
//! // In update(), when its title bar is used:
//! Message::Window(id, action) => return self.core().window_action(id, action),
//! ```
//!
//! [`Application::dialog`]: super::Application::dialog
//! [`Settings::window_type`]: super::Settings::window_type

use crate::{Apply, Core, Element};
use iced::{Length, Size, window};
use std::borrow::Cow;

/// Size a dialog window opens at, before it fits itself to the dialog: a dialog card of the
/// default width in the window frame.
const DIALOG_INITIAL_SIZE: Size = Size::new(572.0, 240.0);

/// Width of the border a resizable window is resized by.
const RESIZE_BORDER: u32 = 8;

/// The type of a window. See the [module docs](self).
///
/// Every type uses client side decorations. Server side ones would hand the title bar to the
/// compositor, which decorates every window alike: xdg-decoration gives a client no way to ask
/// for fewer buttons.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowType {
    /// The application's tabs on the left of the title bar, no title; resizable, with
    /// minimize, maximize and close.
    Tabs {
        /// Size the window opens at.
        size: Size,
        /// Smallest size the user can shrink it to.
        min_size: Size,
    },
    /// A centered title and no tabs; close, and the buttons the application keeps.
    Normal {
        /// Whether the user can resize the window, and its size.
        size: WindowSize,
        /// Whether the title bar has a minimize button.
        minimize: bool,
    },
    /// A centered title and a close button; one size, that of its content.
    Dialog,
    /// A window the framework defines.
    Template(Template),
}

/// The size of a [`WindowType::Normal`] window.
///
/// Maximize belongs to the resizable size: a window of one size has nothing to maximize to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowSize {
    /// The only size of the window.
    ///
    /// Equal minimum and maximum sizes are also what the compositor reads as "this is a
    /// dialog", so the window floats instead of joining the tiling layout.
    Fixed(Size),
    /// The user can resize the window.
    ///
    /// Such a window tiles like any other unless its app id is listed in the compositor's
    /// tiling exceptions.
    Resizable {
        /// Size the window opens at.
        size: Size,
        /// Smallest size the user can shrink it to.
        min_size: Size,
        /// Whether the title bar has a maximize button, and maximizes on a double click.
        maximize: bool,
    },
}

/// The windows whose looks and behaviour are the framework's. All have a title and a close
/// button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Template {
    /// The About window, of one size. Opened by
    /// [`open_about`](super::ApplicationExt::open_about), not by applications.
    About,
    /// The window a file or a folder is chosen in. Resizable; closing it is asked of the
    /// application, as its Cancel.
    FilePicker,
    /// The window that follows a long operation. Resizable, for another operation adds a row
    /// to it; closing it is asked of the application, which may have a question of its own.
    Progress {
        /// Size the window opens at.
        size: Size,
    },
}

/// What the user asked of a window through its title bar. [`Core::window_action`] does it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowAction {
    /// The close button.
    Close,
    /// The title bar is being dragged.
    Drag,
    /// The minimize button.
    Minimize,
    /// The maximize button or a double click on the title bar: maximizes the window, or
    /// restores it.
    Maximize,
}

impl Default for WindowType {
    /// A resizable normal window with all of its buttons.
    fn default() -> Self {
        Self::normal(Size::new(1024.0, 768.0), Size::new(1.0, 1.0))
    }
}

impl From<Template> for WindowType {
    fn from(template: Template) -> Self {
        Self::Template(template)
    }
}

impl WindowType {
    /// A window with tabs.
    #[must_use]
    pub const fn tabs(size: Size, min_size: Size) -> Self {
        Self::Tabs { size, min_size }
    }

    /// A resizable normal window with minimize, maximize and close.
    #[must_use]
    pub const fn normal(size: Size, min_size: Size) -> Self {
        Self::Normal {
            size: WindowSize::Resizable {
                size,
                min_size,
                maximize: true,
            },
            minimize: true,
        }
    }

    /// A normal window of one size, with minimize and close.
    #[must_use]
    pub const fn fixed(size: Size) -> Self {
        Self::Normal {
            size: WindowSize::Fixed(size),
            minimize: true,
        }
    }

    /// Leaves a normal window without minimize. The other types have no choice of buttons.
    #[must_use]
    pub const fn without_minimize(self) -> Self {
        match self {
            Self::Normal { size, .. } => Self::Normal {
                size,
                minimize: false,
            },
            other => other,
        }
    }

    /// Leaves a resizable normal window without maximize. The other types have no choice of
    /// buttons.
    #[must_use]
    pub const fn without_maximize(self) -> Self {
        match self {
            Self::Normal {
                size: WindowSize::Resizable { size, min_size, .. },
                minimize,
            } => Self::Normal {
                size: WindowSize::Resizable {
                    size,
                    min_size,
                    maximize: false,
                },
                minimize,
            },
            other => other,
        }
    }

    /// The type of a main window whose [`Settings`](super::Settings) name only its size.
    pub(crate) fn from_limits(size: Size, limits: iced::Limits) -> Self {
        let min_size = limits.min();
        if min_size == limits.max() {
            Self::fixed(min_size)
        } else {
            Self::normal(size, min_size)
        }
    }

    /// Whether the title bar carries the application's tabs in place of a title.
    #[must_use]
    pub const fn has_tabs(&self) -> bool {
        matches!(self, Self::Tabs { .. })
    }

    /// Whether the title bar has a minimize button.
    #[must_use]
    pub const fn can_minimize(&self) -> bool {
        matches!(
            self,
            Self::Tabs { .. } | Self::Normal { minimize: true, .. }
        )
    }

    /// Whether the title bar has a maximize button, and maximizes on a double click.
    #[must_use]
    pub const fn can_maximize(&self) -> bool {
        matches!(
            self,
            Self::Tabs { .. }
                | Self::Normal {
                    size: WindowSize::Resizable { maximize: true, .. },
                    ..
                }
        )
    }

    /// Whether the user can resize the window.
    #[must_use]
    pub const fn is_resizable(&self) -> bool {
        self.min_size().is_some()
    }

    /// Size the window opens at. A dialog then takes the size of its content.
    #[must_use]
    pub const fn size(&self) -> Size {
        match *self {
            Self::Tabs { size, .. }
            | Self::Normal {
                size: WindowSize::Fixed(size) | WindowSize::Resizable { size, .. },
                ..
            }
            | Self::Template(Template::Progress { size }) => size,
            Self::Dialog => DIALOG_INITIAL_SIZE,
            Self::Template(Template::About) => Size::new(480.0, 600.0),
            Self::Template(Template::FilePicker) => Size::new(1024.0, 640.0),
        }
    }

    /// Smallest size the user can shrink the window to; `None` for a window of one size.
    const fn min_size(&self) -> Option<Size> {
        match *self {
            Self::Tabs { min_size, .. }
            | Self::Normal {
                size: WindowSize::Resizable { min_size, .. },
                ..
            } => Some(min_size),
            Self::Template(Template::FilePicker) => Some(Size::new(360.0, 180.0)),
            Self::Template(Template::Progress { .. }) => Some(Size::new(360.0, 160.0)),
            Self::Normal {
                size: WindowSize::Fixed(_),
                ..
            }
            | Self::Dialog
            | Self::Template(Template::About) => None,
        }
    }

    /// Gives `settings` the size of this type and the way it is resized.
    pub(crate) fn apply_size(&self, settings: &mut window::Settings) {
        let size = self.size();
        let min_size = self.min_size();

        settings.size = size;
        settings.min_size = Some(min_size.unwrap_or(size));
        settings.max_size = min_size.is_none().then_some(size);
        settings.resizable = min_size.is_some();
        // Load bearing, and not implied by `resizable`. The client side drag-resize handler
        // decides a window is resizable from `!is_decorated()` alone and never consults
        // `is_resizable()`, so a window of one size keeps showing resize cursors within this
        // border unless it is zero.
        settings.resize_border = if min_size.is_some() { RESIZE_BORDER } else { 0 };
    }

    /// Settings to open a secondary window of this type with, for an application with
    /// `app_id`.
    ///
    /// `app_id` is not optional in practice: window settings default to an empty application
    /// id on Linux, and a window without one gets no taskbar icon and matches no desktop entry.
    #[must_use]
    #[cfg_attr(not(target_os = "linux"), allow(unused_variables))]
    pub fn settings(&self, app_id: &str) -> window::Settings {
        let mut settings = window::Settings {
            decorations: false,
            transparent: true,
            // Otherwise the toolkit closes the window itself when the compositor asks, as on
            // Alt+F4, and the application only hears of it afterwards.
            exit_on_close_request: !matches!(
                self,
                Self::Template(Template::FilePicker | Template::Progress { .. })
            ),
            ..Default::default()
        };
        self.apply_size(&mut settings);

        #[cfg(target_os = "linux")]
        {
            settings.platform_specific.application_id = app_id.to_string();
        }

        settings
    }

    /// Draws `content` in a secondary window `id` of this type: the title bar with `title`
    /// and the buttons of the type, and the same 1px border and corner radius the main window
    /// template has. A dialog's window takes the size of `content`; any other is filled by it.
    ///
    /// `on_action` turns the use of the title bar into a message: the toolkit's own actions
    /// are hardwired to the main window. [`Core::window_action`] does what is asked.
    ///
    /// Tabs belong to the main window, whose template draws them: a secondary window of that
    /// type shows its title.
    pub fn view<'a, Message: Clone + 'static>(
        &self,
        core: &Core,
        id: window::Id,
        title: impl Into<Cow<'a, str>>,
        on_action: impl Fn(WindowAction) -> Message,
        content: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        if *self == Self::Dialog {
            return dialog_view(core, id, title, on_action, content, None);
        }

        crate::widget::column::with_capacity(2)
            .push(self.title_bar(core, id, title.into(), on_action))
            .push(content.into())
            .apply(crate::widget::container)
            .padding(1)
            .width(Length::Fill)
            .height(Length::Fill)
            .class(frame_class())
            .into()
    }

    /// The title bar of a secondary window `id` of this type.
    fn title_bar<'a, Message: Clone + 'static>(
        &self,
        core: &Core,
        id: window::Id,
        title: Cow<'a, str>,
        on_action: impl Fn(WindowAction) -> Message,
    ) -> Element<'a, Message> {
        let mut header = crate::widget::header_bar()
            .title(title)
            .focused(core.focus_chain().contains(&id))
            .on_close(on_action(WindowAction::Close))
            .on_drag(on_action(WindowAction::Drag));

        if self.can_minimize() {
            header = header.on_minimize(on_action(WindowAction::Minimize));
        }
        if self.can_maximize() {
            header = header
                .on_maximize(on_action(WindowAction::Maximize))
                .on_double_click(on_action(WindowAction::Maximize));
        }

        header.into()
    }
}

/// A dialog window: the title bar over `content`, and the window sized to the two, no larger
/// than `max_size`.
pub(crate) fn dialog_view<'a, Message: Clone + 'static>(
    core: &Core,
    id: window::Id,
    title: impl Into<Cow<'a, str>>,
    on_action: impl Fn(WindowAction) -> Message,
    content: impl Into<Element<'a, Message>>,
    #[cfg_attr(not(feature = "autosize"), allow(unused_variables))] max_size: Option<Size>,
) -> Element<'a, Message> {
    // Shrink, not the Fill the title bar would make it: the title bar then takes the width of
    // the content rather than all the room `autosize` offers.
    let window = crate::widget::column::with_capacity(2)
        .push(WindowType::Dialog.title_bar(core, id, title.into(), on_action))
        .push(content.into())
        .width(Length::Shrink)
        .height(Length::Shrink)
        .apply(crate::widget::container)
        .padding(1)
        .class(frame_class());

    #[cfg(feature = "autosize")]
    {
        let mut window = crate::widget::autosize::autosize(
            window,
            iced_core::id::Id::new("COSMIC_dialog_window"),
        )
        .min_width(1.)
        .min_height(1.);
        if let Some(max_size) = max_size {
            window = window.max_width(max_size.width).max_height(max_size.height);
        }
        window.into()
    }
    #[cfg(not(feature = "autosize"))]
    window.into()
}

/// The frame a client-decorated secondary window draws around its title bar and content: the
/// window background, and the 1px border and corner radius the compositor would otherwise
/// have drawn. Paired with `padding(1)`.
pub(super) fn frame_class() -> crate::theme::Container<'static> {
    let window_corner_radius = crate::theme::active().cosmic().radius_s();

    crate::theme::Container::custom(move |theme| crate::widget::container::Style {
        background: Some(iced::Background::Color(
            theme.cosmic().background(theme.transparent).base.into(),
        )),
        border: iced::Border {
            color: theme.cosmic().bg_divider().into(),
            width: 1.0,
            radius: window_corner_radius.into(),
        },
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::{Template, WindowType};
    use iced::{Limits, Size};

    const SIZE: Size = Size::new(480.0, 600.0);
    const MIN: Size = Size::new(360.0, 180.0);
    const PROGRESS: WindowType = WindowType::Template(Template::Progress { size: SIZE });
    const FILE_PICKER: WindowType = WindowType::Template(Template::FilePicker);
    const ABOUT: WindowType = WindowType::Template(Template::About);

    /// Minimize and maximize; close is not a choice.
    fn buttons(window: WindowType) -> (bool, bool) {
        (window.can_minimize(), window.can_maximize())
    }

    #[test]
    fn a_window_with_tabs_has_every_button() {
        let window = WindowType::tabs(SIZE, MIN);
        assert!(window.has_tabs());
        assert_eq!(buttons(window), (true, true));
        // It has no choice of buttons.
        assert_eq!(window.without_minimize().without_maximize(), window);
    }

    #[test]
    fn a_normal_window_chooses_minimize_and_maximize() {
        let window = WindowType::normal(SIZE, MIN);
        assert!(!window.has_tabs());
        assert_eq!(buttons(window), (true, true));
        assert_eq!(buttons(window.without_minimize()), (false, true));
        assert_eq!(buttons(window.without_maximize()), (true, false));
        assert!(window.without_maximize().is_resizable());
    }

    #[test]
    fn a_window_of_one_size_never_maximizes() {
        let window = WindowType::fixed(SIZE);
        assert_eq!(buttons(window), (true, false));
        assert_eq!(buttons(window.without_minimize()), (false, false));
    }

    #[test]
    fn a_dialog_and_the_templates_only_close() {
        for window in [WindowType::Dialog, ABOUT, FILE_PICKER, PROGRESS] {
            assert_eq!(buttons(window), (false, false), "{window:?}");
            assert!(!window.has_tabs(), "{window:?}");
        }
    }

    #[test]
    fn the_resize_border_follows_the_size() {
        for (window, resizable) in [
            (WindowType::tabs(SIZE, MIN), true),
            (WindowType::normal(SIZE, MIN), true),
            (WindowType::fixed(SIZE), false),
            (WindowType::Dialog, false),
            (ABOUT, false),
            (FILE_PICKER, true),
            (PROGRESS, true),
        ] {
            let settings = window.settings("fun.wmde.Test");
            assert_eq!(settings.resizable, resizable, "{window:?}");
            assert_eq!(settings.resize_border != 0, resizable, "{window:?}");
            // One size is an equal minimum and maximum: the compositor reads it so.
            assert_eq!(
                settings.max_size == settings.min_size,
                !resizable,
                "{window:?}"
            );
            assert_eq!(settings.max_size.is_some(), !resizable, "{window:?}");
            assert!(!settings.decorations, "{window:?}");
        }
    }

    #[test]
    fn a_picker_and_a_progress_window_ask_before_they_close() {
        for (window, closes) in [
            (WindowType::normal(SIZE, MIN), true),
            (ABOUT, true),
            (FILE_PICKER, false),
            (PROGRESS, false),
        ] {
            let settings = window.settings("fun.wmde.Test");
            assert_eq!(settings.exit_on_close_request, closes, "{window:?}");
        }
    }

    #[test]
    fn a_main_window_without_a_type_gets_it_from_its_limits() {
        assert_eq!(
            WindowType::from_limits(SIZE, Limits::NONE.min_width(360.0).min_height(180.0)),
            WindowType::normal(SIZE, MIN)
        );
        assert_eq!(
            WindowType::from_limits(Size::new(1024.0, 768.0), Limits::new(SIZE, SIZE)),
            WindowType::fixed(SIZE)
        );
    }
}
