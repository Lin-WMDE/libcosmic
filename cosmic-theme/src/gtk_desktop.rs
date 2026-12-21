//! WMDE: what the desktop hands to GTK programs besides colours - the GTK theme's name, the
//! interface font and the title bar buttons. The settings daemon writes them to GSettings for
//! Wayland programs and the compositor to XSETTINGS for X11 ones; both take them from here,
//! so that the two can never disagree.

use std::path::PathBuf;

/// GTK themes in order of preference, as (light, dark): the WMDE GTK theme, then adw-gtk3.
pub const GTK_THEMES: [(&str, &str); 2] = [("WMDE", "WMDE-dark"), ("adw-gtk3", "adw-gtk3-dark")];

/// The size of the GTK and Qt fonts: the stack's interface text, 12 px, which is 9 pt at 96 DPI
/// (`body` and `monotext` in `libcosmic/src/widget/text.rs`). The theme carries a family and
/// no size.
pub const GTK_FONT_SIZE_PT: &str = "9";

/// The first preferred GTK theme that GTK 3 can load from one of `dirs`.
#[must_use]
pub fn installed_gtk_theme(is_dark: bool, dirs: &[PathBuf]) -> Option<&'static str> {
    GTK_THEMES
        .into_iter()
        .map(|(light, dark)| if is_dark { dark } else { light })
        .find(|name| {
            dirs.iter()
                .any(|dir| dir.join(name).join("gtk-3.0/gtk.css").is_file())
        })
}

/// Where GTK looks for themes: `$XDG_DATA_HOME/themes`, `~/.themes`, `$XDG_DATA_DIRS/themes`.
#[must_use]
pub fn gtk_theme_dirs() -> Vec<PathBuf> {
    let data_dirs = std::env::var_os("XDG_DATA_DIRS")
        .filter(|dirs| !dirs.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());

    dirs::data_dir()
        .map(|dir| dir.join("themes"))
        .into_iter()
        .chain(dirs::home_dir().map(|home| home.join(".themes")))
        .chain(
            std::env::split_paths(&data_dirs)
                .filter(|dir| dir.is_absolute())
                .map(|dir| dir.join("themes")),
        )
        .collect()
}

/// A GTK font description of `family` at the stack's interface size.
#[must_use]
pub fn gtk_font_name(family: &str) -> String {
    format!("{family} {GTK_FONT_SIZE_PT}")
}

/// The same font as `qt5ct.conf` and `qt6ct.conf` hold it. The quotes are part of the value:
/// without them the comma makes a list of it, and Qt reads no font.
#[must_use]
pub fn qt_font_name(family: &str) -> String {
    format!("\"{family},{GTK_FONT_SIZE_PT}\"")
}

/// The title bar buttons, as GTK's `button-layout` and `Gtk/DecorationLayout` write them.
#[must_use]
pub fn gtk_button_layout(show_maximize: bool, show_minimize: bool) -> &'static str {
    match (show_maximize, show_minimize) {
        (true, true) => ":minimize,maximize,close",
        (true, false) => ":maximize,close",
        (false, true) => ":minimize,close",
        (false, false) => ":close",
    }
}

#[cfg(test)]
mod tests {
    use super::{gtk_button_layout, gtk_font_name, installed_gtk_theme};
    use std::path::{Path, PathBuf};

    fn theme_dir(root: &Path, place: &str, name: &str, loadable: bool) -> PathBuf {
        let dir = root.join(place);
        let theme = dir.join(name);
        std::fs::create_dir_all(&theme).unwrap();
        if loadable {
            std::fs::create_dir_all(theme.join("gtk-3.0")).unwrap();
            std::fs::write(theme.join("gtk-3.0/gtk.css"), "").unwrap();
        }
        dir
    }

    #[test]
    fn the_wmde_gtk_theme_wins_wherever_it_lies() {
        let root = std::env::temp_dir().join(format!("wmde-gtk-theme-{}", std::process::id()));
        let system = theme_dir(&root, "share", "adw-gtk3", true);
        theme_dir(&root, "share", "adw-gtk3-dark", true);
        // A bare directory without gtk-3.0 is not a theme GTK can load.
        let user = theme_dir(&root, "local", "WMDE-dark", false);
        theme_dir(&root, "local", "WMDE", true);
        let dirs = [system, user];

        assert_eq!(installed_gtk_theme(false, &dirs), Some("WMDE"));
        assert_eq!(installed_gtk_theme(true, &dirs), Some("adw-gtk3-dark"));
        assert_eq!(installed_gtk_theme(true, &dirs[1..]), None);
        assert_eq!(installed_gtk_theme(false, &[]), None);

        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_font_and_the_buttons_are_written_as_gtk_reads_them() {
        assert_eq!(gtk_font_name("Noto Sans"), "Noto Sans 9");
        assert_eq!(gtk_button_layout(true, true), ":minimize,maximize,close");
        assert_eq!(gtk_button_layout(false, false), ":close");
    }
}
