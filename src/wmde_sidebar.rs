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
//!
//! The rows take drops the same way in every host: [`drop_row`] for a row that takes a drop as
//! a whole, [`drop_bookmark`] for a bookmark, whose edges also take new bookmarks. The host keeps
//! the meaning - its drop target type, its data type, its messages ([`DropMessages`]) and the
//! target the drag is over; this module draws the zones, the highlight and the insertion line.

use std::rc::Rc;

use crate::iced::clipboard::dnd::DndAction;
use crate::iced::clipboard::mime::AllowedMimeTypes;
use crate::iced::{Alignment, Length};
use crate::widget::{self, DndDestination, icon};
use crate::{Element, cosmic_theme, theme};

/// The width of the sidebar column in every host, in logical pixels.
pub const WIDTH: f32 = 208.0;

/// The padding of the column a host lays the sidebar rows in. Every host takes it from here, so
/// that the column's insets and the rows' own change together, in one place.
///
/// Only vertical: the rows reach from the window's edge to the rule, so that a selected or
/// hovered row is a full-width band, and keep their text in place with an inset of their own
/// (`row_inset`).
pub fn column_padding() -> crate::iced::Padding {
    let cosmic_theme::Spacing { space_xxxs, .. } = theme::spacing();
    [space_xxxs, 0].into()
}

/// The horizontal inset a row adds to its own padding where the column used to keep it.
fn row_inset() -> u16 {
    theme::spacing().space_xxs
}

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
        .padding([
            space_xs,
            space_xxs + row_inset(),
            space_xxxs,
            space_xxs + row_inset(),
        ])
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
    .padding([space_xxxs, space_xs + row_inset()])
    .class(if selected {
        selected_style()
    } else {
        theme::Button::ListItem([0.0; 4])
    })
    .width(Length::Fill);

    match on_middle {
        Some(msg) => widget::mouse_area(button).on_middle_press(msg).into(),
        None => button.into(),
    }
}

