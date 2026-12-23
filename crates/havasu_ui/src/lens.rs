//! The lens that the sliding part of a switch, slider or picker turns into while it is held.
//!
//! At rest it is a white knob, or a plain highlight under a title. Held, it becomes a clear piece
//! of glass that is larger than what it slides on, and bends and magnifies what is below it. This
//! follows recordings of UIKit's controls on iOS 27. The switches of macOS 27 do the same.

use crate::{
    Environment,
    motion::{REST, spring},
};
use gpui::{
    Along, App, Axis, Bounds, DispatchPhase, Entity, GlassDeform, GlassStyle, Hitbox,
    HitboxBehavior, Hsla, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, Size, SpringConfig, SpringState, Window, canvas, deferred, div, point,
    prelude::*, px, size,
};
use std::{rc::Rc, time::Instant};

const LIFT: SpringConfig = spring(0.25, 0.68);
const LOWER: SpringConfig = spring(0.32, 0.85);
/// Following the pointer, and going where it is let go.
const FOLLOW: SpringConfig = spring(0.13, 1.);
const SETTLE: SpringConfig = spring(0.3, 0.85);
const STRETCH: SpringConfig = spring(0.25, 0.7);

/// A lens that moves fast gets longer, by this fraction at most.
const MAX_STRETCH: f32 = 0.1;
/// The speed at which it does, in points per second.
const FAST: f32 = 900.;
/// How far the pointer moves before a press is a drag.
const DRAG_THRESHOLD: f32 = 3.;
/// How long a control shows what was chosen, if the app doesn't confirm it.
const PATIENCE: f32 = 1.;

/// How the pointer holds a lens.
#[derive(Clone, Copy)]
struct Hold {
    start: Point<Pixels>,
    /// Where the pointer was on the lens, along the axis.
    grab: f32,
    /// Where the pointer wants the lens to be.
    place: f32,
    is_drag: bool,
}

/// The state of one lens. Its place is a number that the control gives a meaning.
pub(crate) struct Lens {
    hold: Option<Hold>,
    place: SpringState,
    lift: SpringState,
    stretch: SpringState,
    /// What was chosen, what the app said at that time, and when that was. Apps can take a moment
    /// to say that it changed.
    chosen: Option<(f32, f32, Instant)>,
    last_step: Option<Instant>,
}

/// What a press or a drag ended with.
pub(crate) struct Released {
    pub place: f32,
    pub is_drag: bool,
}

impl Lens {
    fn new(place: f32) -> Self {
        Self {
            hold: None,
            place: SpringState {
                position: place,
                ..REST
            },
            lift: REST,
            stretch: REST,
            chosen: None,
            last_step: None,
        }
    }

    /// The lens called `key` of the current element, moved on to the current time. `rest` is where
    /// it is when it isn't held, and `unit` is about how many points it moves for a place of 1.
    pub fn of(
        key: &'static str,
        rest: f32,
        unit: f32,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        let lens = window.use_keyed_state(key, cx, |_, _| Self::new(rest));
        let now = cx.background_executor().now();
        let is_moving = lens.update(cx, |lens, _| lens.step(now, rest, unit));
        if is_moving {
            window.request_animation_frame();
        }
        lens
    }

    fn step(&mut self, now: Instant, rest: f32, unit: f32) -> bool {
        let elapsed = self
            .last_step
            .map_or(1. / 60., |last| (now - last).as_secs_f32().min(1. / 20.));
        self.chosen = self.chosen.filter(|(_, before, since)| {
            rest == *before && (now - *since).as_secs_f32() < PATIENCE
        });

        let target = self.target(rest);
        let (follow, lift) = if self.hold.is_some() {
            (FOLLOW, LIFT)
        } else {
            (SETTLE, LOWER)
        };
        let previous = self.place.position;
        let is_lifted = if self.hold.is_some() { 1. } else { 0. };
        let is_sliding = advance(
            &mut self.place,
            follow,
            target,
            elapsed,
            0.05 / unit.max(1.),
        );
        let speed = (self.place.position - previous).abs() * unit / elapsed.max(1e-3);
        let stretch = MAX_STRETCH * (speed / FAST).min(1.);
        let is_lifting = advance(&mut self.lift, lift, is_lifted, elapsed, 0.002);
        let is_stretching = advance(&mut self.stretch, STRETCH, stretch, elapsed, 0.001);
        let is_moving = is_sliding || is_lifting || is_stretching;
        self.last_step = is_moving.then_some(now);
        // Without the last one, it would never notice that the app ignored a choice.
        is_moving || self.chosen.is_some()
    }

