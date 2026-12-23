// Copyright 2023 System76 <info@system76.com>
// SPDX-License-Identifier: MPL-2.0

use std::collections::HashMap;

use crate::widget::nav_bar;
use cosmic_config::CosmicConfigEntry;
use cosmic_theme::ThemeMode;
use enumflags2::{self, BitFlags, bitflags};
use iced::{Limits, Size, window};
use iced_core::window::Id;
use slotmap::Key;

use crate::Theme;

/// Status of the nav bar and its panels.
#[derive(Clone)]
pub struct NavBar {
    active: bool,
    context_id: crate::widget::nav_bar::Id,
    toggled: bool,
    toggled_condensed: bool,
}

/// WMDE: replaced by [`WindowType`](crate::app::WindowType).
#[deprecated(note = "give the main window a type: app::Settings::window_type")]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TitleBar {
    /// Tabs and every button.
    Tabs,
    /// A title and a close button.
    Dialog,
    /// Whatever the window type has.
    #[default]
    Normal,
}

/// COSMIC-specific settings for windows.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone)]
pub struct Window {
    /// Label to display as header bar title.
    pub header_title: String,
    /// WMDE: the type of the main window, which alone decides the window buttons:
    /// `show_close`, `show_maximize` and `show_minimize` are kept for upstream code but no
    /// longer read. Taken from [`Settings`](crate::app::Settings::window_type); an application
    /// that opens its main window itself sets it here.
    #[cfg(feature = "winit")]
    pub window_type: crate::app::WindowType,
    /// WMDE: replaced by the type of the window.
    #[deprecated(note = "give the main window a type: app::Settings::window_type")]
    #[allow(deprecated)]
    pub title_bar: TitleBar,
    pub use_template: bool,
    pub content_container: bool,
    pub context_is_overlay: bool,
    pub sharp_corners: bool,
    pub show_context: bool,
    pub show_headerbar: bool,
    pub show_window_menu: bool,
    pub show_close: bool,
    pub show_maximize: bool,
    pub show_minimize: bool,
    pub is_maximized: bool,
    /// WMDE: `is_maximized` is set for a fullscreen window too, and this tells the two apart.
    pub(crate) is_fullscreen: bool,
    pub border_padding: Option<u16>,
    /// WMDE: the nav bar starts at the window's left edge, without the border padding, for a
    /// sidebar whose rows reach that edge themselves (`wmde_sidebar`). Off by default: a nav
    /// bar that is a panel of its own, such as a strip of thumbnails, keeps its inset.
    pub nav_bar_flush: bool,
    height: f32,
    width: f32,
}

#[cfg(feature = "winit")]
impl Window {
    /// WMDE: the type of the main window, an old `title_bar` in the application included.
    #[allow(deprecated)]
    pub(crate) fn effective_type(&self) -> crate::app::WindowType {
        use crate::app::{Template, WindowType};

        let size = self.window_type.size();
        match self.title_bar {
            TitleBar::Tabs => WindowType::tabs(size, size),
            TitleBar::Dialog => Template::Progress { size }.into(),
            TitleBar::Normal => self.window_type,
        }
    }
}

#[bitflags]
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Auto {
    /// Automatically apply effect to regular windows
    Window,
    /// Automatically apply effect to popups
    Popup,
    /// Automatically apply effect to system interface elements (layer shell surfaces)
    System,
}

/// COSMIC-specific application settings
#[derive(Clone)]
pub struct Core {
    /// Enables debug features in cosmic/iced.
    pub debug: bool,

    /// Whether the window is too small for the nav bar + main content.
    is_condensed: bool,

    /// Enables built in keyboard navigation
    pub(super) keyboard_nav: bool,

    /// Current status of the nav bar panel.
    nav_bar: NavBar,

    /// Scaling factor used by the application
    scale_factor: f32,

    /// Window focus state
    pub(super) focused_window: Vec<window::Id>,

    pub(super) theme_sub_counter: u64,
    /// Last known system theme
    pub(super) system_theme: Theme,

    /// Configured theme mode
    pub(super) system_theme_mode: ThemeMode,

    pub(super) portal_is_high_contrast: Option<bool>,

    pub(super) title: HashMap<Id, String>,

    pub window: Window,

