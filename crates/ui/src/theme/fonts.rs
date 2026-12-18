//! The fonts, bundled with every app (SIL Open Font License, see `assets/fonts/OFL-*.txt`):
//!
//! - Hanken Grotesk: all text in Daylight
//! - Onest: all text in Ember
//! - Overpass Mono: a fallback for symbols the two lack (arrows, ⌘)
//!
//! Both theme fonts are variable fonts; each weight used is the same file set to that
//! weight. Switching themes swaps the whole set (`definitions`).

use egui::epaint::text::VariationCoords;
use egui::{FontData, FontDefinitions, FontFamily, FontId, FontTweak};
use std::sync::Arc;

/// The font of a theme.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Font {
    HankenGrotesk,
    Onest,
}

const MEDIUM: &str = "medium";
const SEMIBOLD: &str = "semibold";
const BOLD: &str = "bold";
const HEAVY: &str = "heavy";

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

/// The heaviest weight, for the big totals and screen titles.
pub fn heavy(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(HEAVY.into()))
}

/// Short labels set apart from the text (column heads, section names): semibold now
/// that the themes have no condensed face.
pub fn condensed(size: f32) -> FontId {
    semibold(size)
}

/// Numbers and paths: the theme's font, medium, so sizes read firmly in columns.
pub fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}

pub(super) fn definitions(font: Font) -> FontDefinitions {
    let (bytes, heaviest): (&'static [u8], f32) = match font {
        Font::HankenGrotesk => (
            include_bytes!("../../assets/fonts/HankenGrotesk-Variable.ttf"),
            800.0,
        ),
        Font::Onest => (
            include_bytes!("../../assets/fonts/Onest-Variable.ttf"),
            700.0,
        ),
    };
    let mut fonts = FontDefinitions::default();
    let weights = [
        ("text-400", 400.0),
        ("text-500", 500.0),
        ("text-600", 600.0),
        ("text-700", 700.0),
        ("text-heavy", heaviest),
    ];
    for (name, weight) in weights {
        let tweak = FontTweak {
            coords: VariationCoords::new([(b"wght", weight)]),
            ..FontTweak::default()
        };
        fonts.font_data.insert(
            name.into(),
            Arc::new(FontData::from_static(bytes).tweak(tweak)),
        );
    }
    fonts.font_data.insert(
        "overpass-mono".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../assets/fonts/OverpassMono-Regular.ttf"
        ))),
    );

    // Neither font has ⌘; Overpass Mono has it, then egui's own fonts cover the rest.
    let fallback = [
        vec!["overpass-mono".to_string()],
        fonts.families[&FontFamily::Proportional].clone(),
    ]
    .concat();
    let family = |first: &str| [vec![first.to_string()], fallback.clone()].concat();
    for (family_id, font) in [
        (FontFamily::Proportional, "text-400"),
        (FontFamily::Name(MEDIUM.into()), "text-500"),
        (FontFamily::Name(SEMIBOLD.into()), "text-600"),
        (FontFamily::Name(BOLD.into()), "text-700"),
        (FontFamily::Name(HEAVY.into()), "text-heavy"),
        (FontFamily::Monospace, "text-500"),
    ] {
        fonts.families.insert(family_id, family(font));
    }
    fonts
}
