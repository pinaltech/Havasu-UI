use crate::Environment;
use gpui::{Corners, GlassStyle, Hsla, Pixels, Rgba, Size, px};

/// A glass material, like SwiftUI's `Glass`.
///
/// ```
/// # use havasu_ui::prelude::*;
/// let glass = Glass::regular().tint(rgb(0xff9f0a)).interactive();
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glass {
    variant: Variant,
    tint: Option<Hsla>,
    interaction: Option<Interaction>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Variant {
    Regular,
    Clear,
    Identity,
    Custom(GlassStyle),
}

/// How glass reacts to being pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Interaction {
    /// It swells, lights up under the pointer, and leans towards it when dragged away, as on iOS.
    #[default]
    Fluid,
    /// It swells and lights up while the pointer is over it, as on macOS.
    Press,
}

impl Glass {
    /// Frosted glass that keeps what is on it readable over any background.
    pub const fn regular() -> Self {
        Self::with_variant(Variant::Regular)
    }

    /// Nearly transparent glass, for controls over photos and video.
    pub const fn clear() -> Self {
        Self::with_variant(Variant::Clear)
    }

    /// No glass at all, for turning the effect off without changing the layout.
    pub const fn identity() -> Self {
        Self::with_variant(Variant::Identity)
    }

    /// Glass with exactly these optical properties, whatever the window looks like.
    pub const fn custom(style: GlassStyle) -> Self {
        Self::with_variant(Variant::Custom(style))
    }

    const fn with_variant(variant: Variant) -> Self {
        Self {
            variant,
            tint: None,
            interaction: None,
        }
    }

    /// Colors the glass. The color's alpha says how much of the background it hides.
    pub fn tint(mut self, color: impl Into<Hsla>) -> Self {
        self.tint = Some(color.into());
        self
    }

    /// Makes the glass react to being pressed and dragged.
    pub fn interactive(self) -> Self {
        self.interaction(Interaction::default())
    }

    /// Makes the glass react to being pressed in a specific way.
    pub fn interaction(mut self, interaction: Interaction) -> Self {
        self.interaction = Some(interaction);
        self
    }

    pub(crate) fn get_interaction(&self) -> Option<Interaction> {
        self.interaction
    }

    /// The optical properties of a piece of this glass, or `None` if there is nothing to paint.
    pub fn resolve(&self, size: Size<Pixels>, environment: &Environment) -> Option<GlassStyle> {
        let thickness = size.width.min(size.height);
        let white = |alpha| Rgba {
            r: 1.,
            g: 1.,
            b: 1.,
            a: alpha,
        };
        let refraction_height = (thickness * 0.35).min(px(18.));
        let base = GlassStyle {
            refraction_height,
            refraction_amount: refraction_height * 1.4,
            inner_glow_radius: (thickness * 0.35).min(px(16.)),
            ..GlassStyle::default()
        };
        let mut style = match self.variant {
            Variant::Identity => return None,
            Variant::Custom(style) => GlassStyle {
                tint: self.tint.map_or(style.tint, Into::into),
                ..style
            },
            Variant::Regular => GlassStyle {
                blur_radius: px(6.),
                dispersion: 0.15,
                // Measured on iOS 27, by putting glass on gray and on saturated colors.
                brightness: if environment.dark { 0.133 } else { 0.53 },
                contrast: if environment.dark { 0.978 } else { 0.463 },
                highlights: if environment.dark { -0.385 } else { 0. },
                tint: self.tint.map_or(Rgba::default(), Into::into),
                inner_glow: if environment.dark { 0.08 } else { 0.3 },
                rim: white(if environment.dark { 0.24 } else { 0.8 }),
                rim_ambient: 0.15,
                // Glass on iOS has a hairline around it in light apps, and barely any shadow.
                contact_shadow: if environment.dark { 0. } else { 0.2 },
                shadow: 0.012,
                ..base
            },
            Variant::Clear => GlassStyle {
                blur_radius: px(1.),
                dispersion: 0.5,
                brightness: 0.125,
                contrast: 0.95,
                tint: self.tint.map_or(Rgba::default(), Into::into),
                inner_glow: 0.12,
                rim: white(0.5),
                rim_ambient: 0.2,
                ..base
            },
        };
        if !environment.active && !matches!(self.variant, Variant::Custom(_)) {
            style.rim.a *= 0.1;
            style.inner_glow = 0.;
            if environment.dark {
                style.brightness *= 0.7;
            }
        }
        Some(style)
    }
}

/// The outline of a piece of glass.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum GlassShape {
    /// Fully rounded ends. A circle, if the element is square.
    #[default]
    Capsule,
    /// Corners with this radius.
    RoundedRectangle(Pixels),
    /// An upright, regular hexagon with rounded corners of this radius, as wide as the element.
    /// The element should be about 1.1 times as high as it is wide; see
    /// [`hexagon_height`](Self::hexagon_height).
    Hexagon(Pixels),
}

impl GlassShape {
    /// How high a [`Hexagon`](Self::Hexagon) of this width and corner radius is.
    pub fn hexagon_height(width: Pixels, radius: Pixels) -> Pixels {
        // Rounding a corner of 120 degrees cuts off its tip.
        let secant = 2. / 3f32.sqrt();
        width * secant - radius * 2. * (secant - 1.)
    }

    /// Cuts glass into this shape.
    pub(crate) fn cut(self, style: GlassStyle) -> GlassStyle {
        GlassStyle {
            is_hexagon: matches!(self, Self::Hexagon(_)),
            ..style
        }
    }

    pub(crate) fn corner_radii(self, size: Size<Pixels>) -> Corners<Pixels> {
        let largest = size.width.min(size.height) / 2.;
        Corners::all(match self {
            Self::Capsule => largest,
            Self::RoundedRectangle(radius) | Self::Hexagon(radius) => radius.min(largest),
        })
    }
}
