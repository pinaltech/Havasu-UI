use crate::{Appearance, Environment, Glass, GlassEffectExt, GlassShape, Symbol};
use gpui::{
    AnyView, App, Bounds, Context, CursorStyle, Decorations, DisplayId, Entity, HitboxBehavior,
    Hsla, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, Render,
    RenderOnce, ResizeEdge, SharedString, Size, Task, Tiling, TitlebarOptions, Window,
    WindowAppearance, WindowBackgroundAppearance, WindowBounds, WindowControlArea,
    WindowDecorations, WindowHandle, WindowOptions, canvas, div, hsla, point, prelude::*, px, size,
};

/// What is behind the content of a window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Backdrop {
    /// The desktop, blurred. Where the desktop can't blur, the window is tinted more, to keep
    /// its content readable.
    #[default]
    Blurred,
    /// The desktop as it is.
    Clear,
    /// Windows 11's Mica, which takes its color from the wallpaper. The same as
    /// [`Blurred`](Self::Blurred) on other systems.
    Mica,
    /// Nothing but the tint.
    Opaque,
}

impl Backdrop {
    fn appearance(self) -> WindowBackgroundAppearance {
        match self {
            Self::Mica if cfg!(target_os = "windows") => WindowBackgroundAppearance::MicaBackdrop,
            Self::Blurred | Self::Mica => WindowBackgroundAppearance::Blurred,
            Self::Clear => WindowBackgroundAppearance::Transparent,
            Self::Opaque => WindowBackgroundAppearance::Opaque,
        }
    }

    /// How much of the desktop the window's tint hides.
    fn tint_opacity(self, desktop: Desktop, can_blur: bool) -> f32 {
        match self {
            Self::Opaque => 1.,
            Self::Clear => 0.35,
            Self::Mica if cfg!(target_os = "windows") => 0.3,
            Self::Blurred | Self::Mica if !can_blur => 0.94,
            // Hyprland's users choose how much to blur, and mostly like to see it.
            Self::Blurred | Self::Mica if desktop == Desktop::Hyprland => 0.65,
            Self::Blurred | Self::Mica => 0.8,
        }
    }
}

/// The system a window is shown by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Desktop {
    /// Apple's macOS.
    MacOs,
    /// Microsoft Windows.
    Windows,
    /// GNOME, or a session based on it.
    Gnome,
    /// KDE Plasma.
    Kde,
    /// Hyprland.
    Hyprland,
    /// Any other desktop.
    Other,
}

impl Desktop {
    /// The desktop this program runs on.
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
            Self::Hyprland
        } else {
            Self::from_xdg(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default())
        }
    }

    /// `XDG_CURRENT_DESKTOP` lists names separated by colons, such as `ubuntu:GNOME`.
    fn from_xdg(names: &str) -> Self {
        names
            .split(':')
            .find_map(|name| match name.to_ascii_lowercase().as_str() {
                "gnome" | "unity" => Some(Self::Gnome),
                "kde" => Some(Self::Kde),
                "hyprland" => Some(Self::Hyprland),
                _ => None,
            })
            .unwrap_or(Self::Other)
    }
}

/// A window with a transparent, blurred background.
///
/// ```no_run
/// # use havasu_ui::prelude::*;
/// # struct Contents;
/// # impl Render for Contents {
/// #     fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement { div() }
/// # }
/// # fn open(cx: &mut App) {
/// GlassWindow::new("Lake Havasu")
///     .size(640., 400.)
///     .backdrop(Backdrop::Blurred)
///     .open(cx, |_, cx| cx.new(|_| Contents));
/// # }
/// ```
#[derive(Clone, Debug)]
pub struct GlassWindow {
    title: SharedString,
    app_id: Option<String>,
    size: Size<Pixels>,
    min_size: Option<Size<Pixels>>,
    is_resizable: bool,
    backdrop: Backdrop,
    tint: Option<Hsla>,
    traffic_lights: Point<Pixels>,
    is_dark: Option<bool>,
    place: Option<(Point<Pixels>, Option<DisplayId>)>,
}