/// A row of two lines: a 24 px icon, the name and under it a caption, both ellipsized. QVirt
/// lists a machine this way, its state and system under its name.
pub fn entry_with_detail<M: Clone + 'static>(
    icon_handle: icon::Handle,
    name: String,
    detail: String,
    selected: bool,
    on_press: M,
) -> Element<'static, M> {
    use crate::iced::advanced::text::{Ellipsize, EllipsizeHeightLimit, Wrapping};
    let cosmic_theme::Spacing { space_xxs, space_xs, .. } = theme::spacing();
    let detail = widget::text::caption(detail)
        .wrapping(Wrapping::None)
        .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
        .width(Length::Fill);
    widget::button::custom(
        widget::row::with_children(vec![
            icon::icon(icon_handle).size(24).into(),
            widget::column::with_children(vec![label(name).into(), detail.into()])
                .width(Length::Fill)
                .into(),
        ])
        .spacing(space_xs)
        .align_y(Alignment::Center),
    )
    .on_press(on_press)
    .padding([space_xxs, space_xs + row_inset()])
    .class(if selected {
        selected_style()
    } else {
        theme::Button::ListItem([0.0; 4])
    })
    .width(Length::Fill)
    .into()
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
        .padding([space_xxxs, space_xs + row_inset()])
        .class(if selected {
            selected_style()
        } else {
            theme::Button::ListItem([0.0; 4])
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
        // The eject button keeps the inset at the right edge that the row keeps inside.
        .padding([0, row_inset(), 0, 0])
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

/// The messages a host's sidebar sends while something is dragged over its rows. Built once per
/// frame and shared by every drop zone of the sidebar.
///
/// `K` is the host's drop target: which row, and for a bookmark row whether the drop goes into its
/// folder or makes a new bookmark beside it. `T` is the dropped data, `M` the host's message.
pub struct DropMessages<K, T, M> {
    on_drop: Rc<dyn Fn(K, Option<T>, DndAction) -> M>,
    on_enter: Rc<dyn Fn(K) -> M>,
    on_leave: Rc<dyn Fn(K) -> M>,
}

impl<K, T, M> DropMessages<K, T, M> {
    /// `on_drop` gets the target, the data (`None` when it could not be read) and the action the
    /// drag settled on. `on_enter` and `on_leave` frame the time a drag spends over a target; the
    /// host keeps the target it was given last as the one under the drag.
    pub fn new(
        on_drop: impl Fn(K, Option<T>, DndAction) -> M + 'static,
        on_enter: impl Fn(K) -> M + 'static,
        on_leave: impl Fn(K) -> M + 'static,
    ) -> Self {
        Self {
            on_drop: Rc::new(on_drop),
            on_enter: Rc::new(on_enter),
            on_leave: Rc::new(on_leave),
        }
    }
}

/// A row that takes a drop as a whole - in the file manager the trash, a drive, a share. It is
/// highlighted while `hovered` is its `target`.
pub fn drop_row<K, T, M>(
    row: Element<'static, M>,
    target: K,
    hovered: Option<&K>,
    messages: &DropMessages<K, T, M>,
) -> Element<'static, M>
where
    K: Clone + PartialEq + 'static,
    T: AllowedMimeTypes + 'static,
    M: 'static,
{
    let lit = hovered == Some(&target);
    drop_zone(drop_highlight(row, lit), target, false, messages)
}

/// A bookmark row. Transparent drop bands lie over it: a quarter of its height on top (`before`,
/// a new bookmark in front of this one), half in the middle (`into`, the folder itself - `None`
/// for a bookmark that takes no drop, such as a bookmarked file) and a quarter at the bottom
/// (`after`). The bands take no mouse interaction, so clicks still reach the row underneath.
/// Nemo's sidebar, the reference for this one, works the same way.
///
/// The bottom band of a row and the top band of the next one are the same place, so the host
/// passes the same target for both. The line of an insertion is drawn on the top edge of the row
/// after it; only the `last` row draws one on its bottom edge. The insertion bands accept copying
/// only: a new bookmark copies nothing, and a source that took the drop for a move could delete
/// its original.
pub fn drop_bookmark<K, T, M>(
    row: Element<'static, M>,
    into: Option<K>,
    before: K,
    after: K,
    last: bool,
    hovered: Option<&K>,
    messages: &DropMessages<K, T, M>,
) -> Element<'static, M>
where
    K: Clone + PartialEq + 'static,
    T: AllowedMimeTypes + 'static,
    M: 'static,
{
    let band = |portion: u16| {
        widget::Space::new()
            .width(Length::Fill)
            .height(Length::FillPortion(portion))
    };
    let lit = into.is_some() && hovered == into.as_ref();
    let line = if hovered == Some(&before) {
        Some(true)
    } else if last && hovered == Some(&after) {
        Some(false)
    } else {
        None
    };
    let middle = match into {
        Some(target) => drop_zone(band(2), target, false, messages),
        None => band(2).into(),
    };
    let mut layers = vec![
        drop_highlight(row, lit),
        widget::column::with_children(vec![
            drop_zone(band(1), before, true, messages),
            middle,
            drop_zone(band(1), after, true, messages),
        ])
        .height(Length::Fill)
        .into(),
    ];
    // The line is the last layer of the stack: the band layers keep their places in the widget
    // tree when it comes and goes, so the drop zones do not lose their state mid-drag.
    if let Some(at_top) = line {
        layers.push(insertion_line(at_top));
    }
    crate::iced::widget::Stack::with_children(layers)
        .width(Length::Fill)
        .into()
}

/// One drop zone: the host's data type, its messages for this target, and copying only where the
/// drop makes a new bookmark.
fn drop_zone<K, T, M>(
    content: impl Into<Element<'static, M>>,
    target: K,
    copy_only: bool,
    messages: &DropMessages<K, T, M>,
) -> Element<'static, M>
where
    K: Clone + 'static,
    T: AllowedMimeTypes + 'static,
    M: 'static,
{
    let on_drop = messages.on_drop.clone();
    let on_enter = messages.on_enter.clone();
    let on_leave = messages.on_leave.clone();
    let enter = target.clone();
    let leave = target.clone();
    let mut zone = DndDestination::for_data::<T>(content, move |data, action| {
        on_drop(target.clone(), data, action)
    })
    .on_enter(move |_, _, _| on_enter(enter.clone()))
    .on_leave(move || on_leave(leave.clone()));
    if copy_only {
        zone = zone
            .action(DndAction::Copy)
            .preferred_action(DndAction::Copy);
    }
    zone.into()
}

/// The look of a row under a drag aimed at its folder - that of a folder in a file list under one,
/// square like every sidebar row. It is a layer over the row, not a background under it:
/// the selected row paints an opaque background that would hide it, and the row a drag rests on
/// turns selected when the host opens its folder on hover. The layer stays when it is idle, so
/// the widget tree keeps its shape between frames.
fn drop_highlight<M: 'static>(content: Element<'static, M>, lit: bool) -> Element<'static, M> {
    let mut layer = widget::container(widget::Space::new())
        .width(Length::Fill)
        .height(Length::Fill);
    if lit {
        layer = layer.class(theme::Container::custom(|theme| {
            let accent = theme.cosmic().accent_color();
            let mut fill = accent;
            fill.alpha = 0.2;
            widget::container::Style {
                background: Some(crate::iced::Background::Color(fill.into())),
                border: crate::iced::Border {
                    color: accent.into(),
                    width: 1.0,
                    radius: [0.0; 4].into(),
                },
                ..Default::default()
            }
        }));
    }
    crate::iced::widget::Stack::with_children([content, layer.into()])
        .width(Length::Fill)
        .into()
}

/// The 2 px accent line along the edge of a bookmark where a dropped path would be inserted.
fn insertion_line<M: 'static>(at_top: bool) -> Element<'static, M> {
    let rule: Element<'static, M> = widget::container(widget::Space::new())
        .width(Length::Fill)
        .height(Length::Fixed(2.0))
        .class(theme::Container::custom(|theme| widget::container::Style {
            background: Some(crate::iced::Background::Color(
                theme.cosmic().accent_color().into(),
            )),
            snap: true,
            ..Default::default()
        }))
        .into();
    let rest: Element<'static, M> = widget::Space::new()
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
    let edge = if at_top {
        vec![rule, rest]
    } else {
        vec![rest, rule]
    };
    widget::column::with_children(edge)
        .height(Length::Fill)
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
    appearance.border_radius = [0.0_f32; 4].into();
    appearance
}
