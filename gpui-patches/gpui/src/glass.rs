// Added by HavasuUI; not part of the original GPUI. Licensed under Apache-2.0.
//! HavasuUI addition: a glass primitive that refracts and blurs whatever was painted beneath it.
//!
//! Everything else in GPUI draws on top of the frame without being able to see it. A [`Glass`]
//! instead makes the renderer snapshot the frame so far, and samples that snapshot through a
//! lens shaped like the element.

use crate::{
    Bounds, ContentMask, Corners, DrawOrder, Pixels, Point, Primitive, Rgba, ScaledPixels,
    TransformationMatrix, px, size,
};

/// How a piece of glass bends, tints and lights what is behind it. Lengths are logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassStyle {
    /// Radius of the backdrop blur.
    pub blur_radius: Pixels,
    /// Width of the curved band along the edge that bends light. The middle is flat.
    pub refraction_height: Pixels,
    /// How far inwards the very edge samples the backdrop. Negative values show what is outside
    /// instead, like the lens under a finger does on iOS.
    pub refraction_amount: Pixels,
    /// How much larger the backdrop looks through the glass, around its center. 1 leaves it as
    /// it is.
    pub magnification: f32,
    /// How much the refraction differs between red and blue, from 0 to 1.
    pub dispersion: f32,
    /// Saturation applied to the backdrop. 1 leaves it unchanged.
    pub saturation: f32,
    /// Together with the next two, how bright the backdrop is through the glass. Where its
    /// luminance is `l`, the color changes until that is `brightness + contrast * l +
    /// highlights * l * l`. Colors keep their hue this way, however bright they get.
    pub brightness: f32,
    /// See [`Self::brightness`]. 1 leaves the backdrop unchanged.
    pub contrast: f32,
    /// See [`Self::brightness`]. Negative values dim only what is bright.
    pub highlights: f32,
    /// Composited over the backdrop.
    pub tint: Rgba,
    /// Opacity of the soft light along the inside of the top and bottom edges.
    pub inner_glow: f32,
    /// How far the inner light reaches.
    pub inner_glow_radius: Pixels,
    /// Color of the bright line along the edge. Its alpha is the line's peak opacity.
    pub rim: Rgba,
    /// Thickness of the rim line.
    pub rim_width: Pixels,
    /// The rim's opacity where it faces away from the light, relative to its peak.
    pub rim_ambient: f32,
    /// Direction the light comes from, in radians clockwise from straight up. The rim lights
    /// both ends of this axis, because light entering the glass also leaves it.
    pub light_angle: f32,
    /// Opacity of the soft drop shadow.
    pub shadow: f32,
    /// Radius of the soft drop shadow.
    pub shadow_radius: Pixels,
    /// Vertical offset of the soft drop shadow.
    pub shadow_offset: Pixels,
    /// Opacity of the tight dark line where the glass meets the surface beneath it.
    pub contact_shadow: f32,
    /// Opacity of the whole piece.
    pub opacity: f32,
    /// Whether it is an upright hexagon rather than a rounded rectangle.
    pub is_hexagon: bool,
}

impl Default for GlassStyle {
    fn default() -> Self {
        Self {
            blur_radius: px(8.),
            refraction_height: px(10.),
            refraction_amount: px(14.),
            magnification: 1.,
            dispersion: 0.,
            saturation: 1.,
            brightness: 0.,
            contrast: 1.,
            highlights: 0.,
            tint: Rgba::default(),
            inner_glow: 0.,
            inner_glow_radius: px(6.),
            rim: Rgba { r: 1., g: 1., b: 1., a: 0.3 },
            rim_width: px(1.),
            rim_ambient: 0.3,
            light_angle: 0.,
            shadow: 0.,
            shadow_radius: px(12.),
            shadow_offset: px(4.),
            contact_shadow: 0.,
            opacity: 1.,
            is_hexagon: false,
        }
    }
}

