//! Types into fields, as the platform would. The keys are those of macOS.
#![cfg(target_os = "macos")]

use havasu_ui::{
    gpui::{
        AnyWindowHandle, AppContext, HeadlessAppContext, Keystroke, MouseButton, MouseDownEvent,
        MouseMoveEvent, MouseUpEvent, PlatformInput, WindowHandle, point, size,
    },
    prelude::*,
};

struct Form {
    text: SharedString,
    committed: Vec<SharedString>,
    number: i64,
    choice: usize,
    is_multiline: bool,
    is_search: bool,
    /// What was typed, if someone else answers with the text later.
    typed: Option<Vec<SharedString>>,
    is_on: bool,
}

impl Render for Form {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let field = TextField::new("field", "Field", self.text.clone())
            .focused()
            .on_change(cx.listener(|this, text: &SharedString, _, cx| {
                match &mut this.typed {
                    Some(typed) => typed.push(text.clone()),
                    None => this.text = text.clone(),
                }
                cx.notify();
            }));
        div()
            .size_full()
            .child(div().w(px(200.)).h(px(100.)).child(if self.is_multiline {
                field.multiline()
            } else if self.is_search {
                field.capsule()
            } else {
                field.on_commit(cx.listener(|this, text: &SharedString, _, _| {
                    this.committed.push(text.clone());
                }))
            }))
            .child(
                Stepper::new("number", "Number", self.number)
                    .range(0..=100)
                    .step(8)
                    .on_change(cx.listener(|this, number: &i64, _, cx| {
                        this.number = *number;
                        cx.notify();
                    })),
            )
            .child(
                PopUpPicker::new("choice", "Choice", ["One", "Two", "Three"], self.choice)
                    .on_change(cx.listener(|this, choice: &usize, _, cx| {
                        this.choice = *choice;
                        cx.notify();
                    })),
            )
            .child(div().absolute().left(px(200.)).top(px(200.)).child(
                Toggle::new("toggle", "Toggle", self.is_on).on_change(cx.listener(
                    |this, is_on: &bool, _, cx| {
                        this.is_on = *is_on;
                        cx.notify();
                    },
                )),
            ))
    }
}

struct Test {
    cx: HeadlessAppContext,
    window: WindowHandle<Form>,
}

impl Test {
    fn new(text: &'static str, is_multiline: bool) -> Self {
        let mut cx = havasu_ui::headless();
        let window = cx
            .open_window(size(px(300.), px(300.)), move |_, cx| {
                cx.new(|_| Form {
                    text: text.into(),
                    committed: Vec::new(),
                    number: 20,
                    choice: 0,
                    is_multiline,
                    is_search: false,
                    typed: None,
                    is_on: false,
                })
            })
            .expect("the window should open");
        let mut test = Self { cx, window };
        // Focus is only worth anything in the window in front.
        test.update(|window, _| window.activate_window());
        test.draw();
        test
    }

    fn update<R>(&mut self, update: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        self.cx
            .update_window(AnyWindowHandle::from(self.window), |_, window, cx| {
                update(window, cx)
            })
            .expect("the window should be open")
    }

