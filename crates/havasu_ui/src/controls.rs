use crate::{
    ControlSize, Environment, Glass, GlassEffectExt, GlassShape, SymbolView,
    lens::{self, Lens, LensLook, Places, Press, Released, Track},
    menu::contrasting,
    motion::{REST, spring},
};
use gpui::{
    AnyElement, App, Axis, ClickEvent, ElementId, Entity, FontWeight, Hsla, IntoElement,
    Orientation, Pixels, RenderOnce, Rgba, Role, SharedString, Size, SpringConfig, SpringState,
    Toggled, Window, div, prelude::*, px, relative, size,
};
use std::{ops::RangeInclusive, rc::Rc, time::Instant};

type ChangeHandler<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

/// How the color of a switch changes.
const FADE: SpringConfig = spring(0.3, 1.);

/// Follows `target` with a spring. Call it on every render, inside an element with an id.
fn animate(key: &'static str, target: f32, window: &mut Window, cx: &mut App) -> f32 {
    let state = window.use_keyed_state(key, cx, |_, _| {
        let start = SpringState {
            position: target,
            ..REST
        };
        (start, None::<Instant>)
    });
    let now = cx.background_executor().now();
    state.update(cx, |(spring, last_step), _| {
        if FADE.is_settled(*spring, target, 0.001) {
            *spring = SpringState {
                position: target,
                ..REST
            };
            *last_step = None;
        } else {
            let elapsed = last_step.map_or(1. / 60., |last| (now - last).as_secs_f32().min(0.05));
            *spring = FADE.step(*spring, target, elapsed);
            *last_step = Some(now);
            window.request_animation_frame();
        }
        spring.position
    })
}

/// A switch.
#[derive(IntoElement)]
pub struct Toggle {
    id: ElementId,
    title: SharedString,
    is_on: bool,
    on_change: Option<ChangeHandler<bool>>,
}

impl Toggle {
    /// A switch in the given position. The title is what screen readers say.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>, is_on: bool) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            is_on,
            on_change: None,
        }
    }

    /// Called with the new position when the switch is flipped.
    pub fn on_change(mut self, action: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }
}

impl RenderOnce for Toggle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        const WIDTH: f32 = 54.;
        const HEIGHT: f32 = 24.;
        const PLACES: Places = Places::Knob {
            size: size(px(34.), px(20.)),
            inset: px(2.),
        };

        let environment = Environment::of(window, cx);
        let is_on = self.is_on;
        let place_of = |is_on: bool| if is_on { 1. } else { 0. };
        let rest = place_of(is_on);
        let (lens, color) = window.with_id(self.id.clone(), |window| {
            let lens = Lens::of("lens", rest, WIDTH, window, cx);
            // It says what letting go would do.
            let will_be_on = lens.read(cx).destination(rest) > 0.5;
            (lens, animate("color", place_of(will_be_on), window, cx))
        });
        let track = self.on_change.clone().map(|on_change| Track {
            axis: Axis::Horizontal,
            places: PLACES,
            rest,
            is_empty: false,
            press: Press::Stay,
            on_move: None,
            on_release: Rc::new(move |released, window, cx| {
                let will_be_on = if released.is_drag {
                    released.place > 0.5
                } else {
                    !is_on
                };
                if will_be_on != is_on {
                    on_change(&will_be_on, window, cx);
                }
                place_of(will_be_on)
            }),
        });
        div()
            .id(self.id)
            .relative()
            .flex_none()
            .w(px(WIDTH))
            .h(px(HEIGHT))
            .rounded_full()
            .bg(environment.fill())
            .child(
                div()
                    .absolute()
                    .size_full()
                    .rounded_full()
                    .bg(track_color(&environment).opacity(color.clamp(0., 1.))),
            )
            .child(lens::view(
                &lens,
                PLACES,
                knob_look(size(px(20.), px(13.)), &environment),
                environment,
                cx,
            ))
            .children(track.map(|track| lens::handle(lens, track)))
            .child(
                // For the keyboard and screen readers. The lens takes care of the pointer.
                div()
                    .id("switch")
                    .absolute()
                    .size_full()
                    .focusable()
                    .tab_stop(true)
                    .role(Role::Switch)
                    .aria_label(self.title)
                    .aria_toggled(if is_on { Toggled::True } else { Toggled::False })
                    .when_some(self.on_change, |switch, on_change| {
                        switch.on_click(move |event, window, cx| {
                            if !matches!(event, ClickEvent::Mouse(_)) {
                                on_change(&!is_on, window, cx);
                            }
                        })
                    }),
            )
    }
}

/// The filled part of switches and sliders.
fn track_color(environment: &Environment) -> Hsla {
    if environment.active {
        environment.accent
    } else {
        environment.secondary_label()
    }
}

