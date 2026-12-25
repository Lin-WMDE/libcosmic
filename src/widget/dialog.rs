use crate::iced::{Length, Pixels};
use crate::{Element, style, theme, widget};
use std::borrow::Cow;

pub fn dialog<'a, Message>() -> Dialog<'a, Message> {
    Dialog::new()
}

thread_local! {
    /// WMDE: set while the framework builds a dialog for the window of its own
    /// (`crate::app::dialog_window`), so that the dialog is laid out as a window's body rather
    /// than as a card over another window.
    static IN_WINDOW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// WMDE: whether a dialog for a window of its own is being built (see [`in_window`]).
#[cfg(all(wayland_platform, target_os = "linux"))]
pub(crate) fn building_for_window() -> bool {
    IN_WINDOW.with(std::cell::Cell::get)
}

/// WMDE: builds, through `f`, a dialog that is shown in a window of its own. The dialog has to
/// become an `Element` inside `f`.
#[cfg(all(wayland_platform, target_os = "linux"))]
pub fn in_window<R>(f: impl FnOnce() -> R) -> R {
    let before = IN_WINDOW.with(|flag| flag.replace(true));
    let result = f();
    IN_WINDOW.with(|flag| flag.set(before));
    result
}

/// WMDE: the window form of a dialog, as a Windows message box: the content on the layer one
/// step above the window, the buttons at the bottom on the window's own background. No card,
/// border or shadow of its own: the window frame is the dialog's frame.
const WINDOW_BODY_PADDING: f32 = 24.0;
const WINDOW_FOOTER_PADDING: [f32; 2] = [16.0, 24.0];
const WINDOW_BUTTON_SPACING: f32 = 8.0;

pub struct Dialog<'a, Message> {
    title: Option<Cow<'a, str>>,
    icon: Option<Element<'a, Message>>,
    body: Option<Cow<'a, str>>,
    controls: Vec<Element<'a, Message>>,
    primary_action: Option<Element<'a, Message>>,
    secondary_action: Option<Element<'a, Message>>,
    tertiary_action: Option<Element<'a, Message>>,
    width: Option<Length>,
    height: Option<Length>,
    max_width: Option<Pixels>,
    max_height: Option<Pixels>,
    is_overlay: bool,
}

impl<Message> Default for Dialog<'_, Message> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a, Message> Dialog<'a, Message> {
    pub fn new() -> Self {
        Self {
            title: None,
            icon: None,
            body: None,
            controls: Vec::new(),
            primary_action: None,
            secondary_action: None,
            tertiary_action: None,
            width: None,
            height: None,
            max_width: None,
            max_height: None,
            is_overlay: true,
        }
    }

    pub fn title(mut self, title: impl Into<Cow<'a, str>>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<Element<'a, Message>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn body(mut self, body: impl Into<Cow<'a, str>>) -> Self {
        self.body = Some(body.into());
        self
    }

    pub fn control(mut self, control: impl Into<Element<'a, Message>>) -> Self {
        self.controls.push(control.into());
        self
    }

    pub fn primary_action(mut self, button: impl Into<Element<'a, Message>>) -> Self {
        self.primary_action = Some(button.into());
        self
    }

    pub fn secondary_action(mut self, button: impl Into<Element<'a, Message>>) -> Self {
        self.secondary_action = Some(button.into());
        self
    }

    pub fn tertiary_action(mut self, button: impl Into<Element<'a, Message>>) -> Self {
        self.tertiary_action = Some(button.into());
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = Some(width.into());
        self
    }

    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = Some(height.into());
        self
    }

    pub fn max_height(mut self, max_height: impl Into<Pixels>) -> Self {
        self.max_height = Some(max_height.into());
        self
    }

    pub fn max_width(mut self, max_width: impl Into<Pixels>) -> Self {
        self.max_width = Some(max_width.into());
        self
    }

    pub fn is_overlay(mut self, is_overlay: bool) -> Self {
        self.is_overlay = is_overlay;
        self
    }
}

