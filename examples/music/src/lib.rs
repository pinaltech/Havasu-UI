//! A music player for albums that don't exist, which uses most of HavasuUI's controls. It makes no
//! sound.

mod library;

use havasu_ui::{
    gpui::{
        AnyElement, Div, FontWeight, Image, Img, ObjectFit, Pixels, StyledImage, Task, img,
        linear_color_stop, linear_gradient, relative,
    },
    prelude::*,
    set_accent_color, set_appearance,
};
use library::Album;
use std::{sync::Arc, time::Duration};

const HOUSE: Symbol = Symbol::new(
    "house",
    "<path d='M3.5 11.5L12 4l8.5 7.5M6 9.5V20h12V9.5'/>",
);
const SUN: Symbol = Symbol::new(
    "sun.max",
    "<circle cx='12' cy='12' r='4'/><path d='M12 3v1.5M12 19.5V21M3 12h1.5M19.5 12H21M5.6 5.6l1.1 1.1M17.3 17.3l1.1 1.1M5.6 18.4l1.1-1.1M17.3 6.7l1.1-1.1'/>",
);
const MOON: Symbol = Symbol::new(
    "moon",
    "<path d='M20 14.5A8.5 8.5 0 0 1 9.5 4a8.5 8.5 0 1 0 10.5 10.5z'/>",
);
const SLIDERS: Symbol = Symbol::new(
    "slider.horizontal.3",
    "<path d='M4 6h16M4 12h16M4 18h16'/><path stroke-width='4' d='M9 6v.01M15 12v.01M8 18v.01'/>",
);
const PAUSE: Symbol = Symbol::new("pause.fill", "<path stroke-width='4' d='M8 6v12M16 6v12'/>");
const PREVIOUS: Symbol = Symbol::new(
    "backward.fill",
    "<path fill='#000' d='M11.5 6.5v11L3.5 12zM20.5 6.5v11L12.5 12z'/>",
);
const NEXT: Symbol = Symbol::new(
    "forward.fill",
    "<path fill='#000' d='M12.5 6.5v11l8-5.5zM3.5 6.5v11l8-5.5z'/>",
);
const HEART_FILLED: Symbol = Symbol::new(
    "heart.fill",
    "<path fill='#000' d='M12 20C5 15 3 11.5 3 8.5A4.5 4.5 0 0 1 12 7a4.5 4.5 0 0 1 9 1.5C21 11.5 19 15 12 20z'/>",
);
const SPEAKER: Symbol = Symbol::new(
    "speaker.wave.2.fill",
    "<path fill='#000' d='M4 9.5h3L12 5.5v13l-5-4H4z'/><path d='M15.5 9a4.5 4.5 0 0 1 0 6M18 6.5a8 8 0 0 1 0 11'/>",
);

const SIDEBAR_WIDTH: Pixels = px(216.);
const MARGIN: Pixels = px(8.);
const PLAYER_HEIGHT: Pixels = px(64.);
/// The space around what is beside the sidebar.
const PADDING: Pixels = px(28.);
const TICK: Duration = Duration::from_millis(250);
/// The album at the top of the first page.
const FEATURED: usize = 3;

/// The window, without its content.
pub fn window() -> GlassWindow {
    GlassWindow::new("Havasu Music")
        .size(1080., 740.)
        .min_size(900., 560.)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Favorites,
    Mellow,
    Sound,
}

impl Page {
    const ALL: [(Self, &str, Symbol); 4] = [
        (Self::Home, "Home", HOUSE),
        (Self::Favorites, "Favorites", Symbol::HEART),
        (Self::Mellow, "Mellow", MOON),
        (Self::Sound, "Sound", SLIDERS),
    ];
}

struct Sound {
    preset: usize,
    bands: [f32; 3],
    is_lossless: bool,
    is_crossfading: bool,
    crossfade: i64,
    output: usize,
}

const PRESETS: [(&str, [f32; 3]); 4] = [
    ("Flat", [0.5, 0.5, 0.5]),
    ("Warm", [0.7, 0.55, 0.35]),
    ("Bright", [0.4, 0.55, 0.75]),
    ("Voice", [0.3, 0.75, 0.5]),
];

pub struct Music {
    albums: Vec<Album>,
    scenery: Arc<Image>,
    page: Page,
    search: SharedString,
    current: usize,
    /// In seconds.
    elapsed: f32,
    volume: f32,
    sound: Sound,
    /// Moves the music on for as long as it plays.
    playback: Option<Task<()>>,
}

