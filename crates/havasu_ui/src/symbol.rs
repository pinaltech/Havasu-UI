//! Icons.
//!
//! On macOS these are SF Symbols, which the system draws at run time. Apple's license doesn't
//! allow them anywhere else, so they are neither part of this crate nor asked for on other
//! platforms, which get the drawings below instead. Those are original.

#[cfg(target_os = "macos")]
mod sf;

use crate::Environment;
use gpui::{
    App, Bounds, Element, ElementId, FontWeight, GlobalElementId, Hsla, InspectorElementId,
    IntoElement, LayoutId, Pixels, SharedString, Size, Style, Window, px, size,
};
use std::panic::Location;

/// An icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Symbol {
    /// The name of the SF Symbol to show on macOS, or nothing if there is none.
    system_name: &'static str,
    /// The contents of a 24 by 24 SVG to show elsewhere, drawn with 1.75 wide round strokes.
    drawing: &'static str,
}

macro_rules! symbols {
    ($($(#[$doc:meta])* $name:ident = $system_name:literal, $drawing:literal;)*) => {
        impl Symbol {
            $($(#[$doc])* pub const $name: Self = Self::new($system_name, $drawing);)*

            /// Every symbol this crate comes with.
            pub const ALL: &[Self] = &[$(Self::$name),*];
        }
    };
}

symbols! {
    /// A plus sign.
    PLUS = "plus", "<path d='M12 4.5v15M4.5 12h15'/>";
    /// A minus sign.
    MINUS = "minus", "<path d='M4.5 12h15'/>";
    /// A multiplication sign.
    MULTIPLY = "multiply", "<path d='M6 6l12 12M18 6L6 18'/>";
    /// A division sign.
    DIVIDE = "divide", "<path d='M4.5 12h15'/><path stroke-width='2.75' d='M12 6v.01M12 18v.01'/>";
    /// An equals sign.
    EQUAL = "equal", "<path d='M5 9h14M5 15h14'/>";
    /// A percent sign.
    PERCENT = "percent", "<path d='M17.5 4l-11 16'/><circle cx='7' cy='7.5' r='3'/><circle cx='17' cy='16.5' r='3'/>";
    /// A plus and a minus sign, separated by a slash.
    PLUS_MINUS = "plus.forwardslash.minus", "<path d='M17 4L7 20M3 7.5h7M6.5 4v7M14 17h7'/>";
    /// A backspace key.
    DELETE_LEFT = "delete.left", "<path d='M8.5 5H19a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H8.5L2.5 12zM11.5 9.5l5 5M16.5 9.5l-5 5'/>";
    /// A window with a sidebar.
    SIDEBAR_LEFT = "sidebar.left", "<rect x='2.5' y='4.5' width='19' height='15' rx='2.5'/><path d='M9 4.5v15M5 8h1.5M5 11h1.5M5 14h1.5'/>";
    /// A pocket calculator.
    CALCULATOR = "", "<rect x='5.5' y='2.5' width='13' height='19' rx='2.5'/><path d='M8.5 6h7v3h-7z'/><path stroke-width='2' d='M9 13v.01M12 13v.01M15 13v.01M9 17v.01M12 17v.01M15 17v.01'/>";
    /// A chevron pointing left.
    CHEVRON_LEFT = "chevron.left", "<path d='M14.5 5l-7 7 7 7'/>";
    /// A chevron pointing right.
    CHEVRON_RIGHT = "chevron.right", "<path d='M9.5 5l7 7-7 7'/>";
    /// A magnifying glass.
    SEARCH = "magnifyingglass", "<circle cx='10.5' cy='10.5' r='6.5'/><path d='M15.5 15.5L20.5 20.5'/>";
    /// An arrow leaving a box.
    SHARE = "square.and.arrow.up", "<path d='M12 15V3M8 6.5L12 2.5l4 4M8 10H6v11h12V10h-2'/>";
    /// A trash can.
    TRASH = "trash", "<path d='M4 6.5h16M9 6.5V4h6v2.5M6 6.5l1 14h10l1-14M10 10.5v6M14 10.5v6'/>";
    /// A heart.
    HEART = "heart", "<path d='M12 20C5 15 3 11.5 3 8.5A4.5 4.5 0 0 1 12 7a4.5 4.5 0 0 1 9 1.5C21 11.5 19 15 12 20z'/>";
    /// A filled play triangle.
    PLAY = "play.fill", "<path fill='#000' d='M7 5l12 7-12 7z'/>";
    /// Three dots.
    ELLIPSIS = "ellipsis", "<path stroke-width='2.75' d='M5 12v.01M12 12v.01M19 12v.01'/>";
    /// A check mark.
    CHECKMARK = "checkmark", "<path d='M5 12.5l5 5 9-11'/>";
    /// A cross.
    CLOSE = "xmark", "<path d='M6 6l12 12M18 6L6 18'/>";
}

impl Symbol {
    /// A symbol of your own: the name of an SF Symbol for macOS, and the contents of a 24 by 24
    /// SVG for other platforms. The SVG is also used on macOS if there is no such SF Symbol. What the SVG doesn't say otherwise is stroked, not filled.
    pub const fn new(system_name: &'static str, drawing: &'static str) -> Self {
        Self {
            system_name,
            drawing,
        }
    }

    /// An element that shows this symbol.
    pub fn view(self) -> SymbolView {
        SymbolView {
            symbol: self,
            point_size: px(13.),
            weight: FontWeight::NORMAL,
            color: None,
        }
    }

    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn svg(&self, weight: FontWeight) -> String {
        let stroke = 1.75 + (weight.0 - FontWeight::NORMAL.0) / 400.;
        format!(
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#000' \
             stroke-width='{stroke}' stroke-linecap='round' stroke-linejoin='round'>{}</svg>",
            self.drawing
        )
    }
}

impl IntoElement for Symbol {
    type Element = SymbolView;

    fn into_element(self) -> SymbolView {
        self.view()
    }
}

/// An element that shows a [`Symbol`].
pub struct SymbolView {
    symbol: Symbol,
    point_size: Pixels,
    weight: FontWeight,
    color: Option<Hsla>,
}

impl SymbolView {
    /// The size of the text this symbol is as large as.
    pub fn point_size(mut self, size: impl Into<Pixels>) -> Self {
        self.point_size = size.into();
        self
    }

    /// The weight of the text this symbol is as thick as.
    pub fn weight(mut self, weight: FontWeight) -> Self {
        self.weight = weight;
        self
    }

    /// The color, instead of that of the surrounding text.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }

    fn measure(&self) -> Size<Pixels> {
        #[cfg(target_os = "macos")]
        if let Some(size) = sf::measure(self.symbol.system_name, self.point_size, self.weight) {
            return size;
        }
        let side = (self.point_size * 1.25).round();
        size(side, side)
    }
}

impl Element for SymbolView {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let style = Style {
            size: self.measure().map(Into::into),
            flex_shrink: 0.,
            ..Style::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let color = self
            .color
            .unwrap_or_else(|| match window.text_style().color {
                // GPUI's default text color is black, whatever the window looks like.
                color if color == gpui::black() => Environment::of(window, cx).label(),
                color => color,
            });
        let key = |kind: &str| -> SharedString {
            format!(
                "havasu:{kind}:{}:{}:{}",
                self.symbol.system_name, self.symbol.drawing, self.weight.0
            )
            .into()
        };

        #[cfg(target_os = "macos")]
        if sf::exists(self.symbol.system_name) {
            let (name, weight) = (self.symbol.system_name, self.weight);
            let point_size = self.point_size;
            let key = format!("{}:{}", key("sf"), f32::from(point_size)).into();
            if let Err(error) = window.paint_alpha_mask(bounds, key, color, move |size| {
                sf::rasterize(name, point_size, weight, size)
            }) {
                eprintln!("havasu_ui: couldn't draw the symbol {name}: {error:#}");
            }
            return;
        }

        let svg = self.symbol.svg(self.weight);
        if let Err(error) = window.paint_svg(
            bounds,
            key("svg"),
            Some(svg.as_bytes()),
            Default::default(),
            color,
            cx,
        ) {
            eprintln!("havasu_ui: couldn't draw a symbol: {error:#}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_os = "macos")]
    fn every_symbol_exists_on_macos() {
        for symbol in Symbol::ALL {
            assert!(
                symbol.system_name.is_empty() || sf::exists(symbol.system_name),
                "{}",
                symbol.system_name
            );
        }
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn symbols_are_rasterized_upright() {
        // The arrow of this one points up, so there is ink in the middle of its top half only.
        let (width, height) = (60, 60);
        let mask = sf::rasterize(
            "arrowtriangle.up.fill",
            px(40.),
            FontWeight::NORMAL,
            size(gpui::DevicePixels(width), gpui::DevicePixels(height)),
        )
        .expect("it should rasterize");
        let ink = |rows: std::ops::Range<i32>| -> u32 {
            let range = (rows.start * width) as usize..(rows.end * width) as usize;
            mask[range].iter().map(|&alpha| u32::from(alpha)).sum()
        };
        assert!(ink(0..30) > 0);
        assert!(ink(0..30) < ink(30..60));
    }
}
