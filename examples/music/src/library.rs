//! The albums, all of them made up.

use havasu_ui::gpui::{Image, ImageFormat};
use std::sync::Arc;

pub struct Album {
    pub title: &'static str,
    pub artist: &'static str,
    /// In seconds.
    pub length: f32,
    pub is_mellow: bool,
    pub is_favorite: bool,
    pub cover: Arc<Image>,
}

fn svg(source: &str) -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Svg, source.into()))
}

/// The lake at dusk.
pub fn scenery() -> Arc<Image> {
    svg(include_str!("../art/lake.svg"))
}

pub fn albums() -> Vec<Album> {
    macro_rules! album {
        ($file:literal, $title:literal, $artist:literal, $length:literal, $is_mellow:literal, $is_favorite:literal) => {
            Album {
                title: $title,
                artist: $artist,
                length: $length,
                is_mellow: $is_mellow,
                is_favorite: $is_favorite,
                cover: svg(include_str!(concat!("../art/", $file, ".svg"))),
            }
        };
    }
    vec![
        album!(
            "copper-sky",
            "Copper Sky",
            "Mohave Drive",
            224.,
            false,
            true
        ),
        album!("slow-water", "Slow Water", "Ines Calder", 252., true, false),
        album!(
            "soft-machinery",
            "Soft Machinery",
            "Halden Row",
            198.,
            false,
            true
        ),
        album!("night-swim", "Night Swim", "Oko Vale", 281., true, true),
        album!("saguaro", "Saguaro", "The Dust Choir", 213., false, false),
        album!(
            "low-orbit",
            "Low Orbit",
            "Perihelion Club",
            305.,
            true,
            false
        ),
        album!(
            "paper-lanterns",
            "Paper Lanterns",
            "June Atlas",
            187.,
            true,
            false
        ),
        album!(
            "parker-strip",
            "Parker Strip",
            "The Windlass",
            236.,
            false,
            false
        ),
    ]
}
