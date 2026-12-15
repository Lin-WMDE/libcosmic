// Copyright 2026 WMDE
// SPDX-License-Identifier: MPL-2.0

//! WMDE: the grouped sidebar of the stack, drawn the same in every window that has one - the
//! file manager, its file-chooser dialog and QVirt.
//!
//! The layout follows ref/files-sidebar.png (Nemo): bold group headers instead of divider
//! lines, full-colour icons, and one row per entry. The widgets are generic over the host
//! application's message type and take the messages they should emit as parameters, because
//! each caller wires the same rows to its own actions (a host without tabs has no
//! middle-click, and each ejects through its own message).

use crate::iced::{Alignment, Length};
use crate::widget::{self, icon};
use crate::{Element, cosmic_theme, theme};

/// Look up a sidebar icon by name.
///
/// `prefer_svg` is what makes this different from a plain `icon::from_name`, and it is load
/// bearing: the lookup sorts scalable directories ahead of every fixed-size one BEFORE it
/// compares sizes (cosmic-freedesktop-icons, `closest_match_size`), so it decides between
/// Qogir's two drawing styles. `scalable/` is the full-colour art; `16/` is a mono outline in
/// the theme's ink. Without it the rows of one list mix colour icons with grey outlines.
pub fn named(name: &'static str) -> icon::Handle {
    icon::from_name(name).prefer_svg(true).size(16).handle()
}

/// A group header - bold, no icon, and indented less than the entries below it, so it reads
/// as the separator between groups (there are no divider lines in this sidebar).
///
/// The first group goes without a header: it opens the sidebar, so there is nothing above it
/// to separate it from.
pub fn header<M: 'static>(name: String) -> Element<'static, M> {
    let cosmic_theme::Spacing {
        space_xxxs,
        space_xxs,
        space_xs,
        ..
    } = theme::spacing();
    widget::container(widget::text::heading(name))
        // The gap that separates the groups rides above the header.
        .padding([space_xs, space_xxs, space_xxxs, space_xxs])
        .into()
}

/// Labels are ellipsized rather than wrapped - a long share name ("/ on johndoe...") must not
/// push a sidebar row onto a second line.
fn label(name: String) -> widget::Text<'static, crate::Theme, crate::Renderer> {
    use crate::iced::advanced::text::{Ellipsize, EllipsizeHeightLimit, Wrapping};
    widget::text(name)
        .wrapping(Wrapping::None)
        .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
        // Fill, so the paragraph is laid out against the sidebar width and actually reaches
        // the ellipsize limit instead of measuring its own (unbounded) intrinsic width.
        .width(Length::Fill)
}

/// One row (icon + label). `on_middle` opens the target in a background tab where the host
/// has tabs; pass `None` where it does not.
pub fn entry<M: Clone + 'static>(
    icon_handle: icon::Handle,
    name: String,
    selected: bool,
    on_press: M,
    on_middle: Option<M>,
) -> Element<'static, M> {
    entry_with_end(icon_handle, name, selected, on_press, on_middle, None)
}

/// [`entry`] with an optional 16 px status icon at the end of the row, after the ellipsized
/// label (QVirt marks a running machine this way).
pub fn entry_with_end<M: Clone + 'static>(
    icon_handle: icon::Handle,
    name: String,
    selected: bool,
    on_press: M,
    on_middle: Option<M>,
    end: Option<icon::Handle>,
) -> Element<'static, M> {
    let cosmic_theme::Spacing {
        space_xxxs,
        space_xxs,
        space_xs,
        ..
    } = theme::spacing();
    let mut children: Vec<Element<'static, M>> =
        vec![icon::icon(icon_handle).size(16).into(), label(name).into()];
    if let Some(end) = end {
        children.push(icon::icon(end).size(16).into());
    }
    let button = widget::button::custom(
        widget::row::with_children(children)
            .spacing(space_xxs)
            .align_y(Alignment::Center),
    )
    .on_press(on_press)
    .padding([space_xxxs, space_xs])
    .class(if selected {
        selected_style()
    } else {
        theme::Button::ListItem([2.0; 4])
    })
    .width(Length::Fill);

    match on_middle {
        Some(msg) => widget::mouse_area(button).on_middle_press(msg).into(),
        None => button.into(),
    }
}