impl GlassWindow {
    /// A window with this title, which only the system shows. See [`Toolbar`](crate::Toolbar).
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            app_id: None,
            size: size(px(800.), px(560.)),
            min_size: None,
            is_resizable: true,
            backdrop: Backdrop::default(),
            tint: None,
            traffic_lights: point(px(19.), px(19.)),
            is_dark: None,
            place: None,
        }
    }

    /// Opens the window in front of another one, a little further down, so that both can be seen.
    /// Otherwise, it opens in the middle of the screen.
    pub fn in_front_of(mut self, other: &Window, cx: &App) -> Self {
        const STEP: Pixels = px(26.);

        let bounds = other.bounds();
        let display = other.display(cx);
        let mut origin = point(
            bounds.center().x - self.size.width / 2. + STEP,
            bounds.origin.y + STEP,
        );
        if let Some(display) = &display {
            let screen = display.bounds().size;
            origin.x = origin.x.min(screen.width - self.size.width).max(px(0.));
            origin.y = origin.y.min(screen.height - self.size.height).max(px(0.));
        }
        self.place = Some((origin, display.map(|display| display.id())));
        self
    }

    /// Sets the size of the content.
    pub fn size(mut self, width: impl Into<Pixels>, height: impl Into<Pixels>) -> Self {
        self.size = size(width.into(), height.into());
        self
    }

    /// Sets the smallest size the window can be given.
    pub fn min_size(mut self, width: impl Into<Pixels>, height: impl Into<Pixels>) -> Self {
        self.min_size = Some(size(width.into(), height.into()));
        self
    }

    /// Sets whether the window can be resized.
    pub fn resizable(mut self, is_resizable: bool) -> Self {
        self.is_resizable = is_resizable;
        self
    }

    /// Sets what is behind the content.
    pub fn backdrop(mut self, backdrop: Backdrop) -> Self {
        self.backdrop = backdrop;
        self
    }

    /// Colors the background. The color's alpha says how much of the desktop it hides; the
    /// default depends on the backdrop and on what the desktop can do.
    pub fn tint(mut self, color: impl Into<Hsla>) -> Self {
        self.tint = Some(color.into());
        self
    }

    /// Sets the application id that Linux desktops use to find the icon.
    pub fn app_id(mut self, app_id: impl Into<String>) -> Self {
        self.app_id = Some(app_id.into());
        self
    }

    /// Sets where the top left corner of macOS's window buttons is.
    pub fn traffic_light_position(mut self, x: impl Into<Pixels>, y: impl Into<Pixels>) -> Self {
        self.traffic_lights = point(x.into(), y.into());
        self
    }

    /// Makes the window dark or light, whatever the system and [the app](crate::set_appearance) are, like SwiftUI's
    /// `preferredColorScheme(_:)`.
    pub fn dark(mut self, is_dark: bool) -> Self {
        self.is_dark = Some(is_dark);
        self
    }

    fn options(&self, cx: &App) -> WindowOptions {
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(match self.place {
                Some((origin, _)) => Bounds::new(origin, self.size),
                None => Bounds::centered(None, self.size, cx),
            })),
            display_id: self.place.and_then(|(_, display)| display),
            titlebar: Some(TitlebarOptions {
                title: Some(self.title.clone()),
                appears_transparent: true,
                traffic_light_position: Some(self.traffic_lights),
            }),
            app_owns_titlebar_drag: true,
            is_resizable: self.is_resizable,
            window_min_size: self.min_size,
            window_background: self.backdrop.appearance(),
            window_decorations: Some(WindowDecorations::Client),
            app_id: self.app_id.clone(),
            ..WindowOptions::default()
        }
    }

    /// Opens the window. If that fails, the reason is printed; use
    /// [`open_handle`](Self::open_handle) to handle it.
    pub fn open<V: Render>(
        self,
        cx: &mut App,
        build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
    ) {
        let opening = self.open_handle(cx, build);
        cx.spawn(async move |_| {
            if let Err(error) = opening.await {
                eprintln!("havasu_ui: couldn't open a window: {error:#}");
            }
        })
        .detach();
    }

    /// Opens the window and returns its handle. Dropping the task may cancel it.
    pub fn open_handle<V: Render>(
        self,
        cx: &mut App,
        build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
    ) -> Task<anyhow::Result<WindowHandle<WindowFrame>>> {
        let options = self.options(cx);
        cx.open_window(options, move |window, cx| {
            let content = build(window, cx);
            cx.new(|cx| self.frame(content, window, cx))
        })
    }

    /// The root view of the window, for those who open it in their own way.
    pub fn frame<V: Render>(
        &self,
        content: Entity<V>,
        window: &mut Window,
        cx: &mut Context<WindowFrame>,
    ) -> WindowFrame {
        if let Some(is_dark) = self.is_dark {
            override_appearance(window, Some(is_dark));
        } else {
            let follow = |window: &mut Window, cx: &App| {
                override_appearance(
                    window,
                    match Appearance::of(cx) {
                        Appearance::System => None,
                        Appearance::Light => Some(false),
                        Appearance::Dark => Some(true),
                    },
                );
            };
            if Appearance::of(cx) != Appearance::System {
                follow(window, cx);
            }
            cx.observe_global_in::<Appearance>(window, move |_, window, cx| follow(window, cx))
                .detach();
        }
        // Glass looks different in inactive and in dark windows.
        cx.observe_window_activation(window, |_, window, _| window.refresh())
            .detach();
        cx.observe_window_appearance(window, |_, window, _| window.refresh())
            .detach();
        WindowFrame {
            content: content.into(),
            backdrop: self.backdrop,
            tint: self.tint,
            is_resizable: self.is_resizable,
            desktop: Desktop::current(),
        }
    }
}