    #[cfg(feature = "applet")]
    pub applet: crate::applet::Context,

    #[cfg(feature = "single-instance")]
    pub(crate) single_instance: bool,

    #[cfg(all(feature = "dbus-config", target_os = "linux"))]
    pub(crate) settings_daemon:
        Option<cosmic_settings_daemon_zbus::CosmicSettingsDaemonProxy<'static>>,

    pub(crate) main_window: Option<window::Id>,

    /// Content of the About window managed by the framework.
    #[cfg(all(feature = "about", feature = "multi-window"))]
    pub(crate) about: Option<crate::widget::about::About>,

    /// Id of the About window managed by the framework, while it is open.
    #[cfg(all(feature = "about", feature = "multi-window"))]
    pub(crate) about_window: Option<window::Id>,

    /// WMDE: id of the window the framework shows [`crate::Application::dialog`] in, while it
    /// is open.
    #[cfg(all(wayland_platform, target_os = "linux"))]
    pub(crate) dialog_window: Option<window::Id>,

    pub(crate) exit_on_main_window_closed: bool,

    pub(crate) menu_bars: HashMap<crate::widget::Id, (Limits, Size)>,

    pub(crate) auto_blur: BitFlags<Auto>,

    /// WMDE: the compositor draws the backdrop under the main window; see [`Core::backdrop`].
    pub(crate) backdrop: bool,

    pub(crate) auto_corner_radius: BitFlags<Auto>,

    pub(crate) app_type: AppType,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppType {
    /// A regular application
    Window,
    /// A system application
    System,
    /// An applet
    Applet,
}

impl Default for Core {
    fn default() -> Self {
        Self {
            debug: false,
            is_condensed: false,
            keyboard_nav: true,
            nav_bar: NavBar {
                active: true,
                context_id: crate::widget::nav_bar::Id::null(),
                toggled: true,
                toggled_condensed: false,
            },
            scale_factor: 1.0,
            title: HashMap::new(),
            theme_sub_counter: 0,
            system_theme: crate::theme::active(),
            system_theme_mode: ThemeMode::config()
                .map(|c| {
                    ThemeMode::get_entry(&c).unwrap_or_else(|(errors, mode)| {
                        for why in errors.into_iter().filter(cosmic_config::Error::is_err) {
                            tracing::error!(?why, "ThemeMode config entry error");
                        }
                        mode
                    })
                })
                .unwrap_or_default(),
            window: Window {
                header_title: String::new(),
                #[cfg(feature = "winit")]
                window_type: crate::app::WindowType::default(),
                #[allow(deprecated)]
                title_bar: TitleBar::default(),
                use_template: true,
                content_container: true,
                context_is_overlay: true,
                sharp_corners: false,
                show_context: false,
                show_headerbar: true,
                show_close: true,
                show_maximize: true,
                show_minimize: true,
                show_window_menu: false,
                is_maximized: false,
                is_fullscreen: false,
                height: 0.,
                width: 0.,
                border_padding: None,
                nav_bar_flush: false,
            },
            focused_window: Vec::new(),
            #[cfg(feature = "applet")]
            applet: crate::applet::Context::default(),
            #[cfg(feature = "single-instance")]
            single_instance: false,
            #[cfg(all(feature = "dbus-config", target_os = "linux"))]
            settings_daemon: None,
            portal_is_high_contrast: None,
            main_window: None,
            #[cfg(all(feature = "about", feature = "multi-window"))]
            about: None,
            #[cfg(all(feature = "about", feature = "multi-window"))]
            about_window: None,
            #[cfg(all(wayland_platform, target_os = "linux"))]
            dialog_window: None,
            exit_on_main_window_closed: true,
            menu_bars: HashMap::new(),
            auto_blur: Auto::System | Auto::Popup | Auto::Window,
            backdrop: false,
            auto_corner_radius: Auto::System | Auto::Popup | Auto::Window,
            app_type: AppType::Window,
        }
    }
}

impl Core {
    /// Whether the window is too small for the nav bar + main content.
    #[must_use]
    #[inline]
    pub const fn is_condensed(&self) -> bool {
        self.is_condensed
    }

    /// The scaling factor used by the application.
    #[must_use]
    #[inline]
    pub const fn scale_factor(&self) -> f32 {
        self.scale_factor
    }

