use crate::{ControlSize, Environment, Glass, GlassEffectExt, GlassShape, Symbol, TextField};
use gpui::{
    App, ElementId, FontWeight, IntoElement, Pixels, RenderOnce, Role, SharedString, TextAlign,
    Window, div, prelude::*, px,
};
use std::{ops::RangeInclusive, rc::Rc};

type ChangeHandler = Rc<dyn Fn(&i64, &mut Window, &mut App)>;

/// A whole number that can be typed, or changed with two buttons, like SwiftUI's `Stepper`.
#[derive(IntoElement)]
pub struct Stepper {
    id: ElementId,
    title: SharedString,
    value: i64,
    range: RangeInclusive<i64>,
    step: i64,
    unit: Option<SharedString>,
    field_width: Pixels,
    disabled: bool,
    on_change: Option<ChangeHandler>,
}

impl Stepper {
    /// A stepper with this value. The title is what screen readers say.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>, value: i64) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            value,
            range: 0..=i64::MAX,
            step: 1,
            unit: None,
            field_width: px(64.),
            disabled: false,
            on_change: None,
        }
    }

    /// Sets the smallest and the largest value.
    pub fn range(mut self, range: RangeInclusive<i64>) -> Self {
        self.range = range;
        self
    }

    /// Sets how much the buttons change the value by.
    pub fn step(mut self, step: i64) -> Self {
        self.step = step;
        self
    }

    /// Sets what is counted, which is shown after the number.
    pub fn unit(mut self, unit: impl Into<SharedString>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// Sets how wide the number's field is.
    pub fn field_width(mut self, width: impl Into<Pixels>) -> Self {
        self.field_width = width.into();
        self
    }

    /// Dims the stepper and ignores input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the new value, which is always in range.
    pub fn on_change(mut self, action: impl Fn(&i64, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }
}

impl RenderOnce for Stepper {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let environment = Environment::of(window, cx);
        let (value, disabled) = (self.value, self.disabled);
        let (start, end) = (*self.range.start(), *self.range.end());
        // What was typed can be anything. Counting the corrections puts a proper number back in
        // the field, even if it is the same as before.
        let corrections = window.with_id(self.id.clone(), |window| {
            window.use_keyed_state("corrections", cx, |_, _| 0_usize)
        });
        let change = {
            let on_change = self.on_change;
            Rc::new(move |new: i64, window: &mut Window, cx: &mut App| {
                let new = new.clamp(start, end);
                if new != value
                    && let Some(on_change) = &on_change
                {
                    on_change(&new, window, cx);
                }
            })
        };
        let half = |id: &'static str, symbol: Symbol, is_possible: bool, target: i64| {
            let change = change.clone();
            let is_enabled = is_possible && !disabled;
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(id)
                .flex()
                .items_center()
                .justify_center()
                .w(px(26.))
                .h_full()
                .child(
                    symbol
                        .view()
                        .point_size(px(11.))
                        .weight(FontWeight::SEMIBOLD)
                        .color(
                            environment
                                .label()
                                .opacity(if is_enabled { 0.85 } else { 0.3 }),
                        ),
                )
                .when(is_enabled, |half| {
                    half.active(|half| half.opacity(0.5))
                        .on_click(move |_, window, cx| change(target, window, cx))
                })
        };
        // Steps lead to round numbers, whatever was typed before.
        let down = (value - 1).div_euclid(self.step) * self.step;
        let up = (value.div_euclid(self.step) + 1).saturating_mul(self.step);
        let buttons = div()
            .flex()
            .items_center()
            .h(px(24.))
            .child(half("Decrease", Symbol::MINUS, value > start, down))
            .child(div().w(px(1.)).h(px(12.)).bg(environment.fill()))
            .child(half("Increase", Symbol::PLUS, value < end, up))
            .glass_effect("buttons", Glass::regular(), GlassShape::Capsule);

        let field = {
            let corrections = corrections.clone();
            TextField::new(
                ("value", *corrections.read(cx)),
                self.title,
                value.to_string(),
            )
            .control_size(ControlSize::Large)
            .text_align(TextAlign::Right)
            .disabled(disabled)
            .on_commit(move |text, window, cx| {
                let typed = text.trim().parse::<i64>().ok();
                if typed.is_none_or(|typed| typed < start || typed > end || typed == value) {
                    corrections.update(cx, |count, cx| {
                        *count += 1;
                        cx.notify();
                    });
                }
                if let Some(typed) = typed {
                    change(typed, window, cx);
                }
            })
        };
        div()
            .id(self.id)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .child(div().w(self.field_width).child(field))
            .children(self.unit.map(|unit| {
                div()
                    .text_size(px(13.))
                    .text_color(environment.secondary_label())
                    .child(unit)
            }))
            .child(buttons)
    }
}
