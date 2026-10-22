//! WMDE: the look the stack ships, kept in the theme derivation itself.
//!
//! Everything that rebuilds a theme goes through [`ThemeBuilder::build`]: the palette baker
//! (`tools/wmde-theme-gen`), Settings on an accent, background, text or mode change, its reset
//! and import, the high contrast switch in Settings, in the accessibility applet and in the
//! settings daemon, and the built-in fallback themes. Values set on a built theme from outside
//! are lost on the first of those, so what WMDE adds to the derivation lives here.
//!
//! [`ThemeBuilder::build`]: super::ThemeBuilder::build

use super::Theme;
use palette::{Srgb, Srgba};

const fn rgb8(r: u8, g: u8, b: u8) -> Srgba {
    Srgba::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
}

/// The dark window background: what an opaque Windows 11 window settles on.
pub const DARK_BG: Srgba = rgb8(0x20, 0x20, 0x20);
/// The layer one step above the dark window background, as a Windows 11 card measures.
pub const DARK_PRIMARY_CONTAINER: Srgba = rgb8(0x2C, 0x2C, 0x2C);
/// The light window background (Windows 10 white). Its containers stay derived.
pub const LIGHT_BG: Srgba = rgb8(0xFF, 0xFF, 0xFF);

/// The window background and the primary container a builder starts from.
pub(crate) fn surfaces(is_dark: bool) -> (Option<Srgba>, Option<Srgba>) {
    if is_dark {
        (Some(DARK_BG), Some(DARK_PRIMARY_CONTAINER))
    } else {
        (Some(LIGHT_BG), None)
    }
}

/// What [`ThemeBuilder::build`](super::ThemeBuilder::build) adds once the palette is derived.
pub(crate) fn finish(theme: &mut Theme) {
    list_hover(theme);
    if theme.is_dark && !theme.is_high_contrast && same_rgb(theme.bg_color(), DARK_BG) {
        win11_dark_layer(theme);
    }
}

fn same_rgb(a: Srgba, b: Srgba) -> bool {
    let a: Srgb<u8> = a.color.into_format();
    let b: Srgb<u8> = b.color.into_format();
    a == b
}

fn with_alpha(c: Srgba, alpha: f32) -> Srgba {
    Srgba { alpha, ..c }
}

/// Replace the colour of `old` but keep the alpha the derivation gave it.
fn recolor(old: Srgba, r: u8, g: u8, b: u8) -> Srgba {
    with_alpha(rgb8(r, g, b), old.alpha)
}

/// Give list rows a hover fill.
///
/// The derivation builds `list_button` with a fully transparent `hovered`, so every
/// `Button::ListItem` in the stack - the Files sidebar, the clickable rows inside settings
/// cards - stays completely unchanged under the cursor while its `pressed` state does paint.
/// The fill written here is the one `text_button` already carries, which is what the panel
/// applets, the start menu and the dock hover with, so a list row highlights exactly like every
/// other row in WMDE.
fn list_hover(theme: &mut Theme) {
    theme.list_button.hover = theme.text_button.hover;
}