/// The lens that is a white knob at rest.
fn knob_look(growth: Size<Pixels>, environment: &Environment) -> LensLook {
    LensLook {
        axis: Axis::Horizontal,
        knob: Some(gpui::hsla(
            0.,
            0.,
            if environment.active { 1. } else { 0.85 },
            1.,
        )),
        growth,
        magnification: 1.,
    }
}

/// A slider. It is as wide as its container allows.
#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    title: SharedString,
    value: f32,
    range: RangeInclusive<f32>,
    on_change: Option<ChangeHandler<f32>>,
}

impl Slider {
    /// A slider between 0 and 1. The title is what screen readers say.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>, value: f32) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            value,
            range: 0. ..=1.,
            on_change: None,
        }
    }

    /// Sets the values at both ends.
    pub fn range(mut self, range: RangeInclusive<f32>) -> Self {
        self.range = range;
        self
    }

    /// Called with the new value while the slider is dragged.
    pub fn on_change(mut self, action: impl Fn(&f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        const HEIGHT: f32 = 18.;
        const KNOB_WIDTH: f32 = 26.;
        const TRACK_HEIGHT: f32 = 6.;
        const PLACES: Places = Places::Knob {
            size: size(px(KNOB_WIDTH), px(HEIGHT)),
            inset: px(0.),
        };

        let environment = Environment::of(window, cx);
        let (start, end) = (*self.range.start(), *self.range.end());
        let rest = if end > start {
            ((self.value - start) / (end - start)).clamp(0., 1.)
        } else {
            0.
        };
        let lens = window.with_id(self.id.clone(), |window| {
            Lens::of("lens", rest, 200., window, cx)
        });
        let place = lens.read(cx).place().clamp(0., 1.);
        let handle = self.on_change.map(|on_change| Track {
            axis: Axis::Horizontal,
            places: PLACES,
            rest,
            is_empty: false,
            press: Press::Jump,
            on_move: Some(Rc::new(move |place, window, cx| {
                on_change(&(start + place * (end - start)), window, cx);
            })),
            // The app already knows, and may have rounded the value.
            on_release: Rc::new(move |_, _, _| rest),
        });
        let track = || {
            div()
                .absolute()
                .top(px((HEIGHT - TRACK_HEIGHT) / 2.))
                .h(px(TRACK_HEIGHT))
                .rounded_full()
        };

        div()
            .id(self.id)
            .role(Role::Slider)
            .aria_label(self.title)
            .aria_numeric_value(self.value.into())
            .aria_min_numeric_value(start.into())
            .aria_max_numeric_value(end.into())
            .aria_orientation(Orientation::Horizontal)
            .relative()
            .w_full()
            .h(px(HEIGHT))
            .child(track().w_full().bg(environment.fill()))
            .child(
                // Filled up to the center of the knob, which stays between the ends.
                div()
                    .absolute()
                    .left_0()
                    .right(px(KNOB_WIDTH))
                    .h_full()
                    .child(
                        div().absolute().h_full().w(relative(place)).child(
                            track()
                                .left_0()
                                .right(px(-KNOB_WIDTH / 2.))
                                .bg(track_color(&environment)),
                        ),
                    ),
            )
            .child(lens::view(
                &lens,
                PLACES,
                knob_look(size(px(17.), px(12.)), &environment),
                environment,
                cx,
            ))
            .children(handle.map(|track| lens::handle(lens, track)))
    }
}

/// The lens of a list of options, and what it does to them.
struct Options {
    lens: Entity<Lens>,
    axis: Axis,
    places: Places,
    selected: Option<usize>,
    on_change: Option<ChangeHandler<usize>>,
}

impl Options {
    /// Call this inside an element with an id. `pitch` is about how far apart the options are.
    fn new(
        axis: Axis,
        (count, gap): (usize, Pixels),
        selected: usize,
        pitch: f32,
        on_change: Option<ChangeHandler<usize>>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let selected = (selected < count).then_some(selected);
        Self {
            lens: Lens::of("lens", selected.unwrap_or(0) as f32, pitch, window, cx),
            axis,
            places: Places::Items { count, gap },
            selected,
            on_change,
        }
    }

    fn rest(&self) -> f32 {
        self.selected.unwrap_or(0) as f32
    }

    /// 0 while the chosen option is only highlighted, 1 while the lens is on it.
    fn clarity(&self, cx: &App) -> f32 {
        self.lens.read(cx).lift().clamp(0., 1.)
    }

    /// How much of an option is under the lens or highlight.
    fn share(&self, index: usize, cx: &App) -> f32 {
        let lens = self.lens.read(cx);
        if self.selected.is_none() && !lens.is_held() {
            return 0.;
        }
        (1. - (lens.place() - index as f32).abs()).clamp(0., 1.)
    }

