use crate::{Environment, Glass, GlassShape, Interaction, motion::GlassMotion};
use gpui::{
    AnyElement, App, Bounds, DispatchPhase, Element, ElementId, Empty, GlobalElementId, Hitbox,
    HitboxBehavior, InspectorElementId, IntoElement, LayoutId, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Window,
};
use std::{cell::RefCell, panic::Location, rc::Rc};

type SharedMotion = Rc<RefCell<GlassMotion>>;
/// Where a [`GlassSurface`] leaves its motion for its [`GlassBody`].
type MotionSlot = Rc<RefCell<Option<SharedMotion>>>;

/// Puts glass behind an element, like SwiftUI's `glassEffect(_:in:)`.
pub trait GlassEffectExt: IntoElement + Sized {
    /// Puts `glass` cut into `shape` behind this element. The `id` ties the glass to its
    /// movement from one frame to the next, so it must be unique among its siblings.
    fn glass_effect(
        self,
        id: impl Into<ElementId>,
        glass: Glass,
        shape: GlassShape,
    ) -> GlassSurface {
        GlassSurface {
            id: id.into(),
            glass,
            shape,
            rises: true,
            motion: MotionSlot::default(),
            child: self.into_any_element(),
        }
    }
}

impl<E: IntoElement> GlassEffectExt for E {}

/// A piece of glass with an element on it. See [`GlassEffectExt::glass_effect`].
pub struct GlassSurface {
    id: ElementId,
    glass: Glass,
    shape: GlassShape,
    rises: bool,
    motion: MotionSlot,
    child: AnyElement,
}

impl GlassSurface {
    /// Whether the glass is above everything else while it is held and until it settles, which it
    /// is by default. Turn this off for glass that has to stay behind something, such as a label
    /// that isn't its child.
    pub fn rises(mut self, rises: bool) -> Self {
        self.rises = rises;
        self
    }
}

impl Element for GlassSurface {
    type RequestLayoutState = AnyElement;
    /// Whether it is above everything else, and so painted later.
    type PrepaintState = bool;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut body = GlassBody {
            glass: self.glass,
            shape: self.shape,
            motion: self.motion.clone(),
            child: std::mem::replace(&mut self.child, Empty.into_any_element()),
        }
        .into_any_element();
        (body.request_layout(window, cx), body)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        body: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let motion = id
            .filter(|_| self.glass.get_interaction().is_some())
            .map(|id| {
                window.with_element_state(id, |state, _| {
                    let motion: SharedMotion = state.unwrap_or_default();
                    (motion.clone(), motion)
                })
            });
        let is_above = self.rises
            && motion
                .as_ref()
                .is_some_and(|motion| !motion.borrow().is_at_rest());
        *self.motion.borrow_mut() = motion;
        if is_above {
            let body = std::mem::replace(body, Empty.into_any_element());
            let mask = window.content_mask();
            window.defer_draw(body, window.element_offset(), 0, Some(mask));
        } else {
            body.prepaint(window, cx);
        }
        is_above
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        body: &mut AnyElement,
        is_above: &mut bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        if !*is_above {
            body.paint(window, cx);
        }
    }
}

/// What a [`GlassSurface`] paints, either in its place or above everything else.
struct GlassBody {
    glass: Glass,
    shape: GlassShape,
    motion: MotionSlot,
    child: AnyElement,
}

impl Element for GlassBody {
    type RequestLayoutState = ();
    type PrepaintState = Option<Hitbox>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Hitbox> {
        let hitbox = self
            .glass
            .get_interaction()
            .map(|_| window.insert_hitbox(bounds, HitboxBehavior::BlockMouseExceptScroll));
        self.child.prepaint(window, cx);
        hitbox
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        hitbox: &mut Option<Hitbox>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let environment = Environment::of(window, cx);
        let style = self
            .glass
            .resolve(bounds.size, &environment)
            .map(|style| self.shape.cut(style));
        let corner_radii = self.shape.corner_radii(bounds.size);

        let (Some(motion), Some(hitbox), Some(interaction)) = (
            self.motion.take(),
            hitbox.take(),
            self.glass.get_interaction(),
        ) else {
            if let Some(style) = style {
                window.paint_glass(bounds, corner_radii, &style, &Default::default());
            }
            self.child.paint(window, cx);
            return;
        };

        if motion
            .borrow_mut()
            .step(cx.background_executor().now(), bounds.size, interaction)
        {
            window.request_animation_frame();
        }
        let deform = motion.borrow().deform(bounds.size, interaction);
        if let Some(mut style) = style {
            motion.borrow().lighten_shadow(&mut style);
            window.paint_glass(bounds, corner_radii, &style, &deform);
        }
        let transformation = deform.content_transformation(bounds.center(), window.scale_factor());
        let opacity = motion.borrow().content_opacity();
        window.with_content_transformation(transformation, |window| {
            window.with_element_opacity(Some(opacity), |window| self.child.paint(window, cx));
        });

        listen(motion, hitbox, interaction, window);
    }
}

/// Lets the pointer move the glass. This never stops an event, so elements on the glass still get
/// their clicks. Elements behind it do not, because the glass is in the way.
fn listen(motion: SharedMotion, hitbox: Hitbox, interaction: Interaction, window: &mut Window) {
    let view = window.current_view();
    let center = hitbox.bounds.center();

    window.on_mouse_event({
        let motion = motion.clone();
        let hitbox = hitbox.clone();
        move |event: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture
                && event.button == MouseButton::Left
                && hitbox.is_hovered(window)
            {
                motion.borrow_mut().press(event.position - center);
                cx.notify(view);
            }
        }
    });
    window.on_mouse_event({
        let (motion, hitbox) = (motion.clone(), hitbox.clone());
        move |event: &MouseMoveEvent, phase, window, cx| {
            let mut motion = motion.borrow_mut();
            if phase != DispatchPhase::Capture {
                return;
            }
            let is_hovered = event.pressed_button.is_none() && hitbox.is_hovered(window);
            if motion.hover(is_hovered) {
                cx.notify(view);
            }
            if !motion.is_held() {
                return;
            }
            let left =
                interaction == Interaction::Press && !hitbox.bounds.contains(&event.position);
            // The button can be released where the window doesn't hear about it.
            if left || event.pressed_button != Some(MouseButton::Left) {
                motion.release();
            } else {
                motion.drag_to(event.position - center);
            }
            cx.notify(view);
        }
    });
    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
        let mut motion = motion.borrow_mut();
        if phase == DispatchPhase::Capture && event.button == MouseButton::Left && motion.is_held()
        {
            motion.release();
            motion.hover(hitbox.is_hovered(window));
            cx.notify(view);
        }
    });
}
