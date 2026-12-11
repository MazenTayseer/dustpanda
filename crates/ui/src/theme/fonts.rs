//! The fonts, bundled with every app (SIL Open Font License, see `assets/fonts/OFL-*.txt`):
//!
//! - Barlow (Regular, Medium, SemiBold, Bold): all text
//! - Barlow Condensed Bold: bin plates and labels, set in capitals
//! - Overpass Mono: sizes, counts, percents and paths, so columns line up
//!
//! Overpass Mono, then egui's own fonts, follow each one as fallbacks for other symbols
//! (arrows, ⌘).

use egui::{FontData, FontDefinitions, FontFamily, FontId};
use std::sync::Arc;

const MEDIUM: &str = "medium";
const SEMIBOLD: &str = "semibold";
const BOLD: &str = "bold";
const CONDENSED: &str = "condensed";

pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(MEDIUM.into()))
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD.into()))
}

/// Barlow Condensed Bold, for plates and labels; pass the text in capitals.
pub fn condensed(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(CONDENSED.into()))
}

/// Overpass Mono, for numbers and paths.
pub fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}

pub(super) fn definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let files: [(&str, &'static [u8]); 6] = [
        (
            "barlow",
            include_bytes!("../../assets/fonts/Barlow-Regular.ttf"),
        ),
        (
            "barlow-medium",
            include_bytes!("../../assets/fonts/Barlow-Medium.ttf"),
        ),
        (
            "barlow-semibold",
            include_bytes!("../../assets/fonts/Barlow-SemiBold.ttf"),
        ),
        (
            "barlow-bold",
            include_bytes!("../../assets/fonts/Barlow-Bold.ttf"),
        ),
        (
            "barlow-condensed",
            include_bytes!("../../assets/fonts/BarlowCondensed-Bold.ttf"),
        ),
        (
            "overpass-mono",
            include_bytes!("../../assets/fonts/OverpassMono-Regular.ttf"),
        ),
    ];
    for (name, bytes) in files {
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }

    // Barlow has no arrows or ⌘; Overpass Mono has them, so it comes right after.
    let fallback = [
        vec!["overpass-mono".to_string()],
        fonts.families[&FontFamily::Proportional].clone(),
    ]
    .concat();
    let family = |first: &str| [vec![first.to_string()], fallback.clone()].concat();
    for (family_id, font) in [
        (FontFamily::Proportional, "barlow"),
        (FontFamily::Name(MEDIUM.into()), "barlow-medium"),
        (FontFamily::Name(SEMIBOLD.into()), "barlow-semibold"),
        (FontFamily::Name(BOLD.into()), "barlow-bold"),
        (FontFamily::Name(CONDENSED.into()), "barlow-condensed"),
        (FontFamily::Monospace, "overpass-mono"),
    ] {
        fonts.families.insert(family_id, family(font));
    }
    fonts
}
