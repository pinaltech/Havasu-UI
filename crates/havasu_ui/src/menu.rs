use crate::{Environment, Glass, GlassEffectExt, GlassShape, Symbol};
use gpui::{
    Anchor, App, Bounds, ElementId, FontWeight, IntoElement, KeyDownEvent, MouseButton, Pixels,
    Point, RenderOnce, Role, ScrollHandle, SharedString, Size, Window, anchored, deferred, div,
    point, prelude::*, px, white,
};
use std::rc::Rc;

type Action = Rc<dyn Fn(&mut Window, &mut App)>;

struct Item {
    title: SharedString,
    is_checked: bool,
    action: Option<Action>,
}

/// Where a menu opens.
#[derive(Clone, Copy, Debug)]
enum Place {
    Pointer(Point<Pixels>),
    Below(Bounds<Pixels>),
    Above(Bounds<Pixels>),
}

/// A list of actions on glass, like SwiftUI's `Menu`.
///
/// It is open for as long as it is rendered, above everything else in the window. The view that
/// shows it has to stop doing so when [`on_dismiss`](Self::on_dismiss) is called, which also
/// happens after an item was chosen.
#[derive(IntoElement)]
pub struct Menu {
    id: ElementId,
    place: Place,
    /// `None` separates the items around it.
    items: Vec<Option<Item>>,
    on_dismiss: Option<Action>,
}

impl Menu {
    fn with_place(id: impl Into<ElementId>, place: Place) -> Self {
        Self {
            id: id.into(),
            place,
            items: Vec::new(),
            on_dismiss: None,
        }
    }

    /// A menu whose corner is at this point of the window, such as where the pointer was clicked.
    pub fn at(id: impl Into<ElementId>, position: Point<Pixels>) -> Self {
        Self::with_place(id, Place::Pointer(position))
    }

    /// A menu that hangs from a button with these bounds.
    pub fn below(id: impl Into<ElementId>, button: Bounds<Pixels>) -> Self {
        Self::with_place(id, Place::Below(button))
    }

    /// A menu that stands on a button with these bounds.
    pub fn above(id: impl Into<ElementId>, button: Bounds<Pixels>) -> Self {
        Self::with_place(id, Place::Above(button))
    }

    /// Adds an item. It is disabled if it has no action.
    pub fn item<F: Fn(&mut Window, &mut App) + 'static>(
        mut self,
        title: impl Into<SharedString>,
        is_checked: bool,
        action: Option<F>,
    ) -> Self {
        self.items.push(Some(Item {
            title: title.into(),
            is_checked,
            action: action.map(|action| Rc::new(action) as Action),
        }));
        self
    }

    /// Adds a line between two items.
    pub fn separator(mut self) -> Self {
        self.items.push(None);
        self
    }

    /// Sets what happens when the menu should close.
    pub fn on_dismiss(mut self, action: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(action));
        self
    }
}