    fn target(&self, rest: f32) -> f32 {
        self.hold
            .map(|hold| hold.place)
            .or(self.chosen.map(|(chosen, ..)| chosen))
            .unwrap_or(rest)
    }

    /// Where it is now.
    pub fn place(&self) -> f32 {
        self.place.position
    }

    /// Where it is going, which is what the control should show as chosen.
    pub fn destination(&self, rest: f32) -> f32 {
        self.target(rest)
    }

    pub fn is_held(&self) -> bool {
        self.hold.is_some()
    }

    /// 0 for a knob, 1 for a lens. It overshoots a little.
    pub fn lift(&self) -> f32 {
        self.lift.position
    }

    fn choose(&mut self, place: f32, rest: f32, now: Instant) {
        self.chosen = (place != rest).then_some((place, rest, now));
    }
}

/// Moves a spring on, and says whether it is still moving.
fn advance(
    spring: &mut SpringState,
    config: SpringConfig,
    target: f32,
    elapsed: f32,
    tolerance: f32,
) -> bool {
    *spring = config.step(*spring, target, elapsed);
    let is_settled = config.is_settled(*spring, target, tolerance);
    if is_settled {
        *spring = SpringState {
            position: target,
            ..REST
        };
    }
    !is_settled
}

/// Where a lens can be on a control. A place is 0 at the start and [`last`](Self::last) at the end.
#[derive(Clone, Copy)]
pub(crate) enum Places {
    /// A knob of this size, this far from the ends. The last place is 1.
    Knob { size: Size<Pixels>, inset: Pixels },
    /// One of a number of equal items with gaps in between. The last place is the last item.
    Items { count: usize, gap: Pixels },
}

impl Places {
    pub fn last(self) -> f32 {
        match self {
            Self::Knob { .. } => 1.,
            Self::Items { count, .. } => count.max(2) as f32 - 1.,
        }
    }

    /// How long the lens is, and how far its center can move, on a control of this length.
    fn measure(self, axis: Axis, length: f32) -> (f32, f32) {
        match self {
            Self::Knob { size, inset } => {
                let knob = f32::from(size.along(axis));
                (knob, length - knob - 2. * f32::from(inset))
            }
            Self::Items { count, gap } => {
                let (count, gap) = (count.max(1) as f32, f32::from(gap));
                let item = (length - gap * (count - 1.)) / count;
                (item, (item + gap) * self.last())
            }
        }
    }

    fn center(self, axis: Axis, length: f32, place: f32) -> f32 {
        let (lens, room) = self.measure(axis, length);
        let inset = match self {
            Self::Knob { inset, .. } => f32::from(inset),
            Self::Items { .. } => 0.,
        };
        inset + lens / 2. + place / self.last() * room
    }

    fn place(self, axis: Axis, length: f32, center: f32) -> f32 {
        let (_, room) = self.measure(axis, length);
        let place = (center - self.center(axis, length, 0.)) / room.max(1.) * self.last();
        let last = match self {
            Self::Items { count, .. } => count.max(1) as f32 - 1.,
            Self::Knob { .. } => 1.,
        };
        place.clamp(0., last)
    }

    /// The knob or item at a place of a control with these bounds.
    fn bounds(self, axis: Axis, control: Bounds<Pixels>, place: f32) -> Bounds<Pixels> {
        let length = control.size.along(axis);
        let along = px(self.center(axis, length.into(), place));
        let center = match axis {
            Axis::Horizontal => point(control.left() + along, control.center().y),
            Axis::Vertical => point(control.center().x, control.top() + along),
        };
        let size = match self {
            Self::Knob { size, .. } => size,
            Self::Items { .. } => {
                let along = px(self.measure(axis, length.into()).0);
                match axis {
                    Axis::Horizontal => size(along, control.size.height),
                    Axis::Vertical => size(control.size.width, along),
                }
            }
        };
        Bounds::centered_at(center, size)
    }
}

type MoveHandler = Rc<dyn Fn(f32, &mut Window, &mut App)>;
type ReleaseHandler = Rc<dyn Fn(Released, &mut Window, &mut App) -> f32>;

/// How a control moves its lens.
pub(crate) struct Track {
    pub axis: Axis,
    pub places: Places,
    /// Where the lens is now, according to the app.
    pub rest: f32,
    /// Whether nothing is chosen, so that there is no lens until something is pressed.
    pub is_empty: bool,
    /// Which place a press goes for.
    pub press: Press,
    pub on_move: Option<MoveHandler>,
    /// Returns the place that was chosen.
    pub on_release: ReleaseHandler,
}

/// What pressing a control away from its lens does.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Press {
    /// Lifts the lens where it is.
    Stay,
    /// Brings the lens under the pointer.
    Jump,
    /// Brings the lens to the item under the pointer.
    Snap,
}

