//! SF Symbols, drawn by AppKit.

use gpui::{DevicePixels, FontWeight, Pixels, Size, px, size};
use objc2::rc::Retained;
use objc2_app_kit::{NSGraphicsContext, NSImage, NSImageSymbolConfiguration, NSImageSymbolScale};
use objc2_core_graphics::{CGBitmapContextCreate, CGColorSpace, CGContext, CGImageAlphaInfo};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::{cell::RefCell, collections::HashMap};

type SymbolKey = (&'static str, u32, u32);

thread_local! {
    /// Symbols are measured on every layout, and looking one up takes AppKit a while.
    static IMAGES: RefCell<HashMap<SymbolKey, Option<Retained<NSImage>>>> = RefCell::default();
}

fn image(name: &'static str, point_size: Pixels, weight: FontWeight) -> Option<Retained<NSImage>> {
    let key = (name, f32::from(point_size).to_bits(), weight.0.to_bits());
    IMAGES.with_borrow_mut(|images| {
        images
            .entry(key)
            .or_insert_with(|| {
                let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
                    &NSString::from_str(name),
                    None,
                )?;
                let configuration =
                    NSImageSymbolConfiguration::configurationWithPointSize_weight_scale(
                        f32::from(point_size).into(),
                        appkit_weight(weight),
                        NSImageSymbolScale::Medium,
                    );
                image.imageWithSymbolConfiguration(&configuration)
            })
            .clone()
    })
}

pub fn exists(name: &'static str) -> bool {
    image(name, px(13.), FontWeight::NORMAL).is_some()
}

pub fn measure(name: &'static str, point_size: Pixels, weight: FontWeight) -> Option<Size<Pixels>> {
    let NSSize { width, height } = image(name, point_size, weight)?.size();
    Some(size(px(width as f32), px(height as f32)))
}

/// Draws a symbol into a coverage mask of `size`.
pub fn rasterize(
    name: &'static str,
    point_size: Pixels,
    weight: FontWeight,
    size: Size<DevicePixels>,
) -> anyhow::Result<Vec<u8>> {
    let image = image(name, point_size, weight)
        .ok_or_else(|| anyhow::anyhow!("there is no such SF Symbol"))?;
    let (width, height) = (size.width.0 as usize, size.height.0 as usize);
    // AppKit doesn't draw into contexts that have only alpha, so throw the colors away later.
    let color_space = CGColorSpace::new_device_rgb()
        .ok_or_else(|| anyhow::anyhow!("couldn't create a color space"))?;
    let mut pixels = vec![[0u8; 4]; width * height];
    // SAFETY: `pixels` has four bytes for each pixel, and outlives the context.
    let context = unsafe {
        CGBitmapContextCreate(
            pixels.as_mut_ptr().cast(),
            width,
            height,
            8,
            width * 4,
            Some(&color_space),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
    }
    .ok_or_else(|| anyhow::anyhow!("couldn't create a bitmap"))?;
    CGContext::set_should_antialias(Some(&context), true);

    NSGraphicsContext::saveGraphicsState_class();
    NSGraphicsContext::setCurrentContext(Some(
        &NSGraphicsContext::graphicsContextWithCGContext_flipped(&context, false),
    ));
    image.drawInRect(NSRect::new(
        NSPoint::new(0., 0.),
        NSSize::new(width as f64, height as f64),
    ));
    NSGraphicsContext::restoreGraphicsState_class();
    drop(context);
    Ok(pixels.into_iter().map(|[.., alpha]| alpha).collect())
}

/// AppKit's weights are not evenly spaced, so interpolate between the documented ones.
fn appkit_weight(weight: FontWeight) -> f64 {
    const WEIGHTS: [(f32, f64); 9] = [
        (100., -0.8),
        (200., -0.6),
        (300., -0.4),
        (400., 0.),
        (500., 0.23),
        (600., 0.3),
        (700., 0.4),
        (800., 0.56),
        (900., 0.62),
    ];
    let weight = weight.0.clamp(100., 900.);
    let index = (((weight - 100.) / 100.) as usize).min(WEIGHTS.len() - 2);
    let ((start, low), (_, high)) = (WEIGHTS[index], WEIGHTS[index + 1]);
    low + (high - low) * f64::from((weight - start) / 100.)
}
