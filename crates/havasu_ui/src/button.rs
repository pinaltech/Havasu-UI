use crate::{Environment, Glass, GlassEffectExt, GlassShape, Interaction, Symbol};
use gpui::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, Hsla, IntoElement, Pixels, RenderOnce,
    Role, SharedString, Size, Window, div, prelude::*, px, transparent_black, white,
};
use std::rc::Rc;

/// How large controls are, like SwiftUI's `ControlSize`. The measures are those of macOS 27.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum ControlSize {
    /// 13 points high.
    Mini,
    /// 20 points high.
    Small,
    /// 24 points high.
    #[default]
    Regular,
    /// 28 points high.
    Large,
    /// 36 points high, as large as the items of a toolbar.
    ExtraLarge,
}

impl ControlSize {
    /// How high buttons, pickers and the like are.
    pub fn height(self) -> Pixels {
        px([13., 20., 24., 28., 36.][self as usize])
    }

    /// The space on each side of a button's label.
    pub fn padding(self) -> Pixels {
        px([8., 10., 12., 14., 18.][self as usize])
    }

    /// The size of a button's label.
    pub fn font_size(self) -> Pixels {
        px([9., 11., 13., 13., 13.][self as usize])
    }
}

/// How a button looks, like SwiftUI's `buttonStyle(_:)`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ButtonStyle {
    /// Regular glass.
    #[default]
    Glass,
    /// Glass in the accent color, for the most important action.
    GlassProminent,
    /// A glass of your own.
    Custom(Glass),
    /// Only a label.
    Borderless,
}

