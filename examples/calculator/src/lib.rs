//! A copy of the macOS calculator, to see how close HavasuUI's glass gets to Apple's.

pub mod engine;

use engine::{Calculator, Key, Operator};
use havasu_ui::{
    gpui::{FocusHandle, FontWeight, GlassStyle, Hsla, KeyDownEvent, Pixels, Rgba, SharedString},
    prelude::*,
};

const KEY: Pixels = px(48.);
const GAP: Pixels = px(6.);
const MARGIN: Pixels = px(10.);

/// The calculator's window, without its content.
pub fn window() -> GlassWindow {
    GlassWindow::new("Calculator")
        .size(230., 408.)
        .resizable(false)
        .traffic_light_position(px(12.), px(12.))
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Digit,
    Function,
    Operator,
}

#[derive(Clone, Copy)]
enum Face {
    Text(&'static str),
    Icon(Symbol, &'static str),
}

use Face::{Icon, Text};

const KEYS: [[(Face, Key, Kind); 4]; 5] = [
    [
        (
            Icon(Symbol::DELETE_LEFT, "Delete"),
            Key::Delete,
            Kind::Function,
        ),
        (Text("C"), Key::Clear, Kind::Function),
        (
            Icon(Symbol::PERCENT, "Percent"),
            Key::Percent,
            Kind::Function,
        ),
        operator(Symbol::DIVIDE, "Divide", Operator::Divide),
    ],
    [
        digit("7", 7),
        digit("8", 8),
        digit("9", 9),
        operator(Symbol::MULTIPLY, "Multiply", Operator::Multiply),
    ],
    [
        digit("4", 4),
        digit("5", 5),
        digit("6", 6),
        operator(Symbol::MINUS, "Subtract", Operator::Subtract),
    ],
    [
        digit("1", 1),
        digit("2", 2),
        digit("3", 3),
        operator(Symbol::PLUS, "Add", Operator::Add),
    ],
    [
        (
            Icon(Symbol::PLUS_MINUS, "Change sign"),
            Key::Negate,
            Kind::Digit,
        ),
        digit("0", 0),
        (Text("."), Key::Point, Kind::Digit),
        (Icon(Symbol::EQUAL, "Equals"), Key::Equals, Kind::Operator),
    ],
];

const fn digit(face: &'static str, digit: u8) -> (Face, Key, Kind) {
    (Text(face), Key::Digit(digit), Kind::Digit)
}

const fn operator(symbol: Symbol, name: &'static str, operator: Operator) -> (Face, Key, Kind) {
    (Icon(symbol, name), Key::Operator(operator), Kind::Operator)
}

/// The key that a press on the keyboard stands for.
fn key_for(event: &KeyDownEvent) -> Option<Key> {
    if event.keystroke.modifiers.platform || event.keystroke.modifiers.control {
        return None;
    }
    match event.keystroke.key.as_str() {
        "enter" => return Some(Key::Equals),
        "backspace" => return Some(Key::Delete),
        "escape" => return Some(Key::Clear),
        _ => {}
    }
    let typed = event
        .keystroke
        .key_char
        .as_deref()
        .unwrap_or(&event.keystroke.key);
    let mut characters = typed.chars();
    let (Some(character), None) = (characters.next(), characters.next()) else {
        return None;
    };
    Some(match character {
        '0'..='9' => Key::Digit(character as u8 - b'0'),
        '.' | ',' => Key::Point,
        '+' => Key::Operator(Operator::Add),
        '-' => Key::Operator(Operator::Subtract),
        '*' | 'x' => Key::Operator(Operator::Multiply),
        '/' => Key::Operator(Operator::Divide),
        '%' => Key::Percent,
        '=' => Key::Equals,
        'c' => Key::Clear,
        _ => return None,
    })
}

/// The material of a key, matched to screenshots of the original.
fn key_glass(kind: Kind, environment: &Environment) -> Glass {
    let white = |alpha| Rgba {
        r: 1.,
        g: 1.,
        b: 1.,
        a: alpha,
    };
    let shade = |dark: u32, light: u32| Rgba {
        a: 0.8,
        ..rgb(if environment.dark { dark } else { light })
    };
    let (tint, rim, inner_glow) = match (kind, environment.active) {
        (Kind::Operator, true) => (rgba(0xff9507ff), 0.30, 0.03),
        (Kind::Function, true) if environment.dark => (rgba(0xd5d4da99), 0.38, 0.05),
        (Kind::Digit, true) if environment.dark => (rgba(0x94939999), 0.31, 0.07),
        (Kind::Function, true) => (shade(0xa8a7ad, 0xb5b5b8), 0.38, 0.05),
        (Kind::Digit, true) => (shade(0x77767c, 0xcacace), 0.31, 0.07),
        (Kind::Operator | Kind::Function, false) => (shade(0x59585d, 0xd7d7da), 0., 0.),
        (Kind::Digit, false) => (shade(0x4f4e54, 0xdcdce0), 0., 0.),
    };
    Glass::custom(GlassStyle {
        blur_radius: px(4.),
        refraction_height: px(10.),
        refraction_amount: px(14.),
        dispersion: 0.1,
        saturation: 1.3,
        tint,
        inner_glow,
        inner_glow_radius: px(8.),
        rim: white(rim),
        rim_width: px(1.),
        rim_ambient: 0.,
        shadow: 0.,
        contact_shadow: 0.35,
        ..GlassStyle::default()
    })
}

pub struct CalculatorView {
    calculator: Calculator,
    focus: FocusHandle,
    interaction: Interaction,
}

impl CalculatorView {
    pub fn build(window: &mut Window, cx: &mut App) -> Entity<Self> {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        cx.new(|_| Self {
            calculator: Calculator::default(),
            focus,
            interaction: Interaction::Fluid,
        })
    }

    pub fn press(&mut self, key: Key, cx: &mut Context<Self>) {
        self.calculator.press(key);
        cx.notify();
    }

    /// Whether keys stretch when they are dragged, as on iOS, or stay in place, as on macOS.
    fn toggle_interaction(&mut self, cx: &mut Context<Self>) {
        self.interaction = match self.interaction {
            Interaction::Fluid => Interaction::Press,
            Interaction::Press => Interaction::Fluid,
        };
        cx.notify();
    }

    fn display(&self, environment: &Environment) -> impl IntoElement + use<> {
        let text = self.calculator.display();
        // Long calculations shrink until they fit.
        let size = (px(30.) * (11. / text.chars().count().max(11) as f32)).max(px(11.));
        div()
            .flex()
            .flex_col()
            .flex_1()
            .justify_end()
            .items_end()
            .overflow_hidden()
            .px(px(12.))
            .pb(px(7.))
            .child(
                div()
                    .h(px(18.))
                    .text_size(px(14.))
                    .text_color(environment.secondary_label())
                    .children(self.calculator.history().map(str::to_owned)),
            )
            .child(
                div()
                    .h(px(36.))
                    .line_height(px(36.))
                    .text_size(size)
                    .whitespace_nowrap()
                    .child(text),
            )
    }

    fn key(
        &self,
        (face, key, kind): (Face, Key, Kind),
        environment: &Environment,
        cx: &mut Context<Self>,
    ) -> Button {
        let (id, button): (&str, _) = match face {
            Text(text) => (text, Button::new(text, text)),
            Icon(symbol, name) => (name, Button::icon(name, name, symbol)),
        };
        debug_assert!(!id.is_empty());
        let label: Hsla = if environment.dark || kind == Kind::Operator && environment.active {
            hsla(0., 0., 1., 1.)
        } else {
            hsla(0., 0., 0., 0.85)
        };
        button
            .button_style(ButtonStyle::Custom(key_glass(kind, environment)))
            .border_shape(ButtonBorderShape::Circle)
            .frame(KEY, KEY)
            .font(px(21.), FontWeight::MEDIUM)
            .symbol_font(px(22.), FontWeight::NORMAL)
            .label_color(label)
            .interaction(self.interaction)
            .on_click(cx.listener(move |this, _, _, cx| this.press(key, cx)))
    }
}

impl Render for CalculatorView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let environment = Environment::of(window, cx);
        let copy = cx.listener(|this, event: &KeyDownEvent, _, cx| {
            let keystroke = &event.keystroke;
            if keystroke.modifiers.secondary(cx) && keystroke.key == "c" {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(this.calculator.display()));
            } else if let Some(key) = key_for(event) {
                this.press(key, cx);
            }
        });
        let interaction_title: SharedString = match self.interaction {
            Interaction::Fluid => "Keys stretch. Click to keep them in place",
            Interaction::Press => "Keys stay in place. Click to let them stretch",
        }
        .into();
        div()
            .track_focus(&self.focus)
            .on_key_down(copy)
            .flex()
            .flex_col()
            .size_full()
            .child(
                Toolbar::new("toolbar")
                    .item(
                        Button::icon("clear", "Clear", Symbol::SIDEBAR_LEFT)
                            .on_click(cx.listener(|this, _, _, cx| this.press(Key::Clear, cx))),
                    )
                    .spacer()
                    .item(
                        Button::icon("interaction", interaction_title, Symbol::CALCULATOR)
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_interaction(cx))),
                    ),
            )
            .child(self.display(&environment))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap(GAP)
                    .px(MARGIN)
                    .pb(px(11.))
                    .children(KEYS.map(|row| {
                        div()
                            .flex()
                            .gap(GAP)
                            .children(row.map(|key| self.key(key, &environment, cx)))
                    })),
            )
    }
}