    /// Enable or disable keyboard navigation
    #[inline]
    pub const fn set_keyboard_nav(&mut self, enabled: bool) {
        self.keyboard_nav = enabled;
    }

    /// Enable or disable keyboard navigation
    #[must_use]
    #[inline]
    pub const fn keyboard_nav(&self) -> bool {
        self.keyboard_nav
    }

    /// Changes the scaling factor used by the application.
    #[cold]
    pub(crate) fn set_scale_factor(&mut self, factor: f32) {
        self.scale_factor = factor;
        self.is_condensed_update();
    }

    /// Set header bar title
    #[inline]
    pub fn set_header_title(&mut self, title: String) {
        self.window.header_title = title;
    }

    #[inline]
    /// Whether to show or hide the main window's content.
    pub(crate) fn show_content(&self) -> bool {
        !self.is_condensed || !self.nav_bar.toggled_condensed
    }

    #[allow(clippy::cast_precision_loss)]
    /// Call this whenever the scaling factor or window width has changed.
    fn is_condensed_update(&mut self) {
        // Nav bar (280px) + padding (8px) + content (360px)
        let mut breakpoint = 280.0 + 8.0 + 360.0;
        //TODO: the app may return None from the context_drawer function even if show_context is true
        if self.window.show_context && !self.window.context_is_overlay {
            // Context drawer min width (344px) + padding (8px)
            breakpoint += 344.0 + 8.0;
        };
        self.is_condensed = (breakpoint * self.scale_factor) > self.window.width;
        self.nav_bar_update();
    }

    #[inline]
    fn condensed_conflict(&self) -> bool {
        // There is a conflict if the view is condensed and both the nav bar and context drawer are open on the same layer
        self.is_condensed
            && self.nav_bar.toggled_condensed
            && self.window.show_context
            && !self.window.context_is_overlay
    }

    #[inline]
    pub(crate) fn context_width(&self, has_nav: bool) -> f32 {
        let window_width = self.window.width / self.scale_factor;

        // Content width (360px) + padding (8px)
        let mut reserved_width = 360.0 + 8.0;
        if has_nav {
            // Navbar width (280px) + padding (8px)
            reserved_width += 280.0 + 8.0;
        }

        #[allow(clippy::manual_clamp)]
        // This logic is to ensure the context drawer does not take up too much of the content's space
        // The minimum width is 344px and the maximum with is 480px
        // We want to keep the content at least 360px until going down to the minimum width
        (window_width - reserved_width).min(480.0).max(344.0)
    }

    #[cold]
    pub fn set_show_context(&mut self, show: bool) {
        self.window.show_context = show;
        self.is_condensed_update();
        // Ensure nav bar is closed if condensed view and context drawer is opened
        if self.condensed_conflict() {
            self.nav_bar.toggled_condensed = false;
            self.is_condensed_update();
        }
    }

    #[inline]
    pub fn main_window_is(&self, id: iced::window::Id) -> bool {
        self.main_window_id().is_some_and(|main_id| main_id == id)
    }

    /// Whether the nav panel is visible or not
    #[must_use]
    #[inline]
    pub const fn nav_bar_active(&self) -> bool {
        self.nav_bar.active
    }

    #[inline]
    pub fn nav_bar_toggle(&mut self) {
        self.nav_bar.toggled = !self.nav_bar.toggled;
        self.nav_bar_set_toggled_condensed(self.nav_bar.toggled);
    }

    #[inline]
    pub fn nav_bar_toggle_condensed(&mut self) {
        self.nav_bar_set_toggled_condensed(!self.nav_bar.toggled_condensed);
    }

    #[inline]
    pub(crate) const fn nav_bar_context(&self) -> nav_bar::Id {
        self.nav_bar.context_id
    }

    #[inline]
    pub(crate) fn nav_bar_set_context(&mut self, id: nav_bar::Id) {
        self.nav_bar.context_id = id;
    }

    #[inline]
    pub fn nav_bar_set_toggled(&mut self, toggled: bool) {
        self.nav_bar.toggled = toggled;
        self.nav_bar_set_toggled_condensed(self.nav_bar.toggled);
    }

