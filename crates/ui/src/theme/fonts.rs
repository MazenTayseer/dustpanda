//! The fonts: Geist (bundled with the app), with egui's own fonts as a fallback for other symbols.

use eframe::egui::{FontData, FontDefinitions, FontFamily, FontId};
use std::sync::Arc;

const MEDIUM: &str = "medium";
const SEMIBOLD: &str = "semibold";

pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(MEDIUM.into()))
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

pub fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}

/// Geist (bundled with the app), with egui's own fonts as a fallback for other symbols.
pub(super) fn definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let add = |fonts: &mut FontDefinitions, name: &str, bytes: &'static [u8]| {
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_static(bytes)));
    };
    add(
        &mut fonts,
        "geist",
        include_bytes!("../../../assets/fonts/Geist-Regular.ttf"),
    );
    add(
        &mut fonts,
        "geist-medium",
        include_bytes!("../../../assets/fonts/Geist-Medium.ttf"),
    );
    add(
        &mut fonts,
        "geist-semibold",
        include_bytes!("../../../assets/fonts/Geist-SemiBold.ttf"),
    );
    add(
        &mut fonts,
        "geist-mono",
        include_bytes!("../../../assets/fonts/GeistMono-Regular.ttf"),
    );

    let fallback = fonts.families[&FontFamily::Proportional].clone();
    let family = |first: &str| [vec![first.to_string()], fallback.clone()].concat();
    fonts
        .families
        .insert(FontFamily::Proportional, family("geist"));
    fonts
        .families
        .insert(FontFamily::Name(MEDIUM.into()), family("geist-medium"));
    fonts
        .families
        .insert(FontFamily::Name(SEMIBOLD.into()), family("geist-semibold"));
    fonts
        .families
        .insert(FontFamily::Monospace, family("geist-mono"));
    fonts
}
