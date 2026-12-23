//! Renders the calculator offscreen, with the real renderer and fonts, and checks it against
//! colors measured on macOS 27's own calculator. The images end up in `target/snapshots`.
#![cfg(target_os = "macos")]

use calculator::{
    CalculatorView,
    engine::{Key, Operator},
};
use havasu_ui::gpui::{
    AnyWindowHandle, App, AppContext, Empty, HeadlessAppContext, InputEvent, Modifiers,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Window,
    WindowAppearance, point, px, size,
};
use image::RgbaImage;
use std::time::Duration;

struct Calculator {
    cx: HeadlessAppContext,
    window: AnyWindowHandle,
}

impl Calculator {
    /// Opens a calculator that shows `8×5`.
    fn open(scale: f32, is_active: bool) -> Self {
        let mut cx = havasu_ui::headless();
        let window: AnyWindowHandle = cx
            .open_window(size(px(230.), px(408.)), |window, cx| {
                let content = CalculatorView::build(window, cx);
                content.update(cx, |calculator, cx| {
                    for key in [
                        Key::Digit(8),
                        Key::Operator(Operator::Multiply),
                        Key::Digit(5),
                    ] {
                        calculator.press(key, cx);
                    }
                });
                cx.new(|cx| calculator::window().frame(content, window, cx))
            })
            .expect("the window should open")
            .into();
        cx.simulate_window_scale_factor_change(window, scale);
        cx.simulate_window_appearance_change(window, WindowAppearance::Dark);
        let mut this = Self { cx, window };
        if is_active {
            this.update(|window, _| window.activate_window());
        }
        this.cx.run_until_parked();
        this
    }

    fn update<R>(&mut self, f: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        self.cx
            .update_window(self.window, |_, window, cx| f(window, cx))
            .expect("the window should be open")
    }

    fn send(&mut self, event: impl InputEvent) {
        let event = event.to_platform_input();
        self.update(|window, cx| window.dispatch_event(event, cx));
    }

    fn press(&mut self, position: Point<Pixels>) {
        self.send(MouseMoveEvent {
            position,
            pressed_button: None,
            modifiers: Modifiers::default(),
        });
        self.send(MouseDownEvent {
            button: MouseButton::Left,
            position,
            click_count: 1,
            ..Default::default()
        });
    }

    fn drag_to(&mut self, position: Point<Pixels>) {
        self.send(MouseMoveEvent {
            position,
            pressed_button: Some(MouseButton::Left),
            ..Default::default()
        });
    }

    fn release(&mut self, position: Point<Pixels>) {
        self.send(MouseUpEvent {
            button: MouseButton::Left,
            position,
            click_count: 1,
            ..Default::default()
        });
    }