impl<'a, Message: Clone + 'static> From<Dialog<'a, Message>> for Element<'a, Message> {
    fn from(dialog: Dialog<'a, Message>) -> Self {
        let cosmic_theme::Spacing {
            space_l,
            space_m,
            space_s,
            space_xxs,
            ..
        } = theme::THEME.lock().unwrap().cosmic().spacing;

        let mut content_col = widget::column::with_capacity(3 + dialog.controls.len() * 2);

        let mut should_space = false;

        if let Some(title) = dialog.title {
            // WMDE: a dialog's title is 20 px bold (Title 4), the size of a Windows 11 dialog's
            // title; Title 3 put a two-line heading over a one-line question.
            content_col = content_col.push(widget::text::title4(title));
            should_space = true;
        }
        if let Some(body) = dialog.body {
            if should_space {
                content_col = content_col
                    .push(widget::space::vertical().height(Length::Fixed(space_xxs.into())));
            }
            content_col = content_col.push(
                widget::container(widget::scrollable(widget::text::body(body))).max_height(300.),
            );
            should_space = true;
        }
        for control in dialog.controls {
            if should_space {
                content_col = content_col
                    .push(widget::space::vertical().height(Length::Fixed(space_s.into())));
            }
            content_col = content_col.push(control);
            should_space = true;
        }

        let mut content_row = widget::row::with_capacity(2).spacing(space_s);
        if let Some(icon) = dialog.icon {
            content_row = content_row.push(icon);
        }
        content_row = content_row.push(content_col);

        if IN_WINDOW.with(std::cell::Cell::get) {
            // As a message box: every button on the right, the tertiary one first, so that a
            // text button's own padding does not set it off from the content's edge.
            let mut button_row = widget::row::with_capacity(4).spacing(WINDOW_BUTTON_SPACING);
            button_row = button_row.push(widget::space::horizontal());
            for button in [
                dialog.tertiary_action,
                dialog.secondary_action,
                dialog.primary_action,
            ]
            .into_iter()
            .flatten()
            {
                button_row = button_row.push(button);
            }
            return window_form(
                dialog.width,
                dialog.height,
                dialog.max_width,
                dialog.max_height,
                content_row.into(),
                button_row.into(),
            );
        }

        let mut button_row = widget::row::with_capacity(4).spacing(space_xxs);
        if let Some(button) = dialog.tertiary_action {
            button_row = button_row.push(button);
        }
        button_row = button_row.push(widget::space::horizontal());
        if let Some(button) = dialog.secondary_action {
            button_row = button_row.push(button);
        }
        if let Some(button) = dialog.primary_action {
            button_row = button_row.push(button);
        }

        let mut container = widget::container(
            widget::column::with_children([content_row.into(), button_row.into()]).spacing(space_l),
        )
        .class(style::Container::Dialog(dialog.is_overlay))
        .padding(space_m)
        .width(dialog.width.unwrap_or(Length::Fixed(570.0)));

        if let Some(height) = dialog.height {
            container = container.height(height);
        }

        if let Some(max_width) = dialog.max_width {
            container = container.max_width(max_width);
        }

        if let Some(max_height) = dialog.max_height {
            container = container.max_height(max_height);
        }

        Element::from(container)
    }
}

/// WMDE: the window form of a dialog (see [`in_window`]).
fn window_form<'a, Message: Clone + 'static>(
    width: Option<Length>,
    height: Option<Length>,
    max_width: Option<Pixels>,
    max_height: Option<Pixels>,
    content: Element<'a, Message>,
    buttons: Element<'a, Message>,
) -> Element<'a, Message> {
    let body = widget::container(content)
        .padding(WINDOW_BODY_PADDING)
        .width(Length::Fill)
        .height(height.map_or(Length::Shrink, |_| Length::Fill))
        // Square: the band runs from frame to frame, under the title bar and over the footer.
        .class(theme::Container::custom(|theme| {
            let primary = theme.cosmic().primary(theme.transparent);
            iced::widget::container::Style {
                icon_color: Some(primary.on.into()),
                text_color: Some(primary.on.into()),
                background: Some(iced::Background::Color(primary.base.into())),
                ..Default::default()
            }
        }));

    // Square at the top, the window's radius at the bottom, less the frame's 1px: the footer
    // fills the window's bottom corners.
    let radius = (theme::active().cosmic().radius_s()[2] - 1.0).max(0.0);
    let footer = widget::container(buttons)
        .padding(WINDOW_FOOTER_PADDING)
        .width(Length::Fill)
        .class(theme::Container::custom(move |theme| {
            iced::widget::container::Style {
                background: Some(iced::Background::Color(
                    theme.cosmic().background(theme.transparent).base.into(),
                )),
                border: iced::Border {
                    radius: [0.0, 0.0, radius, radius].into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        }));

    let mut container =
        widget::container(widget::column::with_children([body.into(), footer.into()]))
            .width(width.unwrap_or(Length::Fixed(570.0)));
    if let Some(height) = height {
        container = container.height(height);
    }
    if let Some(max_width) = max_width {
        container = container.max_width(max_width);
    }
    if let Some(max_height) = max_height {
        container = container.max_height(max_height);
    }
    Element::from(container)
}