/// Makes a window dark or light, or as the system is.
fn override_appearance(window: &mut Window, is_dark: Option<bool>) {
    window.override_appearance(is_dark.map(|is_dark| {
        if is_dark {
            WindowAppearance::Dark
        } else {
            WindowAppearance::Light
        }
    }));
    // The blurred desktop is up to the system.
    #[cfg(target_os = "macos")]
    set_native_appearance(window, is_dark);
}

#[cfg(target_os = "macos")]
fn set_native_appearance(window: &Window, is_dark: Option<bool>) {
    use objc2_app_kit::{
        NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
        NSView,
    };
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(RawWindowHandle::AppKit(handle)) =
        HasWindowHandle::window_handle(window).map(|handle| handle.as_raw())
    else {
        return;
    };
    // SAFETY: GPUI's handle is its window's view, which is alive as long as the window is, and
    // windows are only used on the main thread. The names are constants of AppKit.
    unsafe {
        let view: &NSView = handle.ns_view.cast().as_ref();
        let name = is_dark.map(|is_dark| {
            if is_dark {
                NSAppearanceNameDarkAqua
            } else {
                NSAppearanceNameAqua
            }
        });
        if let Some(window) = view.window() {
            window.setAppearance(name.and_then(NSAppearance::appearanceNamed).as_deref());
        }
    }
}

/// The root view of a [`GlassWindow`]. It paints the background and, where the system doesn't,
/// rounds the corners and lets the edges be dragged.
pub struct WindowFrame {
    content: AnyView,
    backdrop: Backdrop,
    tint: Option<Hsla>,
    is_resizable: bool,
    desktop: Desktop,
}

