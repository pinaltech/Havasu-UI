//! Renders the music player offscreen. The images end up in `target/snapshots`.
#![cfg(any(target_os = "macos", target_os = "linux"))]

use havasu_ui::gpui::{AnyWindowHandle, AppContext, WindowAppearance, px, size};
use music::{Music, Page};

#[test]
fn renders_home_in_the_dark() {
    render(WindowAppearance::Dark, Page::Home, "music-dark");
}

#[test]
fn renders_home_in_the_light() {
    render(WindowAppearance::Light, Page::Home, "music-light");
}

#[test]
fn renders_favorites() {
    render(WindowAppearance::Dark, Page::Favorites, "music-favorites");
}

#[test]
fn renders_sound_in_the_dark() {
    render(WindowAppearance::Dark, Page::Sound, "music-sound-dark");
}

#[test]
fn renders_sound_in_the_light() {
    render(WindowAppearance::Light, Page::Sound, "music-sound-light");
}

fn render(appearance: WindowAppearance, page: Page, name: &str) {
    let mut cx = havasu_ui::headless();
    let window: AnyWindowHandle = cx
        .open_window(size(px(1080.), px(740.)), |window, cx| {
            let content = Music::build(cx);
            content.update(cx, |music, cx| music.show(page, cx));
            cx.new(|cx| music::window().frame(content, window, cx))
        })
        .expect("the window should open")
        .into();
    cx.simulate_window_appearance_change(window, appearance);
    cx.update_window(window, |_, window, _| window.activate_window())
        .expect("the window should be open");
    cx.run_until_parked();
    // The artwork starts loading when it is first painted.
    cx.capture_screenshot(window).expect("it should render");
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
