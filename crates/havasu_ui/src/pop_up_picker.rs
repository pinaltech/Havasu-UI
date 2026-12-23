use crate::{ControlSize, Environment, Glass, GlassEffectExt, GlassShape, Menu, Symbol};
use gpui::{
    App, Bounds, ElementId, FocusHandle, FontWeight, IntoElement, Pixels, RenderOnce, Role,
    SharedString, Window, canvas, div, prelude::*, px,
};
use std::rc::Rc;

/// The chevrons that say there is more to choose from.
const CHEVRONS: Symbol = Symbol::new(
    "chevron.up.chevron.down",
    "<path d='M7.5 9.5L12 5l4.5 4.5M7.5 14.5L12 19l4.5-4.5'/>",
);

type ChangeHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// A choice between any number of options, which are in a menu until it is clicked.
///
/// It is as wide as the chosen option, up to the width of its container.
#[derive(IntoElement)]
pub struct PopUpPicker {
    id: ElementId,
    title: SharedString,
    options: Vec<SharedString>,
    selected: Option<usize>,
    placeholder: SharedString,
    size: ControlSize,
    disabled: bool,
    on_change: Option<ChangeHandler>,
}

#[derive(Default)]
struct State {
    /// What had the focus before the menu opened, if it is open.
    open: Option<Option<FocusHandle>>,
    bounds: Bounds<Pixels>,
}

impl PopUpPicker {
    /// A picker with these options, of which the one at the index `selected` is chosen. The title
    /// is what screen readers say.
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        options: impl IntoIterator<Item = impl Into<SharedString>>,
        selected: impl Into<Option<usize>>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            options: options.into_iter().map(Into::into).collect(),
            selected: selected.into(),
            placeholder: SharedString::default(),
            size: ControlSize::Large,
            disabled: false,
            on_change: None,
        }
    }

    /// Sets what is shown while nothing is chosen.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Sets how large the picker is.
    pub fn control_size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Dims the picker and ignores clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the index of the option that was chosen.
    pub fn on_change(mut self, action: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }
}

impl RenderOnce for PopUpPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let environment = Environment::of(window, cx);
        let state = window.with_id(self.id.clone(), |window| {
            window.use_keyed_state("picker", cx, |_, _| State::default())
        });
        let (is_open, bounds) = {
            let state = state.read(cx);
            (state.open.is_some(), state.bounds)
        };
        let chosen = self
            .selected
            .and_then(|index| self.options.get(index).cloned());
        let is_placeholder = chosen.is_none();
        let chosen = chosen.unwrap_or(self.placeholder);
        let font_size = self.size.font_size();
        let accent = environment.accent;
        let glass = if self.disabled {
            Glass::regular()
        } else {
            Glass::regular().interactive()
        };

        let menu = is_open.then(|| {
            let menu = Menu::below("options", bounds);
            let on_change = self.on_change;
            self.options
                .into_iter()
                .enumerate()
                .fold(menu, |menu, (index, option)| {
                    let on_change = on_change.clone();
                    menu.item(
                        option,
                        self.selected == Some(index),
                        Some(move |window: &mut Window, cx: &mut App| {
                            if let Some(on_change) = &on_change {
                                on_change(&index, window, cx);
                            }
                        }),
                    )
                })
                .on_dismiss({
                    let state = state.clone();
                    move |window, cx| {
                        let focus = state.update(cx, |state, cx| {
                            cx.notify();
                            state.open.take()
                        });
                        match focus.flatten() {
                            Some(focus) => focus.focus(window, cx),
                            None => window.blur(cx),
                        }
                    }
                })
        });

        div()
            .id(self.id)
            .relative()
            .min_w_0()
            .max_w_full()
            .when(self.disabled, |picker| picker.opacity(0.45))
            .child({
                let state = state.clone();
                canvas(
                    move |bounds, _, cx| state.update(cx, |state, _| state.bounds = bounds),
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
            })
            .child(
                div()
                    .id("label")
                    .role(Role::ComboBox)
                    .aria_label(self.title)
                    .aria_value(chosen.clone())
                    .aria_expanded(is_open)
                    .flex()
                    .items_center()
                    .h(self.size.height())
                    .pl(self.size.padding() - px(2.))
                    .pr(px(7.))
                    .gap(px(6.))
                    .rounded_full()
                    .border_2()
                    .border_color(gpui::transparent_black())
                    .text_size(font_size)
                    .line_height(font_size * 1.25)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(environment.label())
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .when(is_placeholder, |label| label.opacity(0.5))
                            .child(chosen),
                    )
                    .child(
                        CHEVRONS
                            .view()
                            .point_size(font_size * 0.8)
                            .weight(FontWeight::SEMIBOLD)
                            .color(environment.secondary_label()),
                    )
                    .when(!self.disabled, |label| {
                        label
                            .focusable()
                            .tab_stop(true)
                            .focus_visible(move |style| style.border_color(accent.opacity(0.8)))
                            .on_click(move |_, window, cx| {
                                let focus = window.focused(cx);
                                state.update(cx, |state, cx| {
                                    state.open = Some(focus);
                                    cx.notify();
                                });
                            })
                    })
                    .glass_effect("glass", glass, GlassShape::Capsule),
            )
            .children(menu)
    }
}
