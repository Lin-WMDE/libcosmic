// Copyright 2023 System76 <info@system76.com>
// SPDX-License-Identifier: MPL-2.0

use crate::Theme;
use crate::widget::dropdown;
use iced::{Background, Color};

impl dropdown::menu::StyleSheet for Theme {
    type Style = ();

    fn appearance(&self, _style: &Self::Style) -> dropdown::menu::Appearance {
        let cosmic = self.cosmic();

        // WMDE: the list is a menu (the menu standard of the stack): the colors of a menu
        // item, a square frame of `menu::RADIUS`, the check mark in the accent color.
        let component = &cosmic.background(self.transparent).component;

        dropdown::menu::Appearance {
            text_color: component.on.into(),
            background: Background::Color(component.base.into()),
            border_width: 0.0,
            border_radius: crate::widget::menu::RADIUS.into(),
            border_color: Color::TRANSPARENT,

            hovered_text_color: component.on.into(),
            hovered_background: Background::Color(component.hover.into()),

            selected_text_color: cosmic.accent_text_color().into(),
            selected_background: Background::Color(Color::TRANSPARENT),

            description_color: component.on_disabled.into(),
        }
    }
}