    #[cold]
    pub(crate) fn nav_bar_set_toggled_condensed(&mut self, toggled: bool) {
        self.nav_bar.toggled_condensed = toggled;
        self.nav_bar_update();
        // Ensure context drawer is closed if condensed view and nav bar is opened
        if self.condensed_conflict() {
            self.window.show_context = false;
            self.is_condensed_update();
            // Sync nav bar state if the view is no longer condensed after closing the context drawer
            if !self.is_condensed {
                self.nav_bar.toggled = toggled;
                self.nav_bar_update();
            }
        }
    }

    #[inline]
    pub(crate) fn nav_bar_update(&mut self) {
        self.nav_bar.active = if self.is_condensed {
            self.nav_bar.toggled_condensed
        } else {
            self.nav_bar.toggled
        };
    }

    #[inline]
    /// Set the height of the main window.
    pub(crate) const fn set_window_height(&mut self, new_height: f32) {
        self.window.height = new_height;
    }

    #[inline]
    /// Set the width of the main window.
    pub(crate) fn set_window_width(&mut self, new_width: f32) {
        self.window.width = new_width;
        self.is_condensed_update();
    }

    /// WMDE: the size of the main window, as last reported.
    #[cfg(all(wayland_platform, target_os = "linux"))]
    #[inline]
    pub(crate) const fn window_size(&self) -> iced::Size {
        iced::Size::new(self.window.width, self.window.height)
    }

    #[inline]
    /// Get the current system theme
    pub const fn system_theme(&self) -> &Theme {
        &self.system_theme
    }

    #[inline]
    #[must_use]
    /// Get the current system theme mode
    pub const fn system_theme_mode(&self) -> ThemeMode {
        self.system_theme_mode
    }

    pub fn watch_config<
        T: CosmicConfigEntry + Send + Sync + Default + 'static + Clone + PartialEq,
    >(
        &self,
        config_id: &'static str,
    ) -> iced::Subscription<cosmic_config::Update<T>> {
        #[cfg(all(feature = "dbus-config", target_os = "linux"))]
        if let Some(settings_daemon) = self.settings_daemon.as_ref() {
            return cosmic_config::dbus::watcher_subscription(
                settings_daemon.clone(),
                config_id,
                false,
            );
        }
        cosmic_config::config_subscription(
            std::any::TypeId::of::<T>(),
            std::borrow::Cow::Borrowed(config_id),
            T::VERSION,
        )
    }

    pub fn watch_state<
        T: CosmicConfigEntry + Send + Sync + Default + 'static + Clone + PartialEq,
    >(
        &self,
        state_id: &'static str,
    ) -> iced::Subscription<cosmic_config::Update<T>> {
        #[cfg(all(feature = "dbus-config", target_os = "linux"))]
        if let Some(settings_daemon) = self.settings_daemon.as_ref() {
            return cosmic_config::dbus::watcher_subscription(
                settings_daemon.clone(),
                state_id,
                true,
            );
        }
        cosmic_config::config_subscription(
            std::any::TypeId::of::<T>(),
            std::borrow::Cow::Borrowed(state_id),
            T::VERSION,
        )
    }

    /// Get the current focused window if it exists
    #[must_use]
    #[inline]
    pub fn focused_window(&self) -> Option<window::Id> {
        self.focused_window.last().copied()
    }

    /// WMDE: whether the focused window is one the framework opened for the application - its
    /// About window or the window of its dialog - rather than one of the application's own.
    #[must_use]
    pub(crate) fn secondary_window_focused(&self) -> bool {
        let Some(focused) = self.focused_window() else {
            return false;
        };
        #[cfg(all(feature = "about", feature = "multi-window"))]
        if self.about_window == Some(focused) {
            return true;
        }
        #[cfg(all(wayland_platform, target_os = "linux"))]
        if self.dialog_window == Some(focused) {
            return true;
        }
        false
    }

    /// Get the current focus chain of windows
    #[must_use]
    #[inline]
    pub fn focus_chain(&self) -> &[window::Id] {
        &self.focused_window
    }

    /// WMDE: whether the main window or a popup of it has the focus - the rule the title bar
    /// dims by. Apps that draw their own tabs into the title bar dim them by it too.
    #[must_use]
    #[inline]
    pub fn main_window_focused(&self) -> bool {
        self.focused_window
            .iter()
            .any(|id| Some(*id) == self.main_window_id())
    }

