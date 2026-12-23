//! What pressing and dragging does to a piece of glass.
//!
//! Most numbers come from recordings of SwiftUI's `glassEffect(.regular.interactive())` on iOS 27.
//! Lengths are three quarters of those on iOS, because desktop controls are that much smaller:
//! 13 point text and 36 point toolbar items, rather than 17 and 44 to 48.

use crate::Interaction;
use gpui::{GlassDeform, GlassStyle, Pixels, Point, Size, SpringConfig, SpringState, point, px};
use std::{f32::consts::PI, time::Instant};

/// A spring that would swing back and forth once in `response` seconds, if it had no damping.
/// SwiftUI describes its springs the same way.
pub(crate) const fn spring(response: f32, damping_fraction: f32) -> SpringConfig {
    let frequency = 2. * PI / response;
    SpringConfig::new(frequency * frequency, 2. * damping_fraction * frequency, 1.)
}

/// Swelling up under the pointer. It overshoots a little.
const PRESS: SpringConfig = spring(0.27, 0.63);
/// Following the pointer.
const FOLLOW: SpringConfig = spring(0.15, 1.);
/// Going back to the original shape, which it slightly overshoots.
///
/// iOS wobbles more, with a damping of 0.385. Under a pointer that looks like jelly.
const RELEASE: SpringConfig = spring(0.36, 0.6);
/// Light comes on at once,
const LIGHT_UP: SpringConfig = spring(0.1, 1.);
/// comes on gently under a pointer that doesn't press,
const HOVERED: SpringConfig = spring(0.2, 1.);
/// and goes out slowly.
const LIGHT_DOWN: SpringConfig = spring(0.4, 1.);

/// Opacity of the light all over held glass,
const LIGHT: f32 = 0.25;
/// how much of it there is while the pointer is only over the glass,
const HOVER: f32 = 0.3;
/// and of what is added to it under the pointer.
const GLOW: f32 = 0.18;
/// How far outside the glass the pointer still lights it.
const GLOW_REACH: f32 = 12.;

/// How much longer the longest side of held glass gets. This is half as much as on iOS, where
/// glass has to be seen around a finger, and three times as much as on macOS.
const FLUID_SWELL: f32 = 6.;
const PRESS_SWELL: f32 = 2.;
/// Glass whose shorter side is longer than this swells less.
const LARGE: f32 = 54.;

/// How much longer glass gets when the pointer is as far outside of it as it is long,
///
/// It is relative to the longer side, so wide glass barely moves: on iOS, a card that is 240
/// points wide follows a finger 120 points away by only 2.
const STRETCH: f32 = 0.017;
/// and how much it does at most.
const MAX_STRETCH: f32 = 0.07;

pub(crate) const REST: SpringState = SpringState {
    position: 0.,
    velocity: 0.,
};

/// The state of one piece of interactive glass.
pub(crate) struct GlassMotion {
    is_held: bool,
    is_hovered: bool,
    /// Where the pointer is, relative to the center of the glass, or was when it let go.
    pointer: Point<Pixels>,
    swell: SpringState,
    /// How much longer the glass is along each axis, as a fraction of its size.
    stretch: [SpringState; 2],
    /// Which way it was last pulled. Once let go, it also gets shorter along this axis.
    direction: [f32; 2],
    light: SpringState,
    glow: SpringState,
    last_step: Option<Instant>,
}

impl Default for GlassMotion {
    fn default() -> Self {
        Self {
            is_held: false,
            is_hovered: false,
            pointer: Point::default(),
            swell: REST,
            stretch: [REST; 2],
            direction: [1., 0.],
            light: REST,
            glow: REST,
            last_step: None,
        }
    }
}

impl GlassMotion {
    pub fn is_held(&self) -> bool {
        self.is_held
    }

    /// Whether the glass has its own shape and isn't about to lose it.
    pub fn is_at_rest(&self) -> bool {
        !self.is_held
            && [self.swell, self.glow] == [REST; 2]
            // The light of a pointer that is only over it doesn't change its shape.
            && self.light.position <= HOVER + 0.01
            && self.stretch == [REST; 2]
    }

    /// `position` is relative to the center of the glass, here and below.
    pub fn press(&mut self, position: Point<Pixels>) {
        self.is_held = true;
        self.pointer = position;
    }

    pub fn drag_to(&mut self, position: Point<Pixels>) {
        self.pointer = position;
    }

    pub fn release(&mut self) {
        self.is_held = false;
    }

    /// Says whether the pointer is over the glass, and returns whether that is news.
    pub fn hover(&mut self, is_hovered: bool) -> bool {
        std::mem::replace(&mut self.is_hovered, is_hovered) != is_hovered
    }