/// How a piece of glass is currently pushed out of shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassDeform {
    /// Scale along [`Self::angle`] and across it, around the center.
    pub stretch: [f32; 2],
    /// Direction of the stretch, in radians clockwise from the x axis.
    pub angle: f32,
    /// Moves the whole piece.
    pub offset: Point<Pixels>,
    /// Where the light under the pointer is, relative to the center of its undeformed bounds.
    pub touch: Point<Pixels>,
    /// Opacity of white light spread evenly over the glass.
    pub light: f32,
    /// Opacity of the additional light under the touch.
    pub glow: f32,
    /// Radius of the light under the touch.
    pub glow_radius: Pixels,
}

impl Default for GlassDeform {
    fn default() -> Self {
        Self {
            stretch: [1., 1.],
            angle: 0.,
            offset: Point::default(),
            touch: Point::default(),
            light: 0.,
            glow: 0.,
            glow_radius: px(1.),
        }
    }
}

impl GlassDeform {
    /// The 2x2 stretch matrix, row-major. It is symmetric.
    fn matrix(&self) -> [[f32; 2]; 2] {
        let (sin, cos) = self.angle.sin_cos();
        let [along, across] = self.stretch;
        let xy = (along - across) * sin * cos;
        [
            [along * cos * cos + across * sin * sin, xy],
            [xy, along * sin * sin + across * cos * cos],
        ]
    }

    /// The affine part of the deformation around `center`, for content that moves with the
    /// glass, such as a label.
    pub fn content_transformation(
        &self,
        center: Point<Pixels>,
        scale_factor: f32,
    ) -> TransformationMatrix {
        let [[xx, xy], [yx, yy]] = self.matrix();
        let shift = self.offset;
        let center = [f32::from(center.x) * scale_factor, f32::from(center.y) * scale_factor];
        TransformationMatrix {
            rotation_scale: [[xx, xy], [yx, yy]],
            translation: [
                center[0] - xx * center[0] - xy * center[1] + f32::from(shift.x) * scale_factor,
                center[1] - yx * center[0] - yy * center[1] + f32::from(shift.y) * scale_factor,
            ],
        }
    }

    /// Bounds that contain `bounds` once deformed.
    pub fn deformed_bounds(&self, bounds: Bounds<Pixels>) -> Bounds<Pixels> {
        let [[xx, xy], [yx, yy]] = self.matrix();
        let half = bounds.size / 2.;
        let half_width = half.width * xx.abs() + half.height * xy.abs();
        let half_height = half.width * yx.abs() + half.height * yy.abs();
        let center = bounds.center() + self.offset;
        Bounds::centered_at(center, size(half_width * 2., half_height * 2.))
    }
}

/// The GPU instance of a piece of glass.
///
/// Laid out as fourteen groups of four 32-bit values, so that Metal, HLSL and WGSL all agree on
/// it without padding. Lengths are device pixels.
#[derive(Copy, Clone, Debug)]
#[repr(C)]
#[expect(missing_docs)]
pub struct Glass {
    pub order: DrawOrder,
    /// 1 for an upright hexagon, whose corners all have the radius of the top left one. Its flat
    /// sides are as far apart as the bounds are wide. 0 for a rounded rectangle.
    pub outline: u32,
    pub opacity: f32,
    pub magnification: f32,
    /// The undeformed shape.
    pub bounds: Bounds<ScaledPixels>,
    /// What the deformed shape can cover, without its shadow.
    pub extent: Bounds<ScaledPixels>,
    pub content_mask: ContentMask<ScaledPixels>,
    pub corner_radii: Corners<ScaledPixels>,
    /// Red, green, blue, alpha. Not premultiplied.
    pub tint: [f32; 4],
    pub rim: [f32; 4],
    /// Blur radius, refraction height, refraction amount, dispersion.
    pub optics: [f32; 4],
    /// Saturation, brightness, inner glow, inner glow radius.
    pub tone: [f32; 4],
    /// Rim width, rim ambient, x and y of the direction towards the light.
    pub light: [f32; 4],
    /// Shadow, shadow radius, shadow offset, contact shadow.
    pub shadow: [f32; 4],
    /// x and y relative to the center, glow, glow radius.
    pub touch: [f32; 4],
    /// The inverse of the stretch: xx, xy, yy. Then the even light.
    pub inverse_stretch: [f32; 4],
    /// Offset x and y, contrast, highlights.
    pub shift: [f32; 4],
}