impl Music {
    pub fn build(cx: &mut App) -> Entity<Self> {
        set_accent_color(cx, rgb(0xf0487a));
        cx.new(|_| Self {
            albums: library::albums(),
            scenery: library::scenery(),
            page: Page::Home,
            search: SharedString::default(),
            current: 0,
            elapsed: 83.,
            volume: 0.7,
            sound: Sound {
                preset: 1,
                bands: PRESETS[1].1,
                is_lossless: true,
                is_crossfading: true,
                crossfade: 4,
                output: 0,
            },
            playback: None,
        })
    }

    pub fn show(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        self.search = SharedString::default();
        cx.notify();
    }

    fn play(&mut self, album: usize, cx: &mut Context<Self>) {
        self.current = album;
        self.elapsed = 0.;
        self.resume(cx);
    }

    fn skip(&mut self, by: usize, cx: &mut Context<Self>) {
        self.current = (self.current + by) % self.albums.len();
        self.elapsed = 0.;
        cx.notify();
    }

    fn resume(&mut self, cx: &mut Context<Self>) {
        self.playback = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let result = this.update(cx, |this, cx| {
                    this.elapsed += TICK.as_secs_f32();
                    if this.elapsed >= this.albums[this.current].length {
                        this.skip(1, cx);
                    }
                    cx.notify();
                });
                if result.is_err() {
                    break;
                }
            }
        }));
        cx.notify();
    }

    fn play_or_pause(&mut self, cx: &mut Context<Self>) {
        if self.playback.take().is_none() {
            self.resume(cx);
        }
        cx.notify();
    }

    fn toggle_favorite(&mut self, album: usize, cx: &mut Context<Self>) {
        let album = &mut self.albums[album];
        album.is_favorite = !album.is_favorite;
        cx.notify();
    }

    /// The albums of the current page that match the search.
    fn shown(&self) -> Vec<usize> {
        let search = self.search.to_lowercase();
        (0..self.albums.len())
            .filter(|&index| {
                let album = &self.albums[index];
                let is_on_page = match self.page {
                    Page::Favorites => album.is_favorite,
                    Page::Mellow => album.is_mellow,
                    Page::Home | Page::Sound => true,
                };
                is_on_page
                    && (album.title.to_lowercase().contains(&search)
                        || album.artist.to_lowercase().contains(&search))
            })
            .collect()
    }

    fn sidebar(&self, environment: &Environment, cx: &Context<Self>) -> impl IntoElement {
        let heading = |title: &'static str| {
            div()
                .px(px(10.))
                .pb(px(6.))
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(environment.secondary_label())
                .child(title)
        };
        let page = Page::ALL
            .iter()
            .position(|(page, ..)| *page == self.page)
            .unwrap_or_default();
        let pages = Page::ALL.iter().fold(
            SidebarList::new("pages", page).symbol_color(environment.label()),
            |list, (_, title, symbol)| list.item(*title, *symbol),
        );
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                Toolbar::new("sidebar-toolbar")
                    .window_buttons(havasu_ui::WindowButtons::ARE_LEADING),
            )
            .child(
                div()
                    .px(px(10.))
                    .child(heading("Library"))
                    .child(pages.on_change(
                        cx.listener(|this, index: &usize, _, cx| {
                            this.show(Page::ALL[*index].0, cx)
                        }),
                    ))
                    .child(div().h(px(22.)))
                    .child(heading("Up next"))
                    .children((1..=5).map(|offset| {
                        let index = (self.current + offset) % self.albums.len();
                        let album = &self.albums[index];
                        div()
                            .id(("next", index))
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .p(px(6.))
                            .rounded(px(10.))
                            .hover(|row| row.bg(environment.fill().opacity(0.6)))
                            .child(cover(album, px(6.)).flex_none().size(px(34.)))
                            .child(names(album, environment))
                            .on_click(cx.listener(move |this, _, _, cx| this.play(index, cx)))
                    })),
            )
            .glass_effect(
                "sidebar",
                Glass::regular(),
                GlassShape::RoundedRectangle(px(20.)),
            )
    }

    fn toolbar(&self, environment: &Environment, cx: &Context<Self>) -> impl IntoElement {
        let is_dark = environment.dark;
        Toolbar::new("toolbar")
            .window_buttons(!havasu_ui::WindowButtons::ARE_LEADING)
            .spacer()
            .when(self.page != Page::Sound, |toolbar| {
                toolbar.child(
                    div()
                        .w(px(220.))
                        .child(
                            TextField::new("search", "Search", self.search.clone())
                                .symbol(Symbol::SEARCH)
                                .placeholder("Albums and artists")
                                .control_size(ControlSize::ExtraLarge)
                                .capsule()
                                .on_change(cx.listener(|this, search: &SharedString, _, cx| {
                                    this.search = search.clone();
                                    cx.notify();
                                })),
                        )
                        .glass_effect("search-glass", Glass::regular(), GlassShape::Capsule),
                )
            })
            .item(
                Button::icon(
                    "appearance",
                    "Light or dark",
                    if is_dark { SUN } else { MOON },
                )
                .on_click(move |_, _, cx| {
                    set_appearance(
                        cx,
                        if is_dark {
                            Appearance::Light
                        } else {
                            Appearance::Dark
                        },
                    );
                }),
            )
    }

    /// The featured album in front of the lake.
    fn hero(&self, cx: &Context<Self>) -> impl IntoElement {
        let album = &self.albums[FEATURED];
        div()
            .flex()
            .flex_col()
            .h(px(356.))
            .pb(px(30.))
            .justify_end()
            .text_color(rgb(0xffffff))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .opacity(0.8)
                    .child("Album of the week"),
            )
            .child(
                div()
                    .text_size(px(44.))
                    .line_height(relative(1.15))
                    .font_weight(FontWeight::BOLD)
                    .child(album.title),
            )
            .child(div().text_size(px(14.)).opacity(0.85).child(format!(
                "{}, recorded on the water after dark",
                album.artist
            )))
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .pt(px(16.))
                    .child(
                        Button::new("play-featured", "Play")
                            .symbol(Symbol::PLAY)
                            .button_style(ButtonStyle::GlassProminent)
                            .control_size(ControlSize::ExtraLarge)
                            .on_click(cx.listener(|this, _, _, cx| this.play(FEATURED, cx))),
                    )
                    .child(
                        Button::new(
                            "favor-featured",
                            if album.is_favorite {
                                "In favorites"
                            } else {
                                "Add to favorites"
                            },
                        )
                        .symbol(if album.is_favorite {
                            Symbol::CHECKMARK
                        } else {
                            Symbol::PLUS
                        })
                        .button_style(ButtonStyle::Custom(Glass::clear()))
                        .label_color(rgb(0xffffff))
                        .control_size(ControlSize::ExtraLarge)
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_favorite(FEATURED, cx))),
                    ),
            )
    }

    fn grid(&self, environment: &Environment, cx: &Context<Self>) -> impl IntoElement {
        let shown = self.shown();
        if shown.is_empty() {
            return div()
                .py(px(60.))
                .text_center()
                .text_size(px(14.))
                .text_color(environment.secondary_label())
                .child(if self.search.is_empty() {
                    "Nothing here yet. Give an album a heart.".to_owned()
                } else {
                    format!("No albums match “{}”.", self.search)
                });
        }
        div()
            .grid()
            .grid_cols(4)
            .gap_x(px(20.))
            .gap_y(px(22.))
            .children(shown.into_iter().map(|index| {
                let album = &self.albums[index];
                div()
                    .id(("album", index))
                    .group("album")
                    .flex()
                    .flex_col()
                    .gap(px(9.))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| this.play(index, cx)))
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .aspect_square()
                            .rounded(px(14.))
                            .shadow_md()
                            .child(cover(album, px(14.)).size_full())
                            .child(
                                div().absolute().right(px(10.)).bottom(px(10.)).child(
                                    Button::icon(
                                        ("favor", index),
                                        "Favorite",
                                        if album.is_favorite {
                                            HEART_FILLED
                                        } else {
                                            Symbol::HEART
                                        },
                                    )
                                    .button_style(ButtonStyle::Custom(Glass::clear()))
                                    .border_shape(ButtonBorderShape::Circle)
                                    .label_color(rgb(0xffffff))
                                    .control_size(ControlSize::Large)
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.toggle_favorite(index, cx);
                                        },
                                    )),
                                ),
                            ),
                    )
                    .child(names(album, environment))
            }))
    }

    fn sound(&self, environment: &Environment, cx: &Context<Self>) -> impl IntoElement {
        let sound = &self.sound;
        let row = |title: &'static str, control: AnyElement| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .h(px(40.))
                .text_size(px(13.))
                .child(title)
                .child(control)
        };
        let card = |id: &'static str, title: &'static str| {
            (
                id,
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .p(px(20.))
                    .gap(px(4.))
                    .child(
                        div()
                            .pb(px(8.))
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    ),
            )
        };
        let glass = |(id, card): (&'static str, Div)| {
            card.glass_effect(id, Glass::regular(), GlassShape::RoundedRectangle(px(24.)))
        };

        let (id, equalizer) = card("equalizer", "Equalizer");
        let equalizer =
            equalizer
                .child(
                    div().pb(px(10.)).child(
                        SegmentedPicker::new("preset", PRESETS.map(|(name, _)| name), sound.preset)
                            .control_size(ControlSize::Large)
                            .on_change(cx.listener(|this, preset: &usize, _, cx| {
                                this.sound.preset = *preset;
                                this.sound.bands = PRESETS[*preset].1;
                                cx.notify();
                            })),
                    ),
                )
                .children(["Bass", "Middle", "Treble"].into_iter().enumerate().map(
                    |(band, title)| {
                        let slider = Slider::new(("band", band), title, sound.bands[band])
                            .on_change(cx.listener(move |this, value: &f32, _, cx| {
                                this.sound.bands[band] = *value;
                                cx.notify();
                            }));
                        row(
                            title,
                            div().w(relative(0.78)).child(slider).into_any_element(),
                        )
                    },
                ));

        let (playback_id, playback) = card("playback", "Playback");
        let playback = playback
            .child(row(
                "Output",
                PopUpPicker::new(
                    "output",
                    "Output",
                    ["This computer", "Living room", "Boat"],
                    sound.output,
                )
                .on_change(cx.listener(|this, output: &usize, _, cx| {
                    this.sound.output = *output;
                    cx.notify();
                }))
                .into_any_element(),
            ))
            .child(row(
                "Lossless audio",
                Toggle::new("lossless", "Lossless audio", sound.is_lossless)
                    .on_change(cx.listener(|this, is_on: &bool, _, cx| {
                        this.sound.is_lossless = *is_on;
                        cx.notify();
                    }))
                    .into_any_element(),
            ))
            .child(row(
                "Crossfade",
                Toggle::new("crossfading", "Crossfade", sound.is_crossfading)
                    .on_change(cx.listener(|this, is_on: &bool, _, cx| {
                        this.sound.is_crossfading = *is_on;
                        cx.notify();
                    }))
                    .into_any_element(),
            ))
            .child(row(
                "Crossfade length",
                Stepper::new("crossfade", "Crossfade length", sound.crossfade)
                    .range(1..=12)
                    .unit("seconds")
                    .field_width(px(44.))
                    .disabled(!sound.is_crossfading)
                    .on_change(cx.listener(|this, seconds: &i64, _, cx| {
                        this.sound.crossfade = *seconds;
                        cx.notify();
                    }))
                    .into_any_element(),
            ));

        div()
            .flex()
            .flex_col()
            .max_w(px(560.))
            .gap(px(16.))
            .text_color(environment.label())
            .child(glass((id, equalizer)))
            .child(glass((playback_id, playback)))
    }

    fn player(&self, environment: &Environment, cx: &Context<Self>) -> impl IntoElement {
        let album = &self.albums[self.current];
        let length = album.length;
        let control = |id: &'static str, symbol, size: f32| {
            Button::icon(id, id, symbol)
                .button_style(ButtonStyle::Custom(Glass::identity()))
                .border_shape(ButtonBorderShape::Circle)
                .control_size(ControlSize::ExtraLarge)
                .symbol_font(px(size), FontWeight::NORMAL)
        };
        let time = |seconds: f32| {
            let seconds = seconds as u32;
            div()
                .flex_none()
                .w(px(32.))
                .text_size(px(11.))
                .text_color(environment.secondary_label())
                .child(format!("{}:{:02}", seconds / 60, seconds % 60))
        };
        div()
            .flex()
            .items_center()
            .size_full()
            .pl(px(12.))
            .pr(px(22.))
            .gap(px(14.))
            .child(cover(album, px(9.)).flex_none().size(px(42.)))
            .child(
                div()
                    .flex_none()
                    .w(px(116.))
                    .child(names(album, environment)),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .child(control("Previous", PREVIOUS, 15.).on_click(
                        cx.listener(|this, _, _, cx| this.skip(this.albums.len() - 1, cx)),
                    ))
                    .child(
                        control(
                            "Play or pause",
                            if self.playback.is_some() {
                                PAUSE
                            } else {
                                Symbol::PLAY
                            },
                            22.,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.play_or_pause(cx))),
                    )
                    .child(
                        control("Next", NEXT, 15.)
                            .on_click(cx.listener(|this, _, _, cx| this.skip(1, cx))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .gap(px(8.))
                    .child(time(self.elapsed).text_right())
                    .child(
                        div().flex_1().child(
                            Slider::new("position", "Position", self.elapsed)
                                .range(0.0..=length)
                                .on_change(cx.listener(|this, elapsed: &f32, _, cx| {
                                    this.elapsed = *elapsed;
                                    cx.notify();
                                })),
                        ),
                    )
                    .child(time(length)),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .w(px(124.))
                    .child(SPEAKER.view().color(environment.secondary_label()))
                    .child(div().flex_1().child(
                        Slider::new("volume", "Volume", self.volume).on_change(cx.listener(
                            |this, volume: &f32, _, cx| {
                                this.volume = *volume;
                                cx.notify();
                            },
                        )),
                    )),
            )
            // Covers of any color pass under it.
            .glass_effect(
                "player",
                Glass::regular().tint(if environment.dark {
                    hsla(0.7, 0.3, 0.1, 0.5)
                } else {
                    hsla(0., 0., 1., 0.5)
                }),
                GlassShape::Capsule,
            )
    }
}