impl WindowFrame {
    /// The background's color, blended with the desktop behind it.
    fn background(&self, environment: &Environment, can_blur: bool) -> Hsla {
        let opacity = self.backdrop.tint_opacity(self.desktop, can_blur);
        self.tint.unwrap_or(if environment.dark {
            hsla(250. / 360., 0.085, 0.172, opacity)
        } else {
            hsla(250. / 360., 0.08, 0.95, opacity)
        })
    }
}

impl Render for WindowFrame {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        const CORNER_RADIUS: Pixels = px(16.);

        let environment = Environment::of(window, cx);
        let background = self.background(&environment, window.is_background_blur_supported());
        let tiling = match window.window_decorations() {
            Decorations::Client { tiling } if !window.is_maximized() && !window.is_fullscreen() => {
                Some(tiling)
            }
            _ => None,
        };
        let radii = tiling.map(|tiling| {
            let radius = |is_square: bool| if is_square { px(0.) } else { CORNER_RADIUS };
            gpui::Corners {
                top_left: radius(tiling.top || tiling.left),
                top_right: radius(tiling.top || tiling.right),
                bottom_right: radius(tiling.bottom || tiling.right),
                bottom_left: radius(tiling.bottom || tiling.left),
            }
        });
        if let Some(radii) = radii {
            window.set_client_corner_radii(radii);
        }

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(background)
            .text_color(environment.label())
            .when_some(radii, |frame, radii| {
                frame
                    .rounded_tl(radii.top_left)
                    .rounded_tr(radii.top_right)
                    .rounded_br(radii.bottom_right)
                    .rounded_bl(radii.bottom_left)
                    .border_1()
                    .border_color(environment.fill())
            })
            .child(self.content.clone())
            .when_some(tiling.filter(|_| self.is_resizable), |frame, tiling| {
                frame.child(resize_edges(tiling))
            })
    }
}

/// An invisible layer that resizes the window when its edges are dragged.
fn resize_edges(tiling: Tiling) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, _| {
            let hovered = edge_at(window.mouse_position(), bounds, tiling);
            if let Some(edge) = hovered {
                window.set_cursor_style(edge_cursor(edge), &hitbox);
            }
            window.on_mouse_event(move |event: &MouseMoveEvent, _, window, _| {
                if edge_at(event.position, bounds, tiling) != hovered {
                    window.refresh();
                }
            });
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if phase.capture()
                    && event.button == MouseButton::Left
                    && let Some(edge) = edge_at(event.position, bounds, tiling)
                {
                    cx.stop_propagation();
                    window.start_window_resize(edge);
                }
            });
        },
    )
    .absolute()
    .size_full()
}

fn edge_at(position: Point<Pixels>, bounds: Bounds<Pixels>, tiling: Tiling) -> Option<ResizeEdge> {
    const REACH: Pixels = px(5.);
    let top = !tiling.top && position.y < bounds.top() + REACH;
    let bottom = !tiling.bottom && position.y >= bounds.bottom() - REACH;
    let left = !tiling.left && position.x < bounds.left() + REACH;
    let right = !tiling.right && position.x >= bounds.right() - REACH;
    Some(match (top, bottom, left, right) {
        (true, _, true, _) => ResizeEdge::TopLeft,
        (true, _, _, true) => ResizeEdge::TopRight,
        (_, true, true, _) => ResizeEdge::BottomLeft,
        (_, true, _, true) => ResizeEdge::BottomRight,
        (true, ..) => ResizeEdge::Top,
        (_, true, ..) => ResizeEdge::Bottom,
        (_, _, true, _) => ResizeEdge::Left,
        (_, _, _, true) => ResizeEdge::Right,
        _ => return None,
    })
}

fn edge_cursor(edge: ResizeEdge) -> CursorStyle {
    match edge {
        ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
        ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight,
        ResizeEdge::TopLeft | ResizeEdge::BottomRight => CursorStyle::ResizeUpLeftDownRight,
        ResizeEdge::TopRight | ResizeEdge::BottomLeft => CursorStyle::ResizeUpRightDownLeft,
    }
}

