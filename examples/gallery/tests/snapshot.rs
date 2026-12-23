//! Renders the gallery offscreen. The images end up in `target/snapshots`.
#![cfg(any(target_os = "macos", target_os = "linux"))]

use gallery::Gallery;
use havasu_ui::gpui::{AnyWindowHandle, AppContext, WindowAppearance, px, size};

#[test]
fn renders_in_light_and_dark() {
    for (appearance, name) in [
        (WindowAppearance::Dark, "gallery-dark"),
        (WindowAppearance::Light, "gallery-light"),
    ] {
        let mut cx = havasu_ui::headless();
        let window: AnyWindowHandle = cx
            .open_window(size(px(760.), px(600.)), |window, cx| {
                let content = Gallery::build(cx);
                cx.new(|cx| gallery::window().frame(content, window, cx))
            })
            .expect("the window should open")
            .into();
        cx.simulate_window_appearance_change(window, appearance);
        cx.update_window(window, |_, window, _| window.activate_window())
            .expect("the window should be open");
        cx.run_until_parked();
        let image = cx.capture_screenshot(window).expect("it should render");
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/snapshots");
        std::fs::create_dir_all(directory).expect("the directory should be writable");
        image
            .save(format!("{directory}/{name}.png"))
            .expect("the image should be writable");
        let first = image.get_pixel(0, 0);
        assert!(
            image.pixels().any(|pixel| pixel != first),
            "it should not be blank"
        );
    }
}