impl Glass {
    pub(crate) fn new(
        bounds: Bounds<Pixels>,
        corner_radii: Corners<Pixels>,
        style: &GlassStyle,
        deform: &GlassDeform,
        content_mask: ContentMask<ScaledPixels>,
        opacity: f32,
        scale_factor: f32,
    ) -> Self {
        let scale = |length: Pixels| f32::from(length) * scale_factor;
        let color = |color: Rgba| [color.r, color.g, color.b, color.a];
        let [[xx, xy], [_, yy]] = deform.matrix();
        let determinant = (xx * yy - xy * xy).max(1e-6);
        let (light_x, light_y) = style.light_angle.sin_cos();
        Self {
            order: 0,
            outline: u32::from(style.is_hexagon),
            opacity: opacity * style.opacity,
            magnification: style.magnification.max(0.1),
            bounds: bounds.scale(scale_factor),
            extent: deform.deformed_bounds(bounds).scale(scale_factor),
            content_mask,
            corner_radii: corner_radii
                .clamp_radii_for_quad_size(bounds.size)
                .scale(scale_factor),
            tint: color(style.tint),
            rim: color(style.rim),
            optics: [
                scale(style.blur_radius),
                scale(style.refraction_height).max(1e-3),
                scale(style.refraction_amount),
                style.dispersion,
            ],
            tone: [
                style.saturation,
                style.brightness,
                style.inner_glow,
                scale(style.inner_glow_radius).max(1e-3),
            ],
            light: [scale(style.rim_width).max(1e-3), style.rim_ambient, light_x, -light_y],
            shadow: [
                style.shadow,
                scale(style.shadow_radius).max(1e-3),
                scale(style.shadow_offset),
                style.contact_shadow,
            ],
            touch: [
                scale(deform.touch.x),
                scale(deform.touch.y),
                deform.glow,
                scale(deform.glow_radius).max(1e-3),
            ],
            inverse_stretch: [yy / determinant, -xy / determinant, xx / determinant, deform.light],
            shift: [
                scale(deform.offset.x),
                scale(deform.offset.y),
                style.contrast,
                style.highlights,
            ],
        }
    }
}

impl From<Glass> for Primitive {
    fn from(glass: Glass) -> Self {
        Primitive::Glass(glass)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::point;

    #[test]
    fn instance_layout_has_no_padding() {
        assert_eq!(std::mem::size_of::<Glass>(), 14 * 16);
    }

    #[test]
    fn content_follows_the_center_of_the_glass() {
        let deform = GlassDeform {
            stretch: [1.2, 0.9],
            angle: 0.7,
            offset: point(px(3.), px(-2.)),
            ..Default::default()
        };
        let center = point(px(40.), px(60.));
        let moved = deform.content_transformation(center, 1.).apply(center);
        assert!(f32::from(moved.x - px(43.)).abs() < 1e-3);
        assert!(f32::from(moved.y - px(58.)).abs() < 1e-3);
    }

    #[test]
    fn extent_contains_a_stretched_shape() {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(48.), px(48.)));
        let deform = GlassDeform {
            stretch: [1.25, 0.9],
            offset: point(px(10.), px(0.)),
            ..Default::default()
        };
        let extent = deform.deformed_bounds(bounds);
        assert_eq!(extent.right(), px(24. + 30. + 10.));
        assert_eq!(extent.left(), px(24. - 30. + 10.));
    }
}