    /// The highlight, which the lens replaces while it is held.
    fn highlight(&self, glass: Glass, shape: GlassShape, cx: &App) -> Option<impl IntoElement> {
        self.selected.map(|_| {
            div()
                .size_full()
                .opacity(1. - self.clarity(cx))
                .child(div().size_full().glass_effect("pill", glass, shape))
        })
    }

    /// Shows the lens and lets the pointer move it.
    fn lens(
        &self,
        growth: Size<Pixels>,
        environment: Environment,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let look = LensLook {
            axis: self.axis,
            knob: None,
            growth,
            magnification: 1.1,
        };
        let selected = self.selected;
        let rest = self.rest();
        let handle = self.on_change.clone().map(|on_change| {
            lens::handle(
                self.lens.clone(),
                Track {
                    axis: self.axis,
                    places: self.places,
                    rest,
                    is_empty: selected.is_none(),
                    press: Press::Snap,
                    on_move: None,
                    on_release: Rc::new(move |released: Released, window, cx| {
                        let index = released.place.round() as usize;
                        if Some(index) != selected {
                            on_change(&index, window, cx);
                        }
                        index as f32
                    }),
                },
            )
        });
        div()
            .absolute()
            .inset_0()
            .child(lens::view(&self.lens, self.places, look, environment, cx))
            .children(handle)
    }

    /// What the keyboard and screen readers use. The lens takes care of the pointer.
    fn choose(&self, index: usize) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let on_change = self.on_change.clone();
        move |event, window, cx| {
            if let Some(on_change) = &on_change
                && !matches!(event, ClickEvent::Mouse(_))
            {
                on_change(&index, window, cx);
            }
        }
    }
}

/// The color a share of the way from one to another.
fn mix(from: Hsla, to: Hsla, share: f32) -> Hsla {
    let (from, to) = (Rgba::from(from), Rgba::from(to));
    let mix = |from: f32, to: f32| from + (to - from) * share.clamp(0., 1.);
    Rgba {
        r: mix(from.r, to.r),
        g: mix(from.g, to.g),
        b: mix(from.b, to.b),
        a: mix(from.a, to.a),
    }
    .into()
}

/// A choice between a few options. The highlight of the chosen one turns into a lens when it is
/// held, which can be dragged to another.
#[derive(IntoElement)]
pub struct SegmentedPicker {
    id: ElementId,
    options: Vec<SharedString>,
    selected: usize,
    size: ControlSize,
    on_change: Option<ChangeHandler<usize>>,
}

impl SegmentedPicker {
    /// A picker with these options, of which the one at the index `selected` is chosen.
    pub fn new(
        id: impl Into<ElementId>,
        options: impl IntoIterator<Item = impl Into<SharedString>>,
        selected: usize,
    ) -> Self {
        Self {
            id: id.into(),
            options: options.into_iter().map(Into::into).collect(),
            selected,
            size: ControlSize::default(),
            on_change: None,
        }
    }

    /// Sets how large the picker is.
    pub fn control_size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Called with the index of the option that was clicked.
    pub fn on_change(mut self, action: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }
}

impl RenderOnce for SegmentedPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let environment = Environment::of(window, cx);
        let count = self.options.len();
        let options = window.with_id(self.id.clone(), |window| {
            let layout = (count, px(0.));
            Options::new(
                Axis::Horizontal,
                layout,
                self.selected,
                80.,
                self.on_change,
                window,
                cx,
            )
        });
        let share = 1. / count.max(1) as f32;
        let place = options.lens.read(cx).place();
        let clarity = options.clarity(cx);

        div()
            .id(self.id)
            .role(Role::RadioGroup)
            .relative()
            // Unlike in a flexbox, all columns are as wide as the widest title.
            .grid()
            .grid_cols(count.max(1) as u16)
            .h(self.size.height())
            .rounded_full()
            .bg(environment.fill())
            .text_size(self.size.font_size())
            .child(
                div()
                    .absolute()
                    .left(relative(place * share))
                    .w(relative(share))
                    .h_full()
                    .children(options.highlight(Glass::regular(), GlassShape::Capsule, cx)),
            )
            .children(self.options.iter().enumerate().map(|(index, option)| {
                let accent = clarity * options.share(index, cx);
                div()
                    .id(index)
                    .relative()
                    .flex()
                    .h_full()
                    .items_center()
                    .justify_center()
                    .px(self.size.padding())
                    .whitespace_nowrap()
                    .text_color(mix(environment.label(), environment.accent, accent))
                    .focusable()
                    .tab_stop(true)
                    .role(Role::RadioButton)
                    .aria_label(option.clone())
                    .aria_toggled(if Some(index) == options.selected {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                    .child(option.clone())
                    .on_click(options.choose(index))
            }))
            .child(options.lens(size(px(18.), px(12.)), environment, cx))
    }
}

