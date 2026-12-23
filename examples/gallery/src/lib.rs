//! Every control of HavasuUI, on top of a sunset over the lake.

use havasu_ui::{
    gpui::{
        Bounds, FontWeight, PathBuilder, Pixels, canvas, fill, linear_color_stop, linear_gradient,
        point, size,
    },
    prelude::*,
};

const SIZES: [(&str, ControlSize); 5] = [
    ("Mini", ControlSize::Mini),
    ("Small", ControlSize::Small),
    ("Regular", ControlSize::Regular),
    ("Large", ControlSize::Large),
    ("Extra large", ControlSize::ExtraLarge),
];

/// The gallery's window, without its content.
pub fn window() -> GlassWindow {
    GlassWindow::new("HavasuUI gallery")
        .size(760., 600.)
        .min_size(620., 480.)
}

pub struct Gallery {
    clicks: usize,
    is_scenery_visible: bool,
    material: usize,
    blur: f32,
    name: SharedString,
    season: usize,
    boats: i64,
}

impl Gallery {
    pub fn build(cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            clicks: 0,
            is_scenery_visible: true,
            material: 0,
            blur: 0.4,
            name: "Lake Havasu".into(),
            season: 0,
            boats: 12,
        })
    }

    fn click(&mut self, cx: &mut Context<Self>) {
        self.clicks += 1;
        cx.notify();
    }

    fn buttons(
        &self,
        style: ButtonStyle,
        name: &'static str,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .children(SIZES.map(|(title, size)| {
                Button::new((name, size as usize), title)
                    .button_style(style)
                    .control_size(size)
                    .on_click(cx.listener(|this, _, _, cx| this.click(cx)))
            }))
    }

    fn card(&self, environment: &Environment) -> impl IntoElement {
        let glass = match self.material {
            0 => Glass::regular(),
            1 => Glass::clear(),
            _ => Glass::regular().tint(hsla(0.08, 0.9, 0.55, 0.45)),
        };
        let size = size(px(230.), px(130.));
        let glass = glass
            .resolve(size, environment)
            .map_or(Glass::identity(), |mut style| {
                style.blur_radius = px(self.blur * 24.);
                Glass::custom(style)
            });
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(size.width)
            .h(size.height)
            .p(px(18.))
            .justify_between()
            .child(
                div()
                    .text_size(px(17.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Drag me"),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .child("Glass bends what is behind it, most of all along its edge."),
            )
            .glass_effect(
                "card",
                glass.interactive(),
                GlassShape::RoundedRectangle(px(26.)),
            )
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let environment = Environment::of(window, cx);
        let is_dark = environment.dark;
        let icon = |id: &'static str, symbol| {
            Button::icon(id, id, symbol)
                .on_click(cx.listener(|this: &mut Self, _, _, cx| this.click(cx)))
        };
        let toolbar = Toolbar::new("toolbar")
            .item(
                ToolbarGroup::new()
                    .button(icon("Back", Symbol::CHEVRON_LEFT))
                    .button(icon("Forward", Symbol::CHEVRON_RIGHT)),
            )
            .title(format!("{}, {} clicks", self.name, self.clicks))
            .spacer()
            .item(
                ToolbarGroup::new()
                    .button(icon("Share", Symbol::SHARE))
                    .button(icon("Favorite", Symbol::HEART))
                    .button(icon("More", Symbol::ELLIPSIS)),
            )
            .item(icon("Search", Symbol::SEARCH));

        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .when(self.is_scenery_visible, |gallery| {
                gallery.child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, (), window, _| paint_scenery(bounds, is_dark, window),
                    )
                    .absolute()
                    .size_full(),
                )
            })
            .child(toolbar)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .justify_center()
                    .items_center()
                    .gap(px(22.))
                    .child(self.buttons(ButtonStyle::Glass, "glass", cx))
                    .child(self.buttons(ButtonStyle::GlassProminent, "prominent", cx))
                    .child(self.buttons(ButtonStyle::Custom(Glass::clear()), "clear", cx))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(
                                icon("Play", Symbol::PLAY)
                                    .border_shape(ButtonBorderShape::Circle)
                                    .button_style(ButtonStyle::GlassProminent)
                                    .control_size(ControlSize::ExtraLarge),
                            )
                            .child(
                                Button::new("delete", "Delete")
                                    .symbol(Symbol::TRASH)
                                    .tint(rgb(0xff453a))
                                    .control_size(ControlSize::Large)
                                    .on_click(cx.listener(|this, _, _, cx| this.click(cx))),
                            )
                            .child(
                                Button::new("disabled", "Disabled")
                                    .control_size(ControlSize::Large)
                                    .disabled(true),
                            )
                            .child(
                                Button::new("rounded", "Rounded")
                                    .control_size(ControlSize::Large)
                                    .border_shape(ButtonBorderShape::RoundedRectangle(px(8.)))
                                    .on_click(cx.listener(|this, _, _, cx| this.click(cx))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(
                                div().w(px(190.)).child(
                                    TextField::new("name", "Name", self.name.clone())
                                        .placeholder("Name of the lake")
                                        .on_change(cx.listener(
                                            |this, name: &SharedString, _, cx| {
                                                this.name = name.clone();
                                                cx.notify();
                                            },
                                        )),
                                ),
                            )
                            .child(
                                PopUpPicker::new(
                                    "season",
                                    "Season",
                                    ["Spring", "Summer", "Autumn", "Winter"],
                                    self.season,
                                )
                                .on_change(cx.listener(
                                    |this, season: &usize, _, cx| {
                                        this.season = *season;
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                Stepper::new("boats", "Boats", self.boats)
                                    .unit("boats")
                                    .on_change(cx.listener(|this, boats: &i64, _, cx| {
                                        this.boats = *boats;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(28.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .w(px(250.))
                                    .gap(px(16.))
                                    .child(
                                        SegmentedPicker::new(
                                            "material",
                                            ["Regular", "Clear", "Tinted"],
                                            self.material,
                                        )
                                        .control_size(ControlSize::Large)
                                        .on_change(
                                            cx.listener(|this, material: &usize, _, cx| {
                                                this.material = *material;
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                    .child(Slider::new("blur", "Blur", self.blur).on_change(
                                        cx.listener(|this, blur: &f32, _, cx| {
                                            this.blur = *blur;
                                            cx.notify();
                                        }),
                                    ))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .text_size(px(13.))
                                            .child("Scenery")
                                            .child(
                                                Toggle::new(
                                                    "scenery",
                                                    "Scenery",
                                                    self.is_scenery_visible,
                                                )
                                                .on_change(cx.listener(
                                                    |this, is_on: &bool, _, cx| {
                                                        this.is_scenery_visible = *is_on;
                                                        cx.notify();
                                                    },
                                                )),
                                            ),
                                    ),
                            )
                            .child(self.card(&environment)),
                    ),
            )
    }
}

/// The lake at sunset or, in a light window, at noon, with enough straight lines to see how glass bends them.
fn paint_scenery(bounds: Bounds<Pixels>, is_dark: bool, window: &mut Window) {
    let horizon = bounds.top() + bounds.size.height * 0.52;
    let area = |top: Pixels, bottom: Pixels| {
        Bounds::from_corners(point(bounds.left(), top), point(bounds.right(), bottom))
    };
    let vertical = |from: u32, to: u32| {
        linear_gradient(
            180.,
            linear_color_stop(rgb(from), 0.),
            linear_color_stop(rgb(to), 1.),
        )
    };
    let (sky, water, mountains) = if is_dark {
        (
            vertical(0x2b2d6e, 0xff8a5c),
            vertical(0x0f6f86, 0x07263d),
            [0x5a2f5e, 0x2c1b3f],
        )
    } else {
        (
            vertical(0x7cc4f2, 0xfbe3c4),
            vertical(0x8fdcdc, 0x3f9fc0),
            [0xe0a98f, 0xc98468],
        )
    };
    window.paint_quad(fill(area(bounds.top(), horizon), sky));
    window.paint_quad(fill(area(horizon, bounds.bottom()), water));

    let sun = size(px(120.), px(120.));
    let center = point(bounds.left() + bounds.size.width * 0.68, horizon - px(70.));
    window.paint_quad(
        fill(
            Bounds::centered_at(center, sun),
            vertical(0xfff0a8, 0xff6a3d),
        )
        .corner_radii(sun.width / 2.),
    );

    for (color, height, peaks) in [(mountains[0], 0.2, 5), (mountains[1], 0.12, 8)] {
        let mut path = PathBuilder::fill();
        path.move_to(point(bounds.left(), horizon));
        for peak in 0..=peaks {
            let x = bounds.left() + bounds.size.width * (peak as f32 / peaks as f32);
            let rise = if peak % 2 == 0 {
                0.35
            } else {
                0.7 + 0.3 * (peak as f32 * 1.7).sin().abs()
            };
            path.line_to(point(x, horizon - bounds.size.height * (height * rise)));
        }
        path.line_to(point(bounds.right(), horizon));
        if let Ok(path) = path.build() {
            window.paint_path(path, rgb(color));
        }
    }
    for wave in 0..12 {
        let depth = wave as f32 / 12.;
        let width = px(150. + 160. * depth * (wave as f32 * 2.3).sin().abs());
        let y = horizon + px(8.) + (bounds.bottom() - horizon) * depth;
        let area = Bounds::centered_at(point(center.x, y), size(width, px(2. + 3. * depth)));
        window.paint_quad(fill(area, hsla(0.09, 1., 0.7, 0.6 * (1. - depth))).corner_radii(px(3.)));
    }
}
