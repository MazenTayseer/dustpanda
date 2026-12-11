//! The two themes: Disk Sweep Light and Disk Sweep Dark (the default).

use super::{Palette, alpha, hex};
use eframe::egui::Color32;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum ThemeId {
    Light,
    #[default]
    Dark,
}

impl ThemeId {
    pub const ALL: [ThemeId; 2] = [ThemeId::Light, ThemeId::Dark];

    pub fn name(self) -> &'static str {
        match self {
            ThemeId::Light => "Light",
            ThemeId::Dark => "Dark",
        }
    }

    pub fn palette(self) -> &'static Palette {
        match self {
            ThemeId::Light => &LIGHT,
            ThemeId::Dark => &DARK,
        }
    }
}

/// The colors for files and folders in the maps. The order is the file-type order
/// (video, code, archives, apps, images, audio, documents, data); in "color by
/// folder" the folders take them in turn.
const PASTELS: [Color32; 8] = [
    hex(0xff8a70),
    hex(0x5ed39a),
    hex(0xb49cff),
    hex(0x5ad1db),
    hex(0xffc24d),
    hex(0xf49ad0),
    hex(0x7fa6ff),
    hex(0xc8cc6e),
];

pub const LIGHT: Palette = Palette {
    dark: false,
    bg: hex(0xffffff),
    sidebar: hex(0xf7f7f8),
    sunk: hex(0xf2f2f4),
    border: hex(0xe7e7ea),
    border_strong: hex(0xd6d6db),
    text: hex(0x111113),
    text_muted: hex(0x5f5f68),
    text_faint: hex(0x74747d),
    accent: hex(0x3e5bff),
    accent_text: hex(0xffffff),
    selection: hex(0xeef1ff),
    hover: alpha(0x111113, 0.045),
    danger: hex(0xd4372a),
    warning_bg: hex(0xfff5e3),
    warning_border: hex(0xf2d9a6),
    caution: hex(0xa8480f),
    track: hex(0xececef),
    tm_folder: hex(0xececef),
    tm_group: hex(0xe0e0e5),
    tm_stripe: alpha(0x111113, 0.12),
    tm_ink: hex(0x111113),
    tm_hover: alpha(0x111113, 0.55),
    data: PASTELS,
    other: hex(0xc9c9cf),
};

pub const DARK: Palette = Palette {
    dark: true,
    bg: hex(0x0f0f11),
    sidebar: hex(0x151518),
    sunk: hex(0x1c1c20),
    border: hex(0x26262b),
    border_strong: hex(0x34343a),
    text: hex(0xededf0),
    text_muted: hex(0xa3a3ad),
    text_faint: hex(0x8a8a94),
    accent: hex(0x7d90ff),
    accent_text: hex(0x0f0f11),
    selection: hex(0x1e2442),
    hover: alpha(0xffffff, 0.05),
    danger: hex(0xd4372a),
    warning_bg: hex(0x2c2414),
    warning_border: hex(0x4d3d1c),
    caution: hex(0xf0a46b),
    track: hex(0x2a2a30),
    tm_folder: hex(0x1f1f24),
    tm_group: hex(0x2c2c33),
    tm_stripe: alpha(0xffffff, 0.1),
    tm_ink: hex(0x111113),
    tm_hover: alpha(0xededf0, 0.75),
    data: PASTELS,
    other: hex(0x6b6b74),
};

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG contrast ratio between two colors.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let lum = |c: Color32| {
            let ch = |v: u8| {
                let v = v as f32 / 255.0;
                if v <= 0.03928 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
        };
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn every_theme_keeps_text_readable() {
        for id in ThemeId::ALL {
            let p = id.palette();
            let name = id.name();
            assert!(contrast(p.text, p.bg) >= 7.0, "{name}: text");
            assert!(contrast(p.text_muted, p.bg) >= 4.5, "{name}: muted text");
            assert!(
                contrast(p.text_faint, p.sidebar) >= 3.0,
                "{name}: faint text"
            );
            assert!(
                contrast(p.accent_text, p.accent) >= 3.0,
                "{name}: accent button text"
            );
        }
    }

    #[test]
    fn labels_on_colored_tiles_stay_readable() {
        for id in ThemeId::ALL {
            let p = id.palette();
            for color in p.data {
                assert!(
                    contrast(p.tm_ink, color) >= 3.0,
                    "{}: tile text on {color:?}",
                    id.name()
                );
            }
        }
    }
}