/// A drive row - label plus an optional thin disk-usage bar, all inside ONE clickable button
/// (the bar is part of the item; no separate "free" caption). `on_eject` adds the eject button
/// to the right of it: the message it sends and its tooltip, which the host translates.
pub fn drive<M: Clone + 'static>(
    icon_handle: icon::Handle,
    name: String,
    selected: bool,
    fraction: Option<f32>,
    on_press: M,
    on_middle: Option<M>,
    on_eject: Option<(M, String)>,
) -> Element<'static, M> {
    let cosmic_theme::Spacing {
        space_xxxs,
        space_xxs,
        space_xs,
        ..
    } = theme::spacing();
    let row = widget::row::with_children(vec![
        icon::icon(icon_handle).size(16).into(),
        label(name).into(),
    ])
    .spacing(space_xxs)
    .align_y(Alignment::Center);
    let content: Element<'static, M> = match fraction {
        Some(f) => widget::column::with_children(vec![
            row.into(),
            // thinner than the default 4px girth via a fixed-height wrapper
            widget::container(widget::progress_bar::determinate_linear(f).width(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fixed(3.0))
                .into(),
        ])
        .spacing(space_xxxs)
        .into(),
        None => row.into(),
    };
    let button = widget::button::custom(content)
        .on_press(on_press)
        .padding([space_xxxs, space_xs])
        .class(if selected {
            selected_style()
        } else {
            theme::Button::ListItem([2.0; 4])
        })
        .width(Length::Fill);
    let nav: Element<'static, M> = match on_middle {
        Some(msg) => widget::mouse_area(button).on_middle_press(msg).into(),
        None => button.into(),
    };

    match on_eject {
        Some((msg, tooltip)) => widget::row::with_children(vec![
            nav,
            // The eject glyph is the only unlabelled control in the sidebar, and what it
            // does - unmount the drive - is worth spelling out. The drives group sits in the
            // lower half of the list, so the hint opens upwards.
            widget::tooltip(
                widget::button::custom(widget::icon::from_name("media-eject-symbolic").size(16))
                    .on_press(msg)
                    .padding(space_xxs)
                    .class(theme::Button::Icon),
                widget::text::body(tooltip),
                widget::tooltip::Position::Top,
            )
            .into(),
        ])
        .align_y(Alignment::Center)
        .into(),
        None => nav,
    }
}

/// The 1 px vertical rule between the sidebar and the content next to it, in the divider
/// colour of the background layer.
pub fn rule<M: 'static>() -> Element<'static, M> {
    widget::container(widget::space::vertical())
        .width(Length::Fixed(1.0))
        .height(Length::Fill)
        .class(theme::Container::custom(|theme| widget::container::Style {
            background: Some(crate::iced::Background::Color(crate::iced::Color::from(
                theme.cosmic().background(false).divider,
            ))),
            // A 1 px rule has to land on one pixel column. Unsnapped it smears across two at
            // half intensity: iced only rounds a fill to the grid when snap is set, and the
            // default leaves it off.
            snap: true,
            ..Default::default()
        }))
        .into()
}

/// Neutral selection appearance for sidebar rows - gray background (matches ListItem's
/// selected background) but text and icon keep the neutral ink instead of the accent tint, so
/// the selected row reads as Win11-style (no blue icon). Every state maps to the same
/// appearance, so hovering the current row does not flicker it back to the unselected look.
pub fn selected_style() -> theme::Button {
    theme::Button::Custom {
        active: Box::new(|_focused, theme| selected_appearance(theme)),
        disabled: Box::new(selected_appearance),
        hovered: Box::new(|_focused, theme| selected_appearance(theme)),
        pressed: Box::new(|_focused, theme| selected_appearance(theme)),
    }
}

fn selected_appearance(theme: &crate::Theme) -> widget::button::Style {
    let cosmic = theme.cosmic();
    let mut appearance = widget::button::Style::new();
    appearance.background =
        Some(crate::iced::Color::from(cosmic.primary(false).component.hover).into());
    appearance.text_color = Some(crate::iced::Color::from(cosmic.on_bg_color()));
    appearance.icon_color = Some(crate::iced::Color::from(cosmic.on_bg_color()));
    appearance.border_radius = [2.0_f32; 4].into();
    appearance
}