    /// Lets animations play, frame by frame.
    fn wait(&mut self, frames: usize) {
        for _ in 0..frames {
            self.cx.advance_clock(Duration::from_millis(8));
            self.update(|window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
            self.cx.run_until_parked();
        }
    }

    /// Takes a picture of the window in front of a black desktop.
    fn capture(&mut self, name: &str) -> RgbaImage {
        let mut image = self
            .cx
            .capture_screenshot(self.window)
            .expect("the window should render");
        for pixel in image.pixels_mut() {
            pixel.0[3] = 255;
        }
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/snapshots");
        std::fs::create_dir_all(directory).expect("the directory should be writable");
        image
            .save(format!("{directory}/{name}.png"))
            .expect("the image should be writable");
        image
    }
}

#[track_caller]
fn assert_color(image: &RgbaImage, x: u32, y: u32, expected: [u8; 3]) {
    let actual = image.get_pixel(x, y).0;
    let is_close = expected
        .iter()
        .zip(actual)
        .all(|(&a, b)| a.abs_diff(b) <= 6);
    assert!(
        is_close,
        "expected {expected:?} at {x}, {y}, but got {actual:?}"
    );
}

/// The middle of the 8 key.
const EIGHT: Point<Pixels> = point(px(88.), px(211.));

#[test]
fn looks_like_the_original() {
    let image = Calculator::open(1., true).capture("calculator");
    assert_color(&image, 5, 200, [33, 32, 38]);
    assert_color(&image, 34, 172, [141, 140, 146]);
    assert_color(&image, 88, 195, [102, 101, 107]);
    assert_color(&image, 180, 157, [255, 148, 6]);
    Calculator::open(2., true).capture("calculator@2x");
}

#[test]
fn looks_like_the_original_when_inactive() {
    let image = Calculator::open(1., false).capture("calculator-inactive");
    assert_color(&image, 34, 172, [78, 77, 82]);
    assert_color(&image, 88, 195, [70, 69, 75]);
    assert_color(&image, 180, 157, [78, 77, 82]);
}

#[test]
fn a_dragged_key_swells_and_leans_over_its_neighbors() {
    let mut calculator = Calculator::open(2., true);
    let before = calculator.capture("drag-0-before");
    let brightness =
        |image: &RgbaImage, x: u32, y: u32| i32::from(image.get_pixel(x * 2, y * 2).0[1]);

    calculator.press(EIGHT);
    calculator.wait(60);
    let pressed = calculator.capture("drag-1-pressed");
    // Just above the key, where only the window was, and on the key itself.
    assert!(brightness(&pressed, 88, 184) > brightness(&before, 88, 184) + 60);
    assert!(brightness(&pressed, 88, 195) > brightness(&before, 88, 195) + 40);

    // On the key, the pointer takes only the light along.
    calculator.drag_to(EIGHT + point(px(15.), px(0.)));
    calculator.wait(60);
    calculator.capture("drag-2-on-the-key");

    let far_away = EIGHT + point(px(600.), px(0.));
    calculator.drag_to(far_away);
    calculator.wait(60);
    let dragged = calculator.capture("drag-3-dragged");
    // The key now covers this part of the 9.
    let change = |x| brightness(&dragged, x, 211) - brightness(&before, x, 211);
    assert!(change(119) > 30, "the 9 changed by {}", change(119));
    assert_eq!(change(122), 0, "only its edge should be covered");

    calculator.release(far_away);
    calculator.wait(22);
    calculator.capture("drag-4-released");
    calculator.wait(300);
    let after = calculator.capture("drag-5-after");
    assert!(before == after, "the key should return to its exact shape");
}

#[test]
fn clicking_a_key_types_it_but_dragging_away_does_not() {
    let mut calculator = Calculator::open(1., true);
    let before = calculator.capture("click-before");
    calculator.press(EIGHT);
    calculator.wait(3);
    calculator.release(EIGHT + point(px(0.), px(150.)));
    calculator.wait(300);
    assert!(before == calculator.capture("click-cancelled"));

    calculator.press(EIGHT);
    calculator.wait(3);
    calculator.release(EIGHT);
    calculator.wait(300);
    assert!(before != calculator.capture("click-typed"));
}

#[test]
fn a_drag_is_the_same_after_switching_to_another_window_and_back() {
    let mut calculator = Calculator::open(1., true);
    let other = calculator
        .cx
        .open_window(size(px(100.), px(100.)), |_, cx| cx.new(|_| Empty))
        .expect("the window should open");
    calculator.update(|window, _| window.activate_window());
    calculator.wait(30);
    let mut drag = |name: &str| {
        calculator.press(EIGHT);
        calculator.drag_to(EIGHT + point(px(60.), px(0.)));
        calculator.wait(8);
        let moving = calculator.capture(&format!("focus-{name}-moving"));
        calculator.wait(60);
        let held = calculator.capture(&format!("focus-{name}-held"));
        calculator.release(EIGHT + point(px(60.), px(0.)));
        calculator.wait(300);

        calculator
            .cx
            .update_window(other.into(), |_, window, _| window.activate_window())
            .expect("the window should be open");
        calculator.wait(30);
        assert!(!calculator.update(|window, _| window.is_window_active()));
        calculator.update(|window, _| window.activate_window());
        calculator.wait(30);
        (moving, held)
    };
    assert!(drag("before") == drag("after"));
}