/// The buttons that minimize, maximize and close a window.
///
/// macOS draws its own, so there this only leaves room for them. A [`Toolbar`](crate::Toolbar)
/// already has these.
#[derive(IntoElement, Default)]
pub struct WindowButtons {}

impl WindowButtons {
    /// Whether the system's users expect them on the left.
    pub const ARE_LEADING: bool = cfg!(target_os = "macos");

    /// The buttons that make sense on this system.
    pub fn new() -> Self {
        Self::default()
    }
}

impl RenderOnce for WindowButtons {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let row = div().flex().flex_none().items_center().gap(px(6.));
        if cfg!(target_os = "macos") {
            return row.when(!window.is_fullscreen(), |row| row.w(px(80.)));
        }
        // The system already shows a title bar.
        if !cfg!(target_os = "windows") && window.window_decorations() == Decorations::Server {
            return row;
        }

        let environment = Environment::of(window, cx);
        let supported = window.window_controls();
        let button = |id: &'static str, title: &'static str, symbol: Symbol, area| {
            div()
                .id(id)
                .flex()
                .size(px(22.))
                .items_center()
                .justify_center()
                .window_control_area(area)
                .role(gpui::Role::Button)
                .aria_label(title)
                .child(symbol.view().point_size(px(9.)).color(environment.label()))
                // Windows tells the window about these buttons by itself.
                .when(!cfg!(target_os = "windows"), |button| {
                    button.on_click(move |_, window, _| match area {
                        WindowControlArea::Min => window.minimize_window(),
                        WindowControlArea::Max => window.zoom_window(),
                        WindowControlArea::Close => window.remove_window(),
                        WindowControlArea::Drag => {}
                    })
                })
                .glass_effect(
                    (id, 0usize),
                    Glass::regular().interactive(),
                    GlassShape::Capsule,
                )
        };
        row.when(supported.minimize, |row| {
            row.child(button(
                "minimize",
                "Minimize",
                Symbol::MINUS,
                WindowControlArea::Min,
            ))
        })
        .when(supported.maximize, |row| {
            row.child(button(
                "maximize",
                "Maximize",
                Symbol::PLUS,
                WindowControlArea::Max,
            ))
        })
        .child(button(
            "close",
            "Close",
            Symbol::CLOSE,
            WindowControlArea::Close,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_desktops_by_any_of_their_names() {
        assert_eq!(Desktop::from_xdg("ubuntu:GNOME"), Desktop::Gnome);
        assert_eq!(Desktop::from_xdg("KDE"), Desktop::Kde);
        assert_eq!(Desktop::from_xdg("Hyprland"), Desktop::Hyprland);
        assert_eq!(Desktop::from_xdg("sway"), Desktop::Other);
        assert_eq!(Desktop::from_xdg(""), Desktop::Other);
    }

    #[test]
    fn windows_hide_more_of_the_desktop_when_it_is_not_blurred() {
        for desktop in [Desktop::Gnome, Desktop::Kde, Desktop::Hyprland] {
            assert!(
                Backdrop::Blurred.tint_opacity(desktop, false)
                    > Backdrop::Blurred.tint_opacity(desktop, true)
            );
        }
    }

    #[test]
    fn finds_the_edge_to_resize() {
        let bounds = Bounds::new(Point::default(), size(px(100.), px(100.)));
        let edge = |x, y, tiling| edge_at(point(px(x), px(y)), bounds, tiling);
        assert_eq!(edge(50., 50., Tiling::default()), None);
        assert_eq!(edge(1., 1., Tiling::default()), Some(ResizeEdge::TopLeft));
        assert_eq!(edge(99., 50., Tiling::default()), Some(ResizeEdge::Right));
        let tiling = Tiling {
            top: true,
            ..Tiling::default()
        };
        assert_eq!(edge(1., 1., tiling), Some(ResizeEdge::Left));
    }
}