/// The outline of a button, like SwiftUI's `buttonBorderShape(_:)`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ButtonBorderShape {
    /// Fully rounded ends.
    #[default]
    Capsule,
    /// As wide as it is high.
    Circle,
    /// Corners with this radius.
    RoundedRectangle(Pixels),
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A glass button. It swells and lights up when it is pressed, and stretches when it is dragged.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    title: SharedString,
    title_visible: bool,
    symbol: Option<Symbol>,
    symbol_font: Option<(Pixels, FontWeight)>,
    font_size: Option<Pixels>,
    font_weight: FontWeight,
    style: ButtonStyle,
    size: ControlSize,
    frame: Option<Size<Pixels>>,
    shape: ButtonBorderShape,
    tint: Option<Hsla>,
    label_color: Option<Hsla>,
    interaction: Interaction,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl Button {
    /// A button with a text label.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            title_visible: true,
            symbol: None,
            symbol_font: None,
            font_size: None,
            font_weight: FontWeight::MEDIUM,
            style: ButtonStyle::default(),
            size: ControlSize::default(),
            frame: None,
            shape: ButtonBorderShape::default(),
            tint: None,
            label_color: None,
            interaction: Interaction::default(),
            disabled: false,
            on_click: None,
        }
    }

    /// A button with only an icon. The title is still what screen readers say.
    pub fn icon(id: impl Into<ElementId>, title: impl Into<SharedString>, symbol: Symbol) -> Self {
        Self {
            title_visible: false,
            symbol: Some(symbol),
            ..Self::new(id, title)
        }
    }

    /// Puts an icon in front of the title.
    pub fn symbol(mut self, symbol: Symbol) -> Self {
        self.symbol = Some(symbol);
        self
    }

    /// Makes the icon fit text of this size and weight, instead of fitting the title.
    pub fn symbol_font(mut self, size: impl Into<Pixels>, weight: FontWeight) -> Self {
        self.symbol_font = Some((size.into(), weight));
        self
    }

    /// Sets the size and weight of the title, instead of those that fit the control size.
    pub fn font(mut self, size: impl Into<Pixels>, weight: FontWeight) -> Self {
        self.font_size = Some(size.into());
        self.font_weight = weight;
        self
    }

    /// Sets how the button looks.
    pub fn button_style(mut self, style: ButtonStyle) -> Self {
        self.style = style;
        self
    }

    /// Sets how large the button is.
    pub fn control_size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Sets the exact size of the button, whatever its label and control size.
    pub fn frame(mut self, width: impl Into<Pixels>, height: impl Into<Pixels>) -> Self {
        self.frame = Some(gpui::size(width.into(), height.into()));
        self
    }

    /// Sets the outline.
    pub fn border_shape(mut self, shape: ButtonBorderShape) -> Self {
        self.shape = shape;
        self
    }

    /// Colors the glass of a prominent button, or the label of any other.
    pub fn tint(mut self, color: impl Into<Hsla>) -> Self {
        self.tint = Some(color.into());
        self
    }

    /// Sets the color of the label, whatever the style and tint.
    pub fn label_color(mut self, color: impl Into<Hsla>) -> Self {
        self.label_color = Some(color.into());
        self
    }

    /// Sets how the glass reacts to being pressed.
    pub fn interaction(mut self, interaction: Interaction) -> Self {
        self.interaction = interaction;
        self
    }

    /// Dims the button and ignores clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets what the button does.
    pub fn on_click(
        mut self,
        action: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(action));
        self
    }

    /// Makes the button a circle if it has no title.
    pub(crate) fn icon_border_shape(mut self) -> Self {
        if !self.title_visible {
            self.shape = ButtonBorderShape::Circle;
        }
        self
    }

    fn glass(&self, environment: &Environment) -> Glass {
        let glass = match self.style {
            ButtonStyle::Glass => Glass::regular(),
            // Color is what makes a window look active, so inactive ones have none.
            ButtonStyle::GlassProminent if environment.active && !self.disabled => {
                Glass::regular().tint(self.tint.unwrap_or(environment.accent).opacity(0.92))
            }
            ButtonStyle::GlassProminent => Glass::regular(),
            ButtonStyle::Custom(glass) => glass,
            ButtonStyle::Borderless => Glass::identity(),
        };
        if self.disabled {
            glass
        } else {
            glass.interaction(self.interaction)
        }
    }

    fn resolve_label_color(&self, environment: &Environment) -> Hsla {
        let color = self.label_color.unwrap_or_else(|| match self.style {
            ButtonStyle::GlassProminent if environment.active && !self.disabled => white(),
            ButtonStyle::GlassProminent => environment.label(),
            _ => self.tint.unwrap_or(environment.label()),
        });
        color.opacity(match (self.disabled, environment.active) {
            (true, _) => 0.35,
            (false, false) if self.label_color.is_none() => {
                if self.title_visible {
                    0.65
                } else {
                    0.45
                }
            }
            _ => 1.,
        })
    }

    /// The label and what makes it clickable, without the glass.
    pub(crate) fn into_label(self, environment: &Environment) -> AnyElement {
        let padding = self.size.padding();
        self.into_label_with_padding(padding, environment)
    }

    pub(crate) fn into_label_with_padding(
        self,
        padding: Pixels,
        environment: &Environment,
    ) -> AnyElement {
        const FOCUS_RING: Pixels = px(2.);

        let color = self.resolve_label_color(environment);
        let accent = environment.accent;
        let font_size = self.font_size.unwrap_or(self.size.font_size());
        let radius = match self.shape {
            ButtonBorderShape::RoundedRectangle(radius) => radius,
            _ => px(9999.),
        };
        let height = self.size.height();
        let (symbol_size, symbol_weight) =
            self.symbol_font.unwrap_or((font_size, self.font_weight));
        div()
            .id("label")
            .map(|label| match (self.frame, self.shape) {
                (Some(size), _) => label.w(size.width).h(size.height),
                (None, ButtonBorderShape::Circle) => label.size(height),
                _ => label.h(height).min_w(height).px(padding - FOCUS_RING),
            })
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(font_size * 0.4)
            .rounded(radius)
            .border(FOCUS_RING)
            .border_color(transparent_black())
            .text_size(font_size)
            .line_height(font_size * 1.25)
            .font_weight(self.font_weight)
            .text_color(color)
            .whitespace_nowrap()
            .children(self.symbol.map(|symbol| {
                symbol
                    .view()
                    .point_size(symbol_size)
                    .weight(symbol_weight)
                    .color(color)
            }))
            .role(Role::Button)
            .aria_label(self.title.clone())
            .when(self.title_visible, |label| label.child(self.title))
            .when(!self.disabled, |label| {
                label
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(move |style| style.border_color(accent.opacity(0.8)))
                    .when_some(self.on_click, |label, action| {
                        label.on_click(move |event, window, cx| action(event, window, cx))
                    })
            })
            .into_any_element()
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let environment = Environment::of(window, cx);
        let glass = self.glass(&environment);
        let shape = match self.shape {
            ButtonBorderShape::RoundedRectangle(radius) => GlassShape::RoundedRectangle(radius),
            _ => GlassShape::Capsule,
        };
        let id = self.id.clone();
        self.into_label(&environment).glass_effect(id, glass, shape)
    }
}