impl RenderOnce for Menu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        const GAP: Pixels = px(6.);
        const RADIUS: Pixels = px(13.);
        const PADDING: Pixels = px(5.);
        const MARGIN: Pixels = px(8.);

        let environment = Environment::of(window, cx);
        let dismiss = self.on_dismiss.unwrap_or_else(|| Rc::new(|_, _| {}));
        let has_checks = self.items.iter().flatten().any(|item| item.is_checked);
        let checked = self
            .items
            .iter()
            .position(|item| item.as_ref().is_some_and(|item| item.is_checked));
        let Size { width, height } = window.viewport_size();
        // A menu that is too long for the window starts at what is chosen.
        let scroll = window.use_keyed_state("menu-scroll", cx, |_, _| {
            let scroll = ScrollHandle::new();
            if let Some(index) = checked {
                scroll.scroll_to_item(index);
            }
            scroll
        });
        let scroll = scroll.read(cx).clone();
        let rows = self.items.into_iter().enumerate().map(|(index, item)| {
            let Some(item) = item else {
                return div()
                    .mx(px(10.))
                    .my(px(5.))
                    .h(px(1.))
                    .bg(environment.fill())
                    .into_any_element();
            };
            let is_enabled = item.action.is_some();
            let accent = environment.accent;
            let dismiss = dismiss.clone();
            div()
                .id(index)
                .role(Role::MenuItem)
                .aria_label(item.title.clone())
                .flex()
                .items_center()
                .h(px(24.))
                .px(px(9.))
                .rounded(RADIUS - PADDING)
                .whitespace_nowrap()
                .when(!is_enabled, |row| {
                    row.text_color(environment.label().opacity(0.3))
                })
                .when(has_checks, |row| {
                    row.child(div().flex_none().w(px(18.)).when(item.is_checked, |check| {
                        check.child(
                            Symbol::CHECKMARK
                                .view()
                                .point_size(px(10.))
                                .weight(FontWeight::SEMIBOLD),
                        )
                    }))
                })
                .child(item.title)
                .when_some(item.action, |row, action| {
                    row.hover(|row| row.bg(accent.opacity(0.9)).text_color(contrasting(accent)))
                        .on_click(move |_, window, cx| {
                            dismiss(window, cx);
                            action(window, cx);
                        })
                })
                .into_any_element()
        });

        // Text has to stay readable whatever is behind the menu, so it hides more than a button.
        let tint = if environment.dark {
            gpui::hsla(0., 0., 0.13, 0.72)
        } else {
            white().opacity(0.72)
        };
        let menu = div()
            .id(self.id)
            .role(Role::Menu)
            .occlude()
            .flex()
            .flex_col()
            .min_w(px(140.))
            .p(PADDING)
            .text_size(px(13.))
            .line_height(px(16.))
            .font_weight(FontWeight::NORMAL)
            .text_color(environment.label())
            .child(
                div()
                    .id("items")
                    .max_h(height - (MARGIN + PADDING) * 2.)
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .children(rows),
            )
            .glass_effect(
                "glass",
                Glass::regular().tint(tint),
                GlassShape::RoundedRectangle(RADIUS),
            );

        let place = match self.place {
            Place::Pointer(position) => anchored().position(position),
            Place::Below(button) => anchored()
                .anchor(Anchor::TopLeft)
                .attach(button, Anchor::BottomLeft)
                .offset(point(px(0.), GAP)),
            Place::Above(button) => anchored()
                .anchor(Anchor::BottomLeft)
                .attach(button, Anchor::TopLeft)
                .offset(point(px(0.), -GAP)),
        };
        let focus = window.use_keyed_state("menu-focus", cx, |window, cx| {
            let focus = cx.focus_handle();
            focus.focus(window, cx);
            focus
        });
        let focus = focus.read(cx).clone();
        // The layer below the menu takes every click that misses it.
        let backdrop = {
            let (left, right, key) = (dismiss.clone(), dismiss.clone(), dismiss);
            div()
                .id("menu-backdrop")
                .track_focus(&focus)
                .occlude()
                .w(width)
                .h(height)
                .on_mouse_down(MouseButton::Left, move |_, window, cx| left(window, cx))
                .on_mouse_down(MouseButton::Right, move |_, window, cx| right(window, cx))
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        key(window, cx);
                    }
                })
        };
        div()
            .absolute()
            .inset_0()
            // Wherever the menu belongs to, its backdrop covers the whole window.
            .child(deferred(anchored().position(Point::default()).child(backdrop)).with_priority(1))
            .child(deferred(place.snap_to_window_with_margin(MARGIN).child(menu)).with_priority(2))
    }
}

/// Black or white, whichever is easier to read on `color`.
pub(crate) fn contrasting(color: gpui::Hsla) -> gpui::Hsla {
    let color = gpui::Rgba::from(color);
    if 0.299 * color.r + 0.587 * color.g + 0.114 * color.b > 0.6 {
        gpui::black()
    } else {
        white()
    }
}
