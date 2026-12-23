//! Puts glass on different colors, and compares it with screenshots of SwiftUI's on iOS 27.
#![cfg(target_os = "macos")]

use havasu_ui::{
    gpui::{AnyWindowHandle, AppContext, WindowAppearance, size},
    prelude::*,
};

const SIDE: f32 = 80.;

/// The color behind the glass, and that of regular glass in a dark and in a light app, and of
/// clear glass, which is the same in both.
const COLORS: [[[u8; 3]; 4]; 11] = [
    [[0; 3], [34; 3], [135; 3], [32; 3]],
    [[32; 3], [64; 3], [150; 3], [62; 3]],
    [[64; 3], [90; 3], [166; 3], [93; 3]],
    [[102; 3], [118; 3], [184; 3], [129; 3]],
    [[140; 3], [142; 3], [201; 3], [166; 3]],
    [[191; 3], [166; 3], [225; 3], [214; 3]],
    [[255; 3], [185; 3], [253; 3], [255; 3]],
    [[255, 0, 0], [255, 20, 20], [255, 113, 113], [255, 26, 26]],
    [[0, 255, 0], [0, 233, 0], [57, 255, 54], [13, 255, 13]],
    [[0, 0, 255], [28, 30, 255], [125, 129, 255], [30, 30, 255]],
    [
        [255, 148, 10],
        [247, 139, 0],
        [255, 198, 77],
        [255, 172, 26],
    ],
];

struct Swatches;

impl Render for Swatches {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let swatch = |index: usize, column: usize, glass: Glass| {
            let [r, g, b] = COLORS[index][0].map(u32::from);
            div()
                .flex()
                .size(px(SIDE))
                .items_center()
                .justify_center()
                .bg(rgb(r << 16 | g << 8 | b))
                .child(div().size(px(56.)).glass_effect(
                    ("glass", index * 2 + column),
                    glass,
                    GlassShape::Capsule,
                ))
        };
        div().children((0..COLORS.len()).map(|index| {
            div()
                .flex()
                .child(swatch(index, 0, Glass::regular()))
                .child(swatch(index, 1, Glass::clear()))
        }))
    }
}

#[test]
fn glass_has_the_same_colors_as_on_ios() {
    for (appearance, regular) in [(WindowAppearance::Dark, 1), (WindowAppearance::Light, 2)] {
        let mut cx = havasu_ui::headless();
        let window: AnyWindowHandle = cx
            .open_window(size(px(SIDE * 2.), px(SIDE * 11.)), |_, cx| {
                cx.new(|_| Swatches)
            })
            .expect("the window should open")
            .into();
        cx.simulate_window_appearance_change(window, appearance);
        cx.update_window(window, |_, window, _| window.activate_window())
            .expect("the window should be open");
        cx.run_until_parked();
        let image = cx.capture_screenshot(window).expect("it should render");
        let scale = image.width() as f32 / (SIDE * 2.);
        for (index, row) in COLORS.iter().enumerate() {
            for (column, expected) in [(0, row[regular]), (1, row[3])] {
                let center = |index: usize| ((index as f32 + 0.5) * SIDE * scale) as u32;
                let actual = image.get_pixel(center(column), center(index)).0;
                let is_close = expected
                    .iter()
                    .zip(actual)
                    .all(|(a, b)| a.abs_diff(b) <= 22);
                assert!(
                    is_close,
                    "{appearance:?}: on {:?} it should be {expected:?}, not {actual:?}",
                    row[0]
                );

                // There is hardly any shadow, even where it would be darkest.
                let below = center(index) + (31. * scale) as u32;
                let shaded = image.get_pixel(center(column), below).0;
                assert!(
                    row[0].iter().zip(shaded).all(|(a, b)| a.abs_diff(b) <= 4),
                    "{appearance:?}: below the glass, {:?} became {shaded:?}",
                    row[0]
                );
            }
        }
    }
}