fn cover(album: &Album, radius: Pixels) -> Img {
    img(album.cover.clone())
        .object_fit(ObjectFit::Cover)
        .rounded(radius)
}

fn names(album: &Album, environment: &Environment) -> impl IntoElement {
    div()
        .flex_1()
        .min_w_0()
        .line_height(relative(1.3))
        .child(
            div()
                .truncate()
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .child(album.title),
        )
        .child(
            div()
                .truncate()
                .text_size(px(11.))
                .text_color(environment.secondary_label())
                .child(album.artist),
        )
}

impl Render for Music {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let environment = Environment::of(window, cx);
        let background = if environment.dark {
            rgb(0x120f1e)
        } else {
            rgb(0xf7f4f8)
        };
        let scenery = || {
            img(self.scenery.clone())
                .object_fit(ObjectFit::Cover)
                .size_full()
        };
        let is_home = self.page == Page::Home && self.search.is_empty();
        let title = Page::ALL
            .iter()
            .find(|(page, ..)| *page == self.page)
            .map_or("", |(_, title, _)| title);
        let heading = |title: &'static str, size: f32| {
            div()
                .pb(px(16.))
                .text_size(px(size))
                .font_weight(FontWeight::BOLD)
                .child(title)
        };

        let content = div()
            .relative()
            .pl(SIDEBAR_WIDTH + MARGIN + PADDING)
            .pr(PADDING)
            // The last row can be scrolled out from under the player.
            .pb(PLAYER_HEIGHT + px(44.))
            .map(|content| {
                if is_home {
                    content
                        .child(self.hero(cx))
                        .child(heading("Made for the evening", 20.))
                        .child(self.grid(&environment, cx))
                } else {
                    content
                        .pt(Toolbar::HEIGHT + px(16.))
                        .child(
                            heading(title, 30.).when(self.page == Page::Sound, |heading| {
                                // The scenery is dark in either appearance.
                                heading.text_color(rgb(0xffffff))
                            }),
                        )
                        .child(if self.page == Page::Sound {
                            self.sound(&environment, cx).into_any_element()
                        } else {
                            self.grid(&environment, cx).into_any_element()
                        })
                }
            });

        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(background)
            .when(self.page == Page::Sound, |root| {
                root.child(div().absolute().size_full().child(scenery()))
            })
            .child(
                div()
                    .id(("page", self.page as usize))
                    .absolute()
                    .size_full()
                    .overflow_y_scroll()
                    .when(is_home, |page| {
                        // It reaches under the sidebar and the toolbar, and fades into the page.
                        page.child(
                            div()
                                .absolute()
                                .top_0()
                                .left_0()
                                .w_full()
                                .h(px(410.))
                                .overflow_hidden()
                                .child(scenery())
                                .child(div().absolute().bottom_0().w_full().h(px(130.)).bg(
                                    linear_gradient(
                                        180.,
                                        linear_color_stop(
                                            gpui::Rgba {
                                                a: 0.,
                                                ..background
                                            },
                                            0.,
                                        ),
                                        linear_color_stop(background, 1.),
                                    ),
                                )),
                        )
                    })
                    .child(content),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .left(SIDEBAR_WIDTH + MARGIN)
                    .child(self.toolbar(&environment, cx)),
            )
            .child(
                div()
                    .absolute()
                    .top(MARGIN)
                    .bottom(MARGIN)
                    .left(MARGIN)
                    .w(SIDEBAR_WIDTH)
                    .child(self.sidebar(&environment, cx)),
            )
            .child(
                div()
                    .absolute()
                    .right(PADDING - px(8.))
                    .bottom(px(16.))
                    .left(SIDEBAR_WIDTH + MARGIN + PADDING - px(8.))
                    .h(PLAYER_HEIGHT)
                    .child(self.player(&environment, cx)),
            )
    }
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests {
    use super::*;
    use havasu_ui::gpui::{
        AnyWindowHandle, HeadlessAppContext, InputEvent, Modifiers, MouseButton, MouseDownEvent,
        MouseUpEvent, point, size,
    };

    struct Player {
        cx: HeadlessAppContext,
        window: AnyWindowHandle,
        music: Entity<Music>,
    }

    impl Player {
        fn open() -> Self {
            let mut cx = havasu_ui::headless();
            let music = cx.update(Music::build);
            let content = music.clone();
            let window = cx
                .open_window(size(px(1080.), px(740.)), |window, cx| {
                    cx.new(|cx| window_frame(content, window, cx))
                })
                .expect("the window should open")
                .into();
            cx.run_until_parked();
            Self { cx, window, music }
        }

        fn click(&mut self, x: f32, y: f32) {
            let position = point(px(x), px(y));
            let down = MouseDownEvent {
                button: MouseButton::Left,
                position,
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            };
            let up = MouseUpEvent {
                button: MouseButton::Left,
                position,
                modifiers: Modifiers::default(),
                click_count: 1,
            };
            for event in [down.to_platform_input(), up.to_platform_input()] {
                self.cx
                    .update_window(self.window, |_, window, cx| {
                        window.dispatch_event(event, cx);
                    })
                    .expect("the window should be open");
                self.cx.run_until_parked();
            }
        }

        fn read<R>(&mut self, f: impl FnOnce(&Music) -> R) -> R {
            let music = self.music.clone();
            self.cx.update(|cx| f(music.read(cx)))
        }
    }

    fn window_frame(
        content: Entity<Music>,
        window: &mut Window,
        cx: &mut Context<havasu_ui::WindowFrame>,
    ) -> havasu_ui::WindowFrame {
        super::window().frame(content, window, cx)
    }

    #[test]
    fn a_heart_does_not_play_its_album() {
        let mut player = Player::open();
        player.click(618., 565.);
        assert!(player.read(|music| music.albums[1].is_favorite));
        assert_eq!(player.read(|music| music.current), 0);
        assert!(player.read(|music| music.playback.is_none()));
    }

    #[test]
    fn a_cover_plays_its_album() {
        let mut player = Player::open();
        player.click(500., 480.);
        assert_eq!(player.read(|music| music.current), 1);
        player.cx.advance_clock(TICK * 2);
        player.cx.run_until_parked();
        assert!(player.read(|music| music.elapsed) > 0.);
    }

    #[test]
    fn the_player_pauses_and_skips() {
        let mut player = Player::open();
        player.click(496., 692.);
        assert!(player.read(|music| music.playback.is_some()));
        player.click(496., 692.);
        assert!(player.read(|music| music.playback.is_none()));
        player.click(533., 692.);
        assert_eq!(player.read(|music| music.current), 1);
        player.click(459., 692.);
        player.click(459., 692.);
        assert_eq!(player.read(|music| music.current), 7);
    }

    #[test]
    fn the_sidebar_changes_the_page() {
        let mut player = Player::open();
        player.click(100., 134.);
        assert!(player.read(|music| music.page == Page::Favorites));
        assert_eq!(player.read(Music::shown), [0, 2, 3]);
    }

    #[test]
    fn searches_titles_and_artists() {
        let mut player = Player::open();
        let music = player.music.clone();
        player
            .cx
            .update(|cx| music.update(cx, |music, _| music.search = "CALDER".into()));
        assert_eq!(player.read(Music::shown), [1]);
    }
}
