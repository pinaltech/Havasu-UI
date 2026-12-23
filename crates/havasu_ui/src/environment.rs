use gpui::{App, Global, Hsla, Window, WindowAppearance, rgb};

struct AccentColor(Hsla);

impl Global for AccentColor {}

/// Sets the color of prominent buttons, switches and sliders. It is blue by default.
pub fn set_accent_color(cx: &mut App, color: impl Into<Hsla>) {
    cx.set_global(AccentColor(color.into()));
    cx.refresh_windows();
}

/// Whether windows are light or dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Appearance {
    /// The same as the rest of the desktop, and changing with it.
    #[default]
    System,
    /// Dark text on light surfaces.
    Light,
    /// Light text on dark surfaces.
    Dark,
}

impl Global for Appearance {}

impl Appearance {
    /// What [`set_appearance`] was last given.
    pub fn of(cx: &App) -> Self {
        cx.try_global().copied().unwrap_or_default()
    }
}

/// Sets whether windows are light or dark, for those that are open and those yet to come.
/// Windows with an appearance of [their own](crate::GlassWindow::dark) keep it.
pub fn set_appearance(cx: &mut App, appearance: Appearance) {
    cx.set_global(appearance);
}

/// What the look of a control depends on, besides its own properties.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Environment {
    /// Whether the window has a dark appearance.
    pub dark: bool,
    /// Whether the window is the one being used. Glass loses its color and shine otherwise.
    pub active: bool,
    /// See [`set_accent_color`].
    pub accent: Hsla,
}

impl Environment {
    /// The environment of the views in `window`.
    pub fn of(window: &Window, cx: &App) -> Self {
        Self {
            dark: matches!(
                window.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
            active: window.is_window_active(),
            accent: cx
                .try_global::<AccentColor>()
                .map_or_else(|| rgb(0x0a84ff).into(), |accent| accent.0),
        }
    }

    /// The color of text and symbols.
    pub fn label(&self) -> Hsla {
        gpui::hsla(0., 0., if self.dark { 1. } else { 0. }, 0.85)
    }

    /// The color of less important text and symbols.
    pub fn secondary_label(&self) -> Hsla {
        self.label().opacity(0.6)
    }

    /// The translucent fill of tracks and wells.
    pub fn fill(&self) -> Hsla {
        gpui::hsla(0., 0., if self.dark { 1. } else { 0. }, 0.12)
    }
}
