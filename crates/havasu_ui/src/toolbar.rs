use crate::{Button, ControlSize, Environment, Glass, GlassEffectExt, GlassShape, WindowButtons};
use gpui::{
    AnyElement, App, ElementId, FontWeight, IntoElement, MouseButton, Pixels, RenderOnce,
    SharedString, Window, WindowControlArea, div, prelude::*, px,
};

/// Buttons that share one piece of glass, like SwiftUI's `ToolbarItemGroup`.
#[derive(Default)]
pub struct ToolbarGroup {
    buttons: Vec<Button>,
}

impl ToolbarGroup {
    /// An empty group.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a button. The group replaces its style and size.
    pub fn button(mut self, button: Button) -> Self {
        self.buttons.push(button);
        self
    }
}

impl From<Button> for ToolbarGroup {
    fn from(button: Button) -> Self {
        Self::new().button(button)
    }
}

enum Item {
    Group(ToolbarGroup),
    Title(SharedString),
    Spacer,
    Element(AnyElement),
}

/// The bar along the top of a window.
///
/// Dragging it moves the window, and it leaves room for the window's own buttons, or draws them
/// where the system doesn't.
#[derive(IntoElement)]
pub struct Toolbar {
    id: ElementId,
    items: Vec<Item>,
    symbol_size: Pixels,
    has_window_buttons: bool,
}

impl Toolbar {
    /// How high a toolbar is.
    pub const HEIGHT: Pixels = px(52.);
    const MARGIN: Pixels = px(8.);

    /// An empty toolbar.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            symbol_size: px(17.),
            has_window_buttons: true,
        }
    }

    /// Adds a button, or several that share their glass.
    pub fn item(mut self, group: impl Into<ToolbarGroup>) -> Self {
        self.items.push(Item::Group(group.into()));
        self
    }

    /// Adds a title.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.items.push(Item::Title(title.into()));
        self
    }

    /// Pushes what comes before and after it apart, like SwiftUI's `ToolbarSpacer(.flexible)`.
    pub fn spacer(mut self) -> Self {
        self.items.push(Item::Spacer);
        self
    }

    /// Adds any other element.
    pub fn child(mut self, element: impl IntoElement) -> Self {
        self.items.push(Item::Element(element.into_any_element()));
        self
    }

    /// Makes icons as large as text of this size.
    pub fn symbol_size(mut self, size: impl Into<Pixels>) -> Self {
        self.symbol_size = size.into();
        self
    }

    /// Whether this is the bar with the window's close button. It is, unless told otherwise.
    pub fn window_buttons(mut self, has_window_buttons: bool) -> Self {
        self.has_window_buttons = has_window_buttons;
        self
    }
}

impl RenderOnce for Toolbar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let environment = Environment::of(window, cx);
        let symbol_size = self.symbol_size;
        let window_buttons = || self.has_window_buttons.then(WindowButtons::new);
        let (leading, trailing) = if WindowButtons::ARE_LEADING {
            (window_buttons(), None)
        } else {
            (None, window_buttons())
        };
        div()
            .id(self.id)
            .flex()
            .flex_none()
            .w_full()
            .h(Self::HEIGHT)
            .px(Self::MARGIN)
            .gap(Self::MARGIN)
            .items_center()
            .window_control_area(WindowControlArea::Drag)
            .on_mouse_down(MouseButton::Left, |event, window, _| {
                if event.click_count == 2 {
                    #[cfg(target_os = "macos")]
                    window.titlebar_double_click();
                    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
                    window.zoom_window();
                } else {
                    window.start_window_move();
                }
            })
            .children(leading)
            .children(self.items.into_iter().enumerate().map(|(index, item)| {
                match item {
                    Item::Spacer => div().flex_1().into_any_element(),
                    Item::Element(element) => element,
                    Item::Title(title) => div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(environment.label())
                        .whitespace_nowrap()
                        .child(title)
                        .into_any_element(),
                    Item::Group(group) => {
                        let is_single = group.buttons.len() == 1;
                        div()
                            .flex()
                            .flex_none()
                            .children(group.buttons.into_iter().enumerate().map(
                                |(index, button)| {
                                    let button = button
                                        .control_size(ControlSize::ExtraLarge)
                                        .symbol_font(symbol_size, FontWeight::NORMAL)
                                        // An icon on its own is a circle.
                                        .when(is_single, |button| button.icon_border_shape());
                                    div()
                                        .id(index)
                                        .child(button.into_label_with_padding(px(9.), &environment))
                                },
                            ))
                            .glass_effect(
                                index,
                                Glass::regular().interactive(),
                                GlassShape::Capsule,
                            )
                            .into_any_element()
                    }
                }
            }))
            .children(trailing)
    }
}
