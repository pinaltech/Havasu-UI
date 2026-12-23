//! Holds and drags the controls with a lens. The images end up in `target/snapshots`.
#![cfg(any(target_os = "macos", target_os = "linux"))]

use havasu_ui::{
    gpui::{
        AnyWindowHandle, App, HeadlessAppContext, InputEvent, MouseButton, MouseDownEvent,
        MouseMoveEvent, MouseUpEvent, Pixels, Point, WindowAppearance, point, size,
    },
    prelude::*,
};
use std::time::Duration;

struct Controls {
    is_on: bool,
    value: f32,
    choice: usize,
    section: usize,
    changes: usize,
}

impl Render for Controls {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let environment = Environment::of(window, cx);
        div()
            .relative()
            .size_full()
            .bg(if environment.dark {
                rgb(0x1c1c1e)
            } else {
                rgb(0xf2f2f7)
            })
            .text_color(environment.label())
            .child(div().absolute().left(px(20.)).top(px(20.)).child(
                Toggle::new("switch", "Switch", self.is_on).on_change(cx.listener(
                    |this, is_on: &bool, _, cx| {
                        this.is_on = *is_on;
                        this.changes += 1;
                        cx.notify();
                    },
                )),
            ))
            .child(
                div()
                    .absolute()
                    .left(px(100.))
                    .top(px(23.))
                    .w(px(180.))
                    .child(
                        Slider::new("slider", "Slider", self.value).on_change(cx.listener(
                            |this, value: &f32, _, cx| {
                                this.value = *value;
                                cx.notify();
                            },
                        )),
                    ),
            )
            .child(
                div().absolute().left(px(20.)).top(px(70.)).child(
                    SegmentedPicker::new(
                        "picker",
                        ["General", "Java & Memory", "Advanced"],
                        self.choice,
                    )
                    .control_size(ControlSize::Large)
                    .on_change(cx.listener(|this, choice: &usize, _, cx| {
                        this.choice = *choice;
                        this.changes += 1;
                        cx.notify();
                    })),
                ),
            )
            .child(
                div()
                    .absolute()
                    .left(px(20.))
                    .top(px(125.))
                    .w(px(170.))
                    .child(
                        SidebarList::new("sections", self.section)
                            .item("Overview", Symbol::HEART)
                            .item("Version", Symbol::SHARE)
                            .item("Mods", Symbol::SEARCH)
                            .item("Logs", Symbol::TRASH)
                            .on_change(cx.listener(|this, section: &usize, _, cx| {
                                this.section = *section;
                                this.changes += 1;
                                cx.notify();
                            })),
                    ),
            )
    }
}

struct Test {
    cx: HeadlessAppContext,
    window: AnyWindowHandle,
    controls: Entity<Controls>,
    name: &'static str,
}

impl Test {
    fn new(appearance: WindowAppearance, name: &'static str) -> Self {
        let mut cx = havasu_ui::headless();
        let mut controls = None;
        let window: AnyWindowHandle = cx
            .open_window(size(px(380.), px(280.)), |_, cx| {
                let view = cx.new(|_| Controls {
                    is_on: false,
                    value: 0.5,
                    choice: 0,
                    section: 0,
                    changes: 0,
                });
                controls = Some(view.clone());
                view
            })
            .expect("the window should open")
            .into();
        cx.simulate_window_scale_factor_change(window, 2.);
        cx.simulate_window_appearance_change(window, appearance);
        let mut this = Self {
            cx,
            window,
            controls: controls.expect("it was built"),
            name,
        };
        this.update(|window, _| window.activate_window());
        this.wait(1);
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
            ..Default::default()
        });
        self.send(MouseDownEvent {
            button: MouseButton::Left,
            position,
            click_count: 1,
            ..Default::default()
        });
        self.wait(1);
    }

    fn release(&mut self, position: Point<Pixels>) {
        self.send(MouseUpEvent {
            button: MouseButton::Left,
            position,
            click_count: 1,
            ..Default::default()
        });
        self.wait(1);
    }

    /// Moves the held pointer in small steps, over about 0.15 seconds.
    fn drag(&mut self, from: Point<Pixels>, to: Point<Pixels>) {
        for step in 1..=18 {
            let share = step as f32 / 18.;
            self.send(MouseMoveEvent {
                position: from + (to - from) * share,
                pressed_button: Some(MouseButton::Left),
                ..Default::default()
            });
            self.wait(1);
        }
    }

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

    fn capture(&mut self, name: &str) {
        let image = self
            .cx
            .capture_screenshot(self.window)
            .expect("it should render");
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/snapshots");
        std::fs::create_dir_all(directory).expect("the directory should be writable");
        image
            .save(format!("{directory}/sliding-{}-{name}.png", self.name))
            .expect("the image should be writable");
    }

    fn read<R>(&mut self, f: impl FnOnce(&Controls) -> R) -> R {
        let controls = self.controls.clone();
        self.update(|_, cx| f(controls.read(cx)))
    }
}