/// The list of sections at the side of a window, like SwiftUI's `List` with the style `sidebar`.
/// The highlight of the chosen one can be held and dragged like that of a [`SegmentedPicker`].
///
/// ```no_run
/// # use havasu_ui::prelude::*;
/// # fn sections() -> impl IntoElement {
/// SidebarList::new("sections", 0)
///     .item("Overview", Symbol::HEART)
///     .item("Search", Symbol::SEARCH)
///     .on_change(|index, _, _| println!("Section {index}"))
/// # }
/// ```
#[derive(IntoElement)]
pub struct SidebarList {
    id: ElementId,
    items: Vec<(SharedString, SidebarIcon)>,
    selected: usize,
    symbol_color: Option<Hsla>,
    on_change: Option<ChangeHandler<usize>>,
}

enum SidebarIcon {
    Symbol(SymbolView),
    Picture(AnyElement),
}

impl SidebarList {
    /// An empty list, in which the item at the index `selected` is chosen.
    pub fn new(id: impl Into<ElementId>, selected: usize) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            selected,
            symbol_color: None,
            on_change: None,
        }
    }

    /// Adds an item. The list sets the color of its symbol.
    pub fn item(
        mut self,
        title: impl Into<SharedString>,
        symbol: impl IntoElement<Element = SymbolView>,
    ) -> Self {
        let icon = SidebarIcon::Symbol(symbol.into_element());
        self.items.push((title.into(), icon));
        self
    }

    /// Adds an item with a picture that has colors of its own.
    pub fn item_with(mut self, title: impl Into<SharedString>, picture: impl IntoElement) -> Self {
        let icon = SidebarIcon::Picture(picture.into_any_element());
        self.items.push((title.into(), icon));
        self
    }

    /// Sets the color of symbols that aren't chosen, instead of the accent color.
    pub fn symbol_color(mut self, color: impl Into<Hsla>) -> Self {
        self.symbol_color = Some(color.into());
        self
    }

    /// Called with the index of the item that was chosen.
    pub fn on_change(mut self, action: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }
}

impl RenderOnce for SidebarList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        const HEIGHT: f32 = 32.;
        const GAP: f32 = 2.;

        let environment = Environment::of(window, cx);
        let count = self.items.len();
        let options = window.with_id(self.id.clone(), |window| {
            let layout = (count, px(GAP));
            Options::new(
                Axis::Vertical,
                layout,
                self.selected,
                HEIGHT + GAP,
                self.on_change,
                window,
                cx,
            )
        });
        let place = options.lens.read(cx).place();
        let is_held = options.lens.read(cx).is_held();
        let clarity = options.clarity(cx);
        let on_accent = if environment.active {
            contrasting(environment.accent)
        } else {
            environment.label()
        };
        let symbol_color = self.symbol_color.unwrap_or(environment.accent);

        div()
            .id(self.id)
            .role(Role::TabList)
            .relative()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .text_size(px(13.))
            .child(
                div()
                    .absolute()
                    .top(px(place * (HEIGHT + GAP)))
                    .w_full()
                    .h(px(HEIGHT))
                    .children(options.highlight(
                        Glass::regular().tint(environment.accent),
                        GlassShape::Capsule,
                        cx,
                    )),
            )
            .children(
                self.items
                    .into_iter()
                    .enumerate()
                    .map(|(index, (title, icon))| {
                        let share = options.share(index, cx);
                        let is_selected = Some(index) == options.selected;
                        // On the highlight at rest, and in the accent color under the lens.
                        let color =
                            |color: Hsla| mix(color, mix(on_accent, symbol_color, clarity), share);
                        div()
                            .id(index)
                            .relative()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(8.))
                            .h(px(HEIGHT))
                            .px(px(10.))
                            .rounded_full()
                            .font_weight(if share > 0.5 {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(color(environment.label()))
                            .when(!is_selected && !is_held, |item| {
                                item.hover(|item| item.bg(environment.fill().opacity(0.6)))
                            })
                            .focusable()
                            .tab_stop(true)
                            .role(Role::Tab)
                            .aria_label(title.clone())
                            .aria_selected(is_selected)
                            .on_click(options.choose(index))
                            .child(match icon {
                                // Symbols differ in width, but the titles should line up.
                                SidebarIcon::Symbol(symbol) => div()
                                    .flex()
                                    .flex_none()
                                    .w(px(18.))
                                    .justify_center()
                                    .child(symbol.color(color(symbol_color)))
                                    .into_any_element(),
                                SidebarIcon::Picture(picture) => picture,
                            })
                            .child(div().flex_1().truncate().child(title))
                    }),
            )
            .child(options.lens(size(px(8.), px(9.)), environment, cx))
    }
}