    /// Whether the application should use a dark theme, according to the system
    #[must_use]
    #[inline]
    pub fn system_is_dark(&self) -> bool {
        // WMDE: the desktop config (system_theme_mode) is authoritative for our own
        // apps' theme. The XDG Settings portal is only a bridge for external apps,
        // so it must not override the config for our rendering.
        self.system_theme_mode.is_dark
    }

    /// The [`Id`] of the main window
    #[must_use]
    #[inline]
    pub fn main_window_id(&self) -> Option<window::Id> {
        self.main_window.filter(|id| iced::window::Id::NONE != *id)
    }

    /// The [`Id`] of the About window, while it is open.
    #[cfg(all(feature = "about", feature = "multi-window"))]
    #[must_use]
    #[inline]
    pub fn about_window_id(&self) -> Option<window::Id> {
        self.about_window
    }

    /// Reset the tracked main window to a new value
    #[inline]
    pub fn set_main_window_id(&mut self, mut id: Option<window::Id>) -> Option<window::Id> {
        std::mem::swap(&mut self.main_window, &mut id);
        id
    }

    #[cfg(feature = "winit")]
    pub fn drag<M: Send + 'static>(&self, id: Option<window::Id>) -> crate::app::Task<M> {
        let Some(id) = id.or(self.main_window) else {
            return iced::Task::none();
        };
        crate::command::drag(id)
    }