/// The knob of the switch while it is off.
const KNOB: Point<Pixels> = point(px(39.), px(32.));

fn at(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}

#[test]
fn everything_can_be_dragged() {
    for (appearance, name) in [
        (WindowAppearance::Dark, "dark"),
        (WindowAppearance::Light, "light"),
    ] {
        let mut test = Test::new(appearance, name);
        test.capture("0-rest");

        test.press(KNOB);
        test.wait(40);
        test.capture("1-switch-held");
        test.drag(KNOB, at(50., 32.));
        test.capture("2-switch-middle");
        test.drag(at(50., 32.), at(200., 32.));
        assert_eq!(test.read(|it| it.changes), 0, "it is still held");
        test.release(at(200., 32.));
        assert_eq!(test.read(|it| (it.is_on, it.changes)), (true, 1));
        test.wait(80);
        test.capture("3-switch-on");

        test.press(at(190., 32.));
        test.drag(at(190., 32.), at(230., 32.));
        test.capture("4-slider-moving");
        test.wait(40);
        test.capture("5-slider-held");
        let value = test.read(|it| it.value);
        assert!((value - (0.5 + 40. / 154.)).abs() < 0.01, "{value}");
        test.release(at(230., 32.));
        test.wait(80);

        test.press(at(60., 84.));
        test.drag(at(60., 84.), at(120., 84.));
        test.capture("6-picker-moving");
        test.drag(at(120., 84.), at(180., 84.));
        test.wait(40);
        test.capture("7-picker-held");
        test.release(at(180., 84.));
        assert_eq!(test.read(|it| (it.choice, it.changes)), (1, 2));
        test.wait(80);

        test.press(at(80., 141.));
        test.drag(at(80., 141.), at(80., 192.));
        test.capture("8-list-moving");
        test.drag(at(80., 192.), at(80., 209.));
        test.wait(40);
        test.capture("9-list-held");
        test.release(at(80., 209.));
        assert_eq!(test.read(|it| (it.section, it.changes)), (2, 3));
        test.wait(80);
        test.capture("end");
    }
}

#[test]
fn a_click_still_works() {
    let mut test = Test::new(WindowAppearance::Dark, "click");
    let mut click = |position, expected| {
        test.press(position);
        test.release(position);
        assert_eq!(
            test.read(|it| (it.is_on, it.choice, it.section, it.changes)),
            expected
        );
    };
    click(KNOB, (true, 0, 0, 1));
    click(KNOB, (false, 0, 0, 2));
    click(at(180., 84.), (false, 1, 0, 3));
    click(at(180., 84.), (false, 1, 0, 3));
    click(at(80., 243.), (false, 1, 3, 4));
    // On the slider, a click brings the knob to the pointer.
    test.press(at(267., 32.));
    test.release(at(267., 32.));
    assert_eq!(test.read(|it| it.value), 1.);
}

#[test]
fn a_switch_dragged_back_does_not_change() {
    let mut test = Test::new(WindowAppearance::Dark, "back");
    test.press(KNOB);
    test.drag(KNOB, at(70., 32.));
    test.drag(at(70., 32.), KNOB);
    test.release(KNOB);
    assert_eq!(test.read(|it| (it.is_on, it.changes)), (false, 0));
}