/// Lets the pointer hold the lens anywhere on the control, whose size this takes.
pub(crate) fn handle(lens: Entity<Lens>, track: Track) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| listen(lens, track, &hitbox, window),
    )
    .absolute()
    .inset_0()
}

fn listen(lens: Entity<Lens>, track: Track, hitbox: &Hitbox, window: &mut Window) {
    let track = Rc::new(track);
    let (axis, places, control) = (track.axis, track.places, hitbox.bounds);
    let length = f32::from(control.size.along(axis));
    let along = move |position: Point<Pixels>| f32::from((position - control.origin).along(axis));

    window.on_mouse_event({
        let (lens, track, hitbox) = (lens.clone(), track.clone(), hitbox.clone());
        move |event: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble
                || event.button != MouseButton::Left
                || !hitbox.is_hovered(window)
            {
                return;
            }
            // A control in a toolbar must not move the window as well.
            cx.stop_propagation();
            let pointer = along(event.position);
            let before = lens.read(cx).destination(track.rest);
            let under = places.place(axis, length, pointer);
            let is_on_lens = places
                .bounds(axis, control, before)
                .contains(&event.position);
            let place = match track.press {
                Press::Stay => before,
                Press::Jump if is_on_lens => before,
                Press::Jump => under,
                Press::Snap => under.round(),
            };
            lens.update(cx, |lens, cx| {
                if track.is_empty && lens.lift.position < 0.01 {
                    lens.place.position = place;
                }
                lens.hold = Some(Hold {
                    start: event.position,
                    grab: pointer - places.center(axis, length, place),
                    place,
                    is_drag: false,
                });
                lens.chosen = None;
                cx.notify();
            });
            if let Some(on_move) = &track.on_move
                && place != before
            {
                on_move(place, window, cx);
            }
        }
    });
    window.on_mouse_event({
        let (lens, track) = (lens.clone(), track.clone());
        move |event: &MouseMoveEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture {
                return;
            }
            let Some(hold) = lens.read(cx).hold else {
                return;
            };
            if event.pressed_button != Some(MouseButton::Left) {
                // The button was released where the window didn't hear about it.
                lens.update(cx, |lens, cx| {
                    lens.hold = None;
                    cx.notify();
                });
                return;
            }
            let place = places.place(axis, length, along(event.position) - hold.grab);
            let moved = event.position - hold.start;
            let is_drag = hold.is_drag || f32::from(moved.x).hypot(moved.y.into()) > DRAG_THRESHOLD;
            if !is_drag {
                return;
            }
            lens.update(cx, |lens, cx| {
                lens.hold = Some(Hold {
                    place,
                    is_drag,
                    ..hold
                });
                cx.notify();
            });
            if let Some(on_move) = &track.on_move
                && place != hold.place
            {
                on_move(place, window, cx);
            }
        }
    });
    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
        if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
            return;
        }
        let Some(hold) = lens.update(cx, |lens, _| lens.hold.take()) else {
            return;
        };
        let released = Released {
            place: hold.place,
            is_drag: hold.is_drag,
        };
        let chosen = (track.on_release)(released, window, cx);
        let now = cx.background_executor().now();
        lens.update(cx, |lens, cx| {
            lens.choose(chosen, track.rest, now);
            cx.notify();
        });
    });
}

/// How a lens looks.
#[derive(Clone, Copy)]
pub(crate) struct LensLook {
    pub axis: Axis,
    /// The color of the knob it turns into, if it isn't only there while it is held.
    pub knob: Option<Hsla>,
    /// How much larger the lens is than what it turns from.
    pub growth: Size<Pixels>,
    /// How much it enlarges what is below it.
    pub magnification: f32,
}