    /// WMDE: does what the title bar of the window `id` asked for. An application with a
    /// question before a close answers [`WindowAction::Close`](crate::app::WindowAction::Close)
    /// itself.
    #[cfg(feature = "winit")]
    pub fn window_action<M: Send + 'static>(
        &self,
        id: window::Id,
        action: crate::app::WindowAction,
    ) -> crate::app::Task<M> {
        use crate::app::WindowAction;

        match action {
            WindowAction::Close => window::close(id),
            WindowAction::Drag => self.drag(Some(id)),
            WindowAction::Minimize => self.minimize(Some(id)),
            WindowAction::Maximize => self.toggle_maximize(Some(id)),
        }
    }

    #[cfg(feature = "winit")]
    pub fn maximize<M: Send + 'static>(
        &self,
        id: Option<window::Id>,
        maximized: bool,
    ) -> crate::app::Task<M> {
        let Some(id) = id.or(self.main_window) else {
            return iced::Task::none();
        };
        crate::command::maximize(id, maximized)
    }

    #[cfg(feature = "winit")]
    pub fn minimize<M: Send + 'static>(&self, id: Option<window::Id>) -> crate::app::Task<M> {
        let Some(id) = id.or(self.main_window) else {
            return iced::Task::none();
        };
        crate::command::minimize(id)
    }

    #[cfg(feature = "winit")]
    pub fn set_title<M: Send + 'static>(
        &self,
        id: Option<window::Id>,
        title: String,
    ) -> crate::app::Task<M> {
        let Some(id) = id.or(self.main_window) else {
            return iced::Task::none();
        };
        crate::command::set_title(id, title)
    }

    #[cfg(feature = "winit")]
    pub fn set_windowed<M: Send + 'static>(&self, id: Option<window::Id>) -> crate::app::Task<M> {
        let Some(id) = id.or(self.main_window) else {
            return iced::Task::none();
        };
        crate::command::set_windowed(id)
    }

    #[cfg(feature = "winit")]
    pub fn toggle_maximize<M: Send + 'static>(
        &self,
        id: Option<window::Id>,
    ) -> crate::app::Task<M> {
        let Some(id) = id.or(self.main_window) else {
            return iced::Task::none();
        };

        crate::command::toggle_maximize(id)
    }

    #[cfg(wayland_platform)]
    pub fn sync_window_border_radii_to_theme(&self) -> bool {
        match self.app_type {
            AppType::Window => self.auto_corner_radius.contains(Auto::Window),
            AppType::System => self.auto_corner_radius.contains(Auto::System),
            AppType::Applet => false,
        }
    }

    pub fn set_auto_blur(&mut self, auto_blur: BitFlags<Auto>) {
        self.auto_blur = auto_blur;
    }

    pub fn auto_blur(&self) -> BitFlags<Auto> {
        self.auto_blur
    }

    /// WMDE: whether the compositor draws the backdrop under the main window, so its title bar is left
    /// without a fill of its own. Set from the compositor's `backdrop_titlebars` switch, and only
    /// for an application window on a compositor that offers a background effect - anywhere
    /// else a transparent title bar would be a hole in the window.
    pub fn backdrop(&self) -> bool {
        self.backdrop
    }

    /// Whether the active theme's frosted (blur) styling should apply to this
    /// app's surfaces.
    #[must_use]
    pub fn frosted(&self, theme: &cosmic_theme::Theme) -> bool {
        if self.auto_blur.is_empty() {
            return false;
        }
        match self.app_type {
            AppType::Window => theme.frosted_windows,
            AppType::System => theme.frosted_system_interface,
            AppType::Applet => theme.frosted_applets,
        }
    }

    pub fn set_auto_corner_radius(&mut self, auto_corner_radius: BitFlags<Auto>) {
        self.auto_corner_radius = auto_corner_radius;
    }

    pub fn auto_corner_radius(&self) -> BitFlags<Auto> {
        self.auto_corner_radius
    }

    pub fn set_app_type(&mut self, app_type: AppType) {
        self.app_type = app_type;
    }

    pub fn app_type(&self) -> AppType {
        self.app_type
    }

    #[must_use]
    #[cfg(feature = "winit")]
    pub fn blur(
        &self,
        theme: &Theme,
        surface_id_wrapper: Option<iced_winit::SurfaceIdWrapper>,
    ) -> bool {
        use iced_winit::SurfaceIdWrapper;
        let theme = theme.cosmic();
        match surface_id_wrapper {
            Some(SurfaceIdWrapper::LayerSurface(_)) => {
                theme.frosted_system_interface && self.auto_blur.contains(Auto::System)
            }
            Some(SurfaceIdWrapper::Window(_)) => {
                theme.frosted_windows && self.auto_blur.contains(Auto::Window)
            }
            Some(SurfaceIdWrapper::Popup(_)) => {
                self.auto_blur.contains(Auto::Popup)
                    && match self.app_type {
                        AppType::Window => theme.frosted_windows,
                        AppType::System => theme.frosted_system_interface,
                        AppType::Applet => theme.frosted_applets,
                    }
            }
            None => match self.app_type {
                AppType::Window => theme.frosted_windows && self.auto_blur.contains(Auto::Window),
                AppType::System => {
                    theme.frosted_system_interface && self.auto_blur.contains(Auto::System)
                }
                AppType::Applet => false,
            },
            _ => false,
        }
    }

    /// Calculate suggested corners for each app type main window
    #[must_use]
    #[cfg(wayland_platform)]
    pub fn corners(
        &self,
        theme: &Theme,
        rounded: bool,
    ) -> Option<iced_runtime::platform_specific::wayland::CornerRadius> {
        if !self.sync_window_border_radii_to_theme() {
            return None;
        }
        let theme = theme.cosmic();
        let ret = if let AppType::Applet = self.app_type {
            let radius_l = theme.radius_l();
            iced_runtime::platform_specific::wayland::CornerRadius {
                top_left: radius_l[0].round() as u32,
                top_right: radius_l[1].round() as u32,
                bottom_right: radius_l[2].round() as u32,
                bottom_left: radius_l[3].round() as u32,
            }
        } else if let AppType::Window = self.app_type
            && !rounded
        {
            let radius_0 = theme.radius_0();
            iced_runtime::platform_specific::wayland::CornerRadius {
                top_left: radius_0[0].round() as u32,
                top_right: radius_0[1].round() as u32,
                bottom_right: radius_0[2].round() as u32,
                bottom_left: radius_0[3].round() as u32,
            }
        } else {
            let radius_s = theme.radius_s();
            iced_runtime::platform_specific::wayland::CornerRadius {
                top_left: radius_s[0].round() as u32,
                top_right: radius_s[1].round() as u32,
                bottom_right: radius_s[2].round() as u32,
                bottom_left: radius_s[3].round() as u32,
            }
        };
        Some(ret)
    }
}