    fn draw(&mut self) {
        for _ in 0..2 {
            self.cx.run_until_parked();
            self.update(|window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
        }
        self.cx.run_until_parked();
    }

    /// Presses keys, such as `cmd-a` or `x`.
    fn press(&mut self, keys: &'static str) {
        for key in keys.split(' ') {
            let keystroke = Keystroke::parse(key).expect("it should be a key");
            self.update(|window, cx| window.dispatch_keystroke(keystroke, cx));
            self.draw();
        }
    }

    fn click(&mut self, x: f32, y: f32) {
        let (position, button) = (point(px(x), px(y)), MouseButton::Left);
        self.update(|window, cx| {
            let down = MouseDownEvent {
                position,
                button,
                click_count: 1,
                ..Default::default()
            };
            let up = MouseUpEvent {
                position,
                button,
                click_count: 1,
                ..Default::default()
            };
            window.dispatch_event(PlatformInput::MouseDown(down), cx);
            window.dispatch_event(PlatformInput::MouseUp(up), cx);
        });
        self.draw();
    }

    /// Clicks with a hand that isn't perfectly still.
    fn click_unsteadily(&mut self, x: f32, y: f32) {
        let button = MouseButton::Left;
        let position = point(px(x), px(y));
        let moved = point(px(x + 1.), px(y));
        self.update(|window, cx| {
            let down = MouseDownEvent {
                position,
                button,
                click_count: 1,
                ..Default::default()
            };
            window.dispatch_event(PlatformInput::MouseDown(down), cx);
        });
        self.draw();
        self.update(|window, cx| {
            let event = MouseMoveEvent {
                position: moved,
                pressed_button: Some(button),
                ..Default::default()
            };
            window.dispatch_event(PlatformInput::MouseMove(event), cx);
        });
        self.draw();
        self.update(|window, cx| {
            let up = MouseUpEvent {
                position: moved,
                button,
                click_count: 1,
                ..Default::default()
            };
            window.dispatch_event(PlatformInput::MouseUp(up), cx);
        });
        self.draw();
    }

    fn form<R>(&mut self, read: impl FnOnce(&Form) -> R) -> R {
        self.window
            .update(&mut self.cx, |form, _, _| read(form))
            .expect("the window should be open")
    }

    fn text(&mut self) -> String {
        self.form(|form| form.text.to_string())
    }
}

#[test]
fn typing_replaces_the_selection() {
    let mut test = Test::new("old", false);
    // The text is selected when the field gets the focus by itself.
    test.press("n e w");
    assert_eq!(test.text(), "new");
    test.press("left backspace");
    assert_eq!(test.text(), "nw");
    test.press("shift-left x");
    assert_eq!(test.text(), "xw");
}

#[test]
fn moves_by_word_and_line() {
    let mut test = Test::new("one two three", false);
    test.press("end alt-left alt-left x");
    assert_eq!(test.text(), "one xtwo three");
    test.press("alt-backspace");
    assert_eq!(test.text(), "one two three");
    test.press("home shift-end delete");
    assert_eq!(test.text(), "");
}

#[test]
fn undoes_and_redoes() {
    let mut test = Test::new("", false);
    test.press("a b c");
    test.press("cmd-a backspace");
    assert_eq!(test.text(), "");
    test.press("cmd-z");
    assert_eq!(test.text(), "abc");
    // What was typed without a pause is one step.
    test.press("cmd-z");
    assert_eq!(test.text(), "");
    test.press("cmd-shift-z cmd-shift-z cmd-z");
    assert_eq!(test.text(), "abc");
}

#[test]
fn commits_once() {
    let mut test = Test::new("a", false);
    test.press("b enter enter");
    assert_eq!(test.form(|form| form.committed.clone()), ["b"]);
    // Escape goes back to what was committed.
    test.press("c escape");
    assert_eq!(test.text(), "b");
    // Leaving the field commits, too.
    test.press("d tab");
    assert_eq!(test.form(|form| form.committed.clone()), ["b", "bd"]);
}

#[test]
fn late_answers_do_not_replace_what_was_typed_since() {
    let mut test = Test::new("", false);
    let answer = |test: &mut Test, text: &'static str| {
        test.window
            .update(&mut test.cx, |form, _, _| {
                form.is_search = true;
                form.typed.get_or_insert_default();
                form.text = text.into();
            })
            .expect("the window should be open");
        test.draw();
    };
    answer(&mut test, "");
    test.press("a b c");
    answer(&mut test, "a");
    test.press("d");
    let last = |test: &mut Test| test.form(|form| form.typed.as_ref()?.last().cloned());
    assert_eq!(last(&mut test).as_deref(), Some("abcd"));
    answer(&mut test, "abcd");
    // This one was never typed.
    answer(&mut test, "other");
    test.press("e");
    assert_eq!(last(&mut test).as_deref(), Some("othere"));
}

#[test]
fn escape_clears_a_search() {
    let mut test = Test::new("", false);
    test.window
        .update(&mut test.cx, |form, _, _| form.is_search = true)
        .expect("the window should be open");
    test.draw();
    test.press("a b escape");
    assert_eq!(test.text(), "");
    test.press("c");
    assert_eq!(test.text(), "c");
}

#[test]
fn does_not_split_graphemes() {
    let mut test = Test::new("a👩‍🚀é", false);
    test.press("end backspace");
    assert_eq!(test.text(), "a👩‍🚀");
    test.press("backspace");
    assert_eq!(test.text(), "a");
}

#[test]
fn moves_between_lines() {
    let mut test = Test::new("first\nsecond", true);
    test.press("cmd-down up x");
    assert_eq!(test.text(), "firstx\nsecond");
    test.press("enter y down z");
    assert_eq!(test.text(), "firstx\ny\nszecond");
}

#[test]
fn steps_to_round_numbers_and_keeps_typed_ones_in_range() {
    let mut test = Test::new("", false);
    // The number's field is below the text field, which is 100 points high.
    test.click(40., 114.);
    test.press("cmd-a 5 0 0 enter");
    assert_eq!(test.form(|form| form.number), 100);
    // The button that decreases is right of the field.
    test.click(85., 114.);
    assert_eq!(test.form(|form| form.number), 96);
}

#[test]
fn picks_from_the_menu() {
    let mut test = Test::new("", false);
    test.click(25., 142.);
    // The menu opens below, and its second item is about 45 points down.
    test.click(40., 203.);
    assert_eq!(test.form(|form| form.choice), 1);
    test.press("a");
    assert_eq!(test.form(|form| form.choice), 1);
}

#[test]
fn flips_a_switch() {
    let mut test = Test::new("", false);
    for (x, is_on) in [(210., true), (240., false), (225., true)] {
        test.click_unsteadily(x, 212.);
        assert_eq!(test.form(|form| form.is_on), is_on);
    }
    test.click(240., 212.);
    assert!(!test.form(|form| form.is_on));
}