    /// Advances to `now`. Returns whether anything is still moving.
    pub fn step(&mut self, now: Instant, size: Size<Pixels>, interaction: Interaction) -> bool {
        // After a pause nothing was moving, so the first frame has nothing to catch up on.
        let elapsed = self
            .last_step
            .map_or(1. / 60., |last| (now - last).as_secs_f32().min(1. / 20.));

        let outside = outside(self.pointer, size);
        let distance = outside[0].hypot(outside[1]);
        let when_held = |value: f32| if self.is_held { value } else { 0. };
        let stretch = match interaction {
            Interaction::Fluid => stretch_towards(self.pointer, distance, size).map(when_held),
            Interaction::Press => [0.; 2],
        };
        let swell = when_held(1.);
        let light = match (self.is_held, self.is_hovered) {
            (true, _) => 1.,
            (false, true) => HOVER,
            (false, false) => 0.,
        };
        let glow = when_held(if distance <= GLOW_REACH { 1. } else { 0. });

        let (swelling, stretching) = if self.is_held {
            (PRESS, FOLLOW)
        } else {
            (RELEASE, RELEASE)
        };
        let lighting = |target: f32| {
            if self.is_held {
                LIGHT_UP
            } else if target > 0. {
                HOVERED
            } else {
                LIGHT_DOWN
            }
        };
        let [stretch_x, stretch_y] = &mut self.stretch;
        let mut is_moving = false;
        for (spring, target, config) in [
            (&mut self.swell, swell, swelling),
            (stretch_x, stretch[0], stretching),
            (stretch_y, stretch[1], stretching),
            (&mut self.light, light, lighting(light)),
            (&mut self.glow, glow, lighting(glow)),
        ] {
            *spring = config.step(*spring, target, elapsed);
            if config.is_settled(*spring, target, 0.0005) {
                *spring = SpringState {
                    position: target,
                    ..REST
                };
            } else {
                is_moving = true;
            }
        }
        if self.is_held {
            let [x, y] = self.stretch.map(|spring| spring.position);
            let length = x.hypot(y);
            if length > 1e-4 {
                self.direction = [x / length, y / length];
            }
        }
        self.last_step = is_moving.then_some(now);
        is_moving
    }

    pub fn deform(&self, size: Size<Pixels>, interaction: Interaction) -> GlassDeform {
        let (width, height) = (f32::from(size.width), f32::from(size.height));
        let [x, y] = self.stretch.map(|spring| spring.position);
        let stretch = x * self.direction[0] + y * self.direction[1];
        let swell = match interaction {
            Interaction::Fluid => FLUID_SWELL,
            Interaction::Press => PRESS_SWELL,
        };
        let swell = swell * (LARGE / width.min(height).max(1.)).min(1.).powf(1.35);
        let scale = 1. + self.swell.position * swell / width.max(height).max(1.);

        // Moving by as much as it gets longer, the glass leans on the side away from the pointer.
        let offset = point(px(x * width * scale), px(y * height * scale));
        GlassDeform {
            stretch: [scale * (1. + stretch), scale / (1. + stretch)],
            angle: self.direction[1].atan2(self.direction[0]),
            offset,
            touch: self.pointer - offset,
            light: LIGHT * self.light.position.max(0.),
            glow: GLOW * self.glow.position.max(0.),
            glow_radius: px(30. + 0.5 * width.min(height)),
        }
    }

    /// Held glass is above its neighbors, where a shadow would make it look like it is floating.
    pub fn lighten_shadow(&self, style: &mut GlassStyle) {
        let remaining = 1. - self.light.position.clamp(0., 1.);
        style.shadow *= remaining;
        style.contact_shadow *= remaining;
    }

    /// The opacity of what is on the glass, which the light under the pointer shines through.
    pub fn content_opacity(&self) -> f32 {
        1. - 0.15 * self.glow.position.clamp(0., 1.)
    }
}

/// How far `position` is outside glass of this size, along each axis.
fn outside(position: Point<Pixels>, size: Size<Pixels>) -> [f32; 2] {
    [
        f32::from(position.x.abs() - size.width / 2.).max(0.),
        f32::from(position.y.abs() - size.height / 2.).max(0.),
    ]
}