/// Paints the lens over the knob or highlight that has these bounds.
fn paint_lens(
    lens: &Lens,
    knob: Bounds<Pixels>,
    look: LensLook,
    environment: &Environment,
    window: &mut Window,
) {
    let lift = lens.lift();
    if look.knob.is_none() && lift <= 0.002 {
        return;
    }
    let clarity = lift.clamp(0., 1.);
    let bounds = Bounds::centered_at(
        knob.center(),
        size(
            knob.size.width + look.growth.width * lift,
            knob.size.height + look.growth.height * lift,
        ),
    );
    let thickness = f32::from(bounds.size.width.min(bounds.size.height));
    let white = |alpha: f32| gpui::white().opacity(alpha);
    let dark = if environment.dark { 1. } else { 0. };
    // A white knob has to stand out from a white surface.
    let knob_shadow = match look.knob {
        Some(_) => (1. - clarity) * (0.2 - 0.12 * dark),
        None => 0.,
    };
    let style = GlassStyle {
        // It is blurry on the way from one to the other.
        blur_radius: px(5. * (1. - clarity)),
        refraction_height: px(thickness * 0.3),
        refraction_amount: px(-thickness * 0.26 * clarity),
        magnification: 1. + (look.magnification - 1.) * clarity,
        dispersion: 0.6 * clarity,
        brightness: 0.03 * clarity * dark,
        tint: look
            .knob
            .map_or(white(0.), |knob| knob.opacity(1. - clarity))
            .into(),
        inner_glow: 0.12 * clarity,
        inner_glow_radius: px(thickness * 0.2),
        rim: white((0.2 + 0.25 * (1. - dark)) * clarity).into(),
        rim_width: px(1.),
        rim_ambient: 0.35,
        contact_shadow: 0.55 * clarity + knob_shadow,
        shadow: (0.05 + 0.11 * dark) * clarity + 0.5 * knob_shadow,
        shadow_radius: px(9.),
        shadow_offset: px(4.),
        ..GlassStyle::default()
    };
    let stretch = 1. + lens.stretch.position * clarity;
    let deform = GlassDeform {
        stretch: match look.axis {
            Axis::Horizontal => [stretch, 1. / stretch],
            Axis::Vertical => [1. / stretch, stretch],
        },
        ..GlassDeform::default()
    };
    window.paint_glass(
        bounds,
        gpui::Corners::all(px(thickness / 2.)),
        &style,
        &deform,
    );
}

/// Shows the lens on top of a control, whose size this takes. While it is larger than the control,
/// nothing covers or cuts it.
pub(crate) fn view(
    lens: &Entity<Lens>,
    places: Places,
    look: LensLook,
    environment: Environment,
    cx: &App,
) -> impl IntoElement + use<> {
    let is_lifted = lens.read(cx).lift() > 0.002;
    let lens = lens.clone();
    let glass = canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let lens = lens.read(cx);
            let knob = places.bounds(look.axis, bounds, lens.place());
            paint_lens(lens, knob, look, &environment, window);
        },
    )
    .size_full();
    div().absolute().inset_0().map(|place| {
        if is_lifted {
            place.child(deferred(glass))
        } else {
            place.child(glass)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn run(lens: &mut Lens, now: &mut Instant, seconds: f32, rest: f32) -> bool {
        let mut is_moving = true;
        for _ in 0..(seconds * 120.).ceil() as usize {
            *now += Duration::from_secs_f32(1. / 120.);
            is_moving = lens.step(*now, rest, 20.);
        }
        is_moving
    }

    fn hold(place: f32) -> Option<Hold> {
        Some(Hold {
            start: Point::default(),
            grab: 0.,
            place,
            is_drag: true,
        })
    }

    #[test]
    fn lifts_while_held_and_comes_to_rest() {
        let (mut lens, mut now) = (Lens::new(0.), Instant::now());
        lens.hold = hold(1.);
        assert!(!run(&mut lens, &mut now, 2., 0.));
        assert_eq!((lens.place(), lens.lift()), (1., 1.));
        lens.hold = None;
        assert!(!run(&mut lens, &mut now, 2., 0.));
        assert_eq!((lens.place(), lens.lift()), (0., 0.));
    }

    #[test]
    fn waits_for_the_app_to_confirm_a_choice() {
        let (mut lens, mut now) = (Lens::new(0.), Instant::now());
        lens.choose(1., 0., now);
        run(&mut lens, &mut now, 0.8, 0.);
        assert!(
            (lens.place() - 1.).abs() < 0.01,
            "it should not go back yet"
        );
        run(&mut lens, &mut now, 0.1, 1.);
        assert!(lens.chosen.is_none());
        assert_eq!(lens.destination(1.), 1.);
    }

    #[test]
    fn places_are_where_the_items_are() {
        let places = Places::Items {
            count: 3,
            gap: px(2.),
        };
        let control = Bounds::new(point(px(10.), px(20.)), size(px(100.), px(100.)));
        let last = places.bounds(Axis::Vertical, control, 2.);
        assert_eq!((last.top(), last.bottom()), (px(88.), px(120.)));
        assert_eq!(places.place(Axis::Vertical, 100., 84.), 2.);
        assert_eq!(places.place(Axis::Vertical, 100., 500.), 2.);
        assert_eq!(places.place(Axis::Vertical, 100., 50.), 1.);
    }

    #[test]
    fn goes_back_if_the_app_ignores_a_choice() {
        let (mut lens, mut now) = (Lens::new(0.), Instant::now());
        lens.choose(1., 0., now);
        assert!(!run(&mut lens, &mut now, 3., 0.));
        assert_eq!(lens.place(), 0.);
    }
}