/// Overwrite the values of the window layer that the derivation computes from the background
/// colour but Windows 11 does not derive the same way. Every number here was measured with PIL
/// off `ref/w11/*.png`, not eyeballed, and holds for the measured background only: a dark
/// theme on [`DARK_BG`], not high contrast. Any other background keeps the derivation.
///
/// | Element | Win11 | derivation over #202020 |
/// |---|---|---|
/// | window border, rules | #363638 / #3A3A3A | #484848 / #404040 |
/// | card, text field | #2C2C2C | #343434 |
/// | primary text | #FFFFFF | #EEEEEE |
///
/// `component.on` stops at #DEDEDE rather than the #FFFFFF Windows paints list rows with,
/// because the same colour is the dim tone: inactive tabs and the unfocused title bar are
/// derived from it, and at pure white they stop reading as inactive. #DEDEDE is what a Win11
/// column header measures.
///
/// Both the opaque and the transparent copy of the window layer are written. The theme ships
/// flat, so only the opaque one is read today, but leaving the pair inconsistent would make
/// enabling blur silently restore the derived palette. Alphas are carried over rather than
/// overwritten: they are what the transparent copy exists for.
fn win11_dark_layer(theme: &mut Theme) {
    for transparent in [false, true] {
        let bg = theme.background_mut(transparent);
        // The two dividers are the exception to the alpha rule above: the derivation stores
        // them as the text colour at 20%, so carrying that alpha over would multiply the
        // measured value into near-invisibility. Windows draws both as flat lines, and both are
        // measured as rendered, so they are written opaque.
        bg.divider = rgb8(0x36, 0x36, 0x38);
        bg.on = recolor(bg.on, 0xFF, 0xFF, 0xFF);

        let c = &mut bg.component;
        c.base = recolor(c.base, 0x2C, 0x2C, 0x2C);
        c.hover = recolor(c.hover, 0x32, 0x32, 0x32);
        // Deviation from Windows, same one the caption buttons already make: Windows darkens a
        // pressed control (#272727), we lighten it, so the click reads as a click in a toolkit
        // where every other pressed state lightens.
        c.pressed = recolor(c.pressed, 0x38, 0x38, 0x38);
        c.selected = c.hover;
        c.divider = rgb8(0x3A, 0x3A, 0x3A);
        c.on = recolor(c.on, 0xDE, 0xDE, 0xDE);
        // Same alphas the derivation uses for the two disabled variants.
        c.disabled = with_alpha(c.base, 0.5);
        c.on_disabled = with_alpha(c.on, 0.65);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CosmicPalette, ThemeBuilder};

    fn hex(c: Srgba) -> (u8, u8, u8) {
        let c: Srgb<u8> = c.color.into_format();
        (c.red, c.green, c.blue)
    }

    fn accent() -> Srgb {
        Srgb::new(0x00 as f32 / 255., 0x78 as f32 / 255., 0xD7 as f32 / 255.)
    }

    fn assert_win11(t: &Theme) {
        let bg = t.background(false);
        assert_eq!(hex(bg.base), (0x20, 0x20, 0x20));
        assert_eq!(hex(bg.divider), (0x36, 0x36, 0x38));
        assert_eq!(hex(bg.on), (0xFF, 0xFF, 0xFF));
        assert_eq!(hex(bg.component.base), (0x2C, 0x2C, 0x2C));
        assert_eq!(hex(bg.component.hover), (0x32, 0x32, 0x32));
        assert_eq!(hex(bg.component.pressed), (0x38, 0x38, 0x38));
        assert_eq!(bg.component.selected, bg.component.hover);
        assert_eq!(hex(bg.component.divider), (0x3A, 0x3A, 0x3A));
        assert_eq!(hex(bg.component.on), (0xDE, 0xDE, 0xDE));
    }

    #[test]
    fn builders_start_from_the_wmde_surfaces() {
        for b in [
            ThemeBuilder::default(),
            ThemeBuilder::dark(),
            ThemeBuilder::dark_high_contrast(),
        ] {
            assert_eq!(b.bg_color, Some(DARK_BG));
            assert_eq!(b.primary_container_bg, Some(DARK_PRIMARY_CONTAINER));
        }
        for b in [ThemeBuilder::light(), ThemeBuilder::light_high_contrast()] {
            assert_eq!(b.bg_color, Some(LIGHT_BG));
            assert_eq!(b.primary_container_bg, None);
        }
    }

    #[test]
    fn the_dark_theme_carries_the_win11_measurements_whatever_the_accent() {
        assert_win11(&ThemeBuilder::dark().accent(accent()).build());
        assert_win11(&ThemeBuilder::dark().build());
        let green = Srgb::new(0x92 as f32 / 255., 0xCF as f32 / 255., 0x9C as f32 / 255.);
        assert_win11(&ThemeBuilder::dark().accent(green).build());
        // The built-in fallback too, which reset and missing keys land on.
        assert_win11(&Theme::dark_default());
    }

    #[test]
    fn another_background_or_high_contrast_keeps_the_derivation() {
        let t = ThemeBuilder::dark()
            .bg_color(rgb8(0x30, 0x30, 0x30))
            .build();
        assert_ne!(hex(t.background(false).divider), (0x36, 0x36, 0x38));
        let hc = ThemeBuilder::dark_high_contrast().build();
        assert_ne!(hex(hc.background(false).divider), (0x36, 0x36, 0x38));
        assert_ne!(hex(hc.background(false).component.base), (0x2C, 0x2C, 0x2C));
    }

    #[test]
    fn list_rows_hover_like_text_buttons_in_every_theme() {
        for t in [
            ThemeBuilder::dark().build(),
            ThemeBuilder::light().build(),
            ThemeBuilder::dark_high_contrast().build(),
            CosmicPalette::Light(ThemeBuilder::light().palette.inner()).into(),
        ] {
            assert_eq!(t.list_button.hover, t.text_button.hover);
        }
        let light = ThemeBuilder::light().build();
        assert_eq!(hex(light.background(false).base), (0xFF, 0xFF, 0xFF));
        assert_ne!(hex(light.background(false).divider), (0x36, 0x36, 0x38));
    }
}
