//! HavasuUI brings liquid glass to every desktop, on top of [GPUI](gpui).
//!
//! The API follows SwiftUI's: a [`Glass`] is a material, [`glass_effect`](GlassEffectExt) puts it
//! behind any element, and controls such as [`Button`] and [`Toolbar`] use it by themselves.
//!
//! ```no_run
//! use havasu_ui::prelude::*;
//!
//! struct Hello;
//!
//! impl Render for Hello {
//!     fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
//!         div().flex().size_full().items_center().justify_center().child(
//!             Button::new("hello", "Continue")
//!                 .button_style(ButtonStyle::GlassProminent)
//!                 .control_size(ControlSize::Large)
//!                 .on_click(|_, _, _| println!("Hello from Lake Havasu")),
//!         )
//!     }
//! }
//!
//! fn main() {
//!     havasu_ui::run(|cx| {
//!         GlassWindow::new("Hello")
//!             .size(320., 200.)
//!             .open(cx, |_, cx| cx.new(|_| Hello));
//!     });
//! }
//! ```

mod button;
mod controls;
pub mod edit;
mod environment;
mod lens;
mod material;
mod menu;
mod motion;
mod pop_up_picker;
mod stepper;
mod surface;
mod symbol;
mod text_field;
mod toolbar;
mod window;

pub use button::{Button, ButtonBorderShape, ButtonStyle, ControlSize};
pub use controls::{SegmentedPicker, SidebarList, Slider, Toggle};
pub use environment::{Appearance, Environment, set_accent_color, set_appearance};
pub use gpui;
pub use material::{Glass, GlassShape, Interaction};
pub use menu::Menu;
pub use pop_up_picker::PopUpPicker;
pub use stepper::Stepper;
pub use surface::{GlassEffectExt, GlassSurface};
pub use symbol::{Symbol, SymbolView};
pub use text_field::TextField;
pub use toolbar::{Toolbar, ToolbarGroup};
pub use window::{Backdrop, Desktop, GlassWindow, WindowButtons, WindowFrame};

/// Everything a view usually needs, including GPUI's own prelude.
pub mod prelude {
    pub use crate::gpui::{
        self, App, Context, Entity, IntoElement, Render, SharedString, Window, div, hsla,
        prelude::*, px, rgb, rgba,
    };
    pub use crate::{
        Appearance, Backdrop, Button, ButtonBorderShape, ButtonStyle, ControlSize, Environment,
        Glass, GlassEffectExt, GlassShape, GlassWindow, Interaction, Menu, PopUpPicker,
        SegmentedPicker, SidebarList, Slider, Stepper, Symbol, TextField, Toggle, Toolbar,
        ToolbarGroup,
    };
}

/// Starts an app and runs it until it quits, which it does when its last window closes.
pub fn run(launch: impl FnOnce(&mut gpui::App) + 'static) {
    run_reopenable(launch, |_| {});
}

/// Like [`run`], for an app that can stay open without windows. macOS calls `reopen` when its icon
/// in the Dock is clicked.
pub fn run_reopenable(
    launch: impl FnOnce(&mut gpui::App) + 'static,
    reopen: impl FnMut(&mut gpui::App) + 'static,
) {
    let application = gpui_platform::application().with_quit_mode(gpui::QuitMode::LastWindowClosed);
    application.on_reopen(reopen);
    application.run(|cx| {
        launch(cx);
        cx.activate(true);
    });
}

/// Renders views offscreen with the platform's real renderer and fonts, for screenshot tests.
#[cfg(feature = "test-support")]
pub fn headless() -> gpui::HeadlessAppContext {
    gpui::HeadlessAppContext::with_platform(
        gpui_platform::current_headless_text_system(),
        std::sync::Arc::new(()),
        gpui_platform::current_headless_renderer,
    )
}