/// The stretch of glass that is held by a pointer `distance` outside of it.
///
/// Glass doesn't move at all while the pointer is on it. Beyond that it gives in very little, and
/// the further the pointer is, the harder it resists.
fn stretch_towards(pointer: Point<Pixels>, distance: f32, size: Size<Pixels>) -> [f32; 2] {
    let (x, y) = (f32::from(pointer.x), f32::from(pointer.y));
    let length = x.hypot(y).max(1e-3);
    let side = f32::from(size.width.max(size.height)).max(1.);
    let stretch = MAX_STRETCH * (distance / side * STRETCH / MAX_STRETCH).tanh();
    [x / length * stretch, y / length * stretch]
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;
    use std::time::Duration;

    const CIRCLE: Size<Pixels> = size(px(54.), px(54.));

    struct Held {
        motion: GlassMotion,
        size: Size<Pixels>,
        now: Instant,
    }

    impl Held {
        /// Glass held in the middle, with the pointer then moved to `position`.
        fn new(size: Size<Pixels>, position: Point<Pixels>) -> Self {
            let mut this = Self {
                motion: GlassMotion::default(),
                size,
                now: Instant::now(),
            };
            this.motion.press(Point::default());
            this.motion.drag_to(position);
            assert!(!this.run(2.), "it should come to rest");
            this
        }

        fn at(x: f32) -> Self {
            Self::new(CIRCLE, point(px(x), px(0.)))
        }

        fn run(&mut self, seconds: f32) -> bool {
            let mut is_moving = true;
            for _ in 0..(seconds * 120.).ceil() as usize {
                self.now += Duration::from_secs_f32(1. / 120.);
                is_moving = self.motion.step(self.now, self.size, Interaction::Fluid);
            }
            is_moving
        }

        fn deform(&self) -> GlassDeform {
            self.motion.deform(self.size, Interaction::Fluid)
        }

        /// How far it moved, on the scale of iOS.
        fn offset(&self) -> f32 {
            let offset = self.deform().offset;
            f32::from(offset.x).hypot(offset.y.into()) / 0.75
        }
    }

    #[test]
    fn swells_less_the_larger_it_is() {
        let swell = |width: f32, height: f32| {
            let held = Held::new(size(px(width), px(height)), Point::default());
            width.max(height) * (held.deform().stretch[0] - 1.)
        };
        assert!((swell(54., 54.) - FLUID_SWELL).abs() < 0.01);
        assert!((swell(150., 33.) - FLUID_SWELL).abs() < 0.01);
        // On iOS, a card of 240 by 110 points grows by 9 where a button does by 16.
        assert!((swell(180., 82.5) / FLUID_SWELL - 9. / 16.).abs() < 0.02);
    }

    /// Recorded on iOS: size of the glass, where the finger was from its center, and how far the
    /// glass moved. Ours never moves further, apart from what can't be seen.
    #[test]
    fn follows_a_drag_no_further_than_on_ios() {
        for (width, height, x, y, recorded) in [
            (72., 72., 20., 0., 0.2),
            (72., 72., 80., 0., 1.3),
            (72., 72., 160., 0., 3.7),
            (72., 72., 260., 0., 6.5),
            (48., 48., 260., 0., 4.2),
            (200., 44., 0., 100., 0.5),
            (200., 44., 0., 300., 2.),
            (240., 110., 120., 0., 0.3),
            (240., 110., 240., 0., 2.),
        ] {
            let scaled = |length: f32| px(length * 0.75);
            let held = Held::new(
                size(scaled(width), scaled(height)),
                point(scaled(x), scaled(y)),
            );
            let offset = held.offset();
            assert!(
                offset < recorded + 0.6 && offset > recorded * 0.5 - 0.2,
                "{width}x{height} at {x}, {y} moves by {offset}, but {recorded} on iOS"
            );
        }
    }

    #[test]
    fn never_stretches_far_however_far_the_pointer_goes() {
        let deform = Held::at(1e5).deform();
        assert!(deform.stretch[0] < 60. / 54. * (MAX_STRETCH + 1.001));
        assert!(deform.offset.x < px(4.3));
    }

    #[test]
    fn hovering_only_adds_some_light() {
        let mut held = Held::at(0.);
        held.motion.release();
        assert!(held.motion.hover(true) && !held.motion.hover(true));
        assert!(!held.run(3.));
        let deform = held.deform();
        assert_eq!((deform.stretch, deform.light), ([1., 1.], LIGHT * HOVER));
        assert!(held.motion.is_at_rest());
        held.motion.hover(false);
        assert!(!held.run(3.));
        assert_eq!(held.deform().light, 0.);
    }

    #[test]
    fn only_lights_up_under_a_pointer_that_is_near() {
        let deform = |x| Held::at(x).deform();
        assert_eq!((deform(20.).light, deform(20.).glow), (LIGHT, GLOW));
        assert_eq!((deform(90.).light, deform(90.).glow), (LIGHT, 0.));
    }

    #[test]
    fn letting_go_barely_overshoots_and_settles_exactly() {
        let mut held = Held::at(195.);
        held.motion.release();
        let mut smallest = f32::MAX;
        for _ in 0..60 {
            held.run(1. / 120.);
            smallest = smallest.min(held.deform().stretch[0] * 54.);
        }
        assert!((52. ..54.).contains(&smallest), "{smallest}");
        assert!(!held.run(3.));
        assert_eq!(held.deform().stretch, [1., 1.]);
        assert_eq!(held.deform().offset, Point::default());
    }

    #[test]
    fn press_interaction_stays_in_place() {
        let mut motion = GlassMotion::default();
        motion.press(point(px(300.), px(0.)));
        motion.step(Instant::now(), CIRCLE, Interaction::Press);
        assert_eq!(
            motion.deform(CIRCLE, Interaction::Press).offset,
            Point::default()
        );
    }
}
