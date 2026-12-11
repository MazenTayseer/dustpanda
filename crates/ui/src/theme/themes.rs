//! The two themes, in the Sorting Center look: Light (the default) and Dark.
//!
//! Light is concrete gray under a slate shell; Dark is the same yard at night. The bin
//! colors stay the same in both, except that Dark lifts navy and brown so they stand
//! out from the dark ground.

use super::{Palette, alpha, hex};
use egui::Color32;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum ThemeId {
    #[default]
    Light,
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

    /// The palette for things drawn on the shell (the top bar, the cleanup bar).
    pub fn shell_palette(self) -> &'static Palette {
        match self {
            ThemeId::Light => &LIGHT_SHELL,
            ThemeId::Dark => &DARK_SHELL,
        }
    }
}

/// `p` as seen on its shell: the shell is the background, shell text the text, and the
/// accent is the lighter blue that reads on dark slate.
const fn on_shell(p: Palette) -> Palette {
    Palette {
        bg: p.shell,
        sidebar: p.shell,
        sunk: p.shell_raised,
        border: p.shell_border,
        border_strong: p.shell_border,
        text: p.shell_text,
        text_muted: p.shell_muted,
        text_faint: p.shell_muted,
        accent: hex(0x6f9cf0),
        accent_text: hex(0x0b100e),
        selection: p.shell_raised,
        hover: alpha(0xffffff, 0.08),
        ..p
    }
}

const LIGHT_SHELL: Palette = on_shell(LIGHT);
const DARK_SHELL: Palette = on_shell(DARK);

/// The bin colors, one per category, numbered 01 to 08 on their plates. An app decides
/// which category takes which bin (Disk Sweep: video, code, archives, apps, images,
/// audio, documents, data).
const BINS: [Color32; 8] = [
    hex(0x1d4f91), // 01 navy
    hex(0x2a7f46), // 02 green
    hex(0xf2c12e), // 03 yellow
    hex(0x8a5a2b), // 04 brown
    hex(0x7b5ea7), // 05 purple
    hex(0x17808a), // 06 teal
    hex(0xb83b70), // 07 magenta
    hex(0x66706e), // 08 gray
];

/// The bins in Dark: navy and brown lifted to keep 3:1 against the dark panels.
const DARK_BINS: [Color32; 8] = {
    let mut bins = BINS;
    bins[0] = hex(0x2668c0);
    bins[3] = hex(0x925f2d);
    bins
};

/// Dark text, for light surfaces and the light bins (yellow, the "other" gray).
const INK: u32 = 0x1c2421;

pub const LIGHT: Palette = Palette {
    dark: false,
    shell: hex(0x22302b),
    shell_raised: hex(0x33443d),
    shell_border: hex(0x4b5e56),
    shell_text: hex(0xffffff),
    shell_muted: hex(0x9fb0a9),
    bg: hex(0xf8f8f5),
    sidebar: hex(0xecebe6),
    sunk: hex(0xe3e2dc),
    border: hex(0xd5d4cd),
    border_strong: hex(0xbdbcb4),
    text: hex(INK),
    text_muted: hex(0x5d6763),
    text_faint: hex(0x67716d),
    accent: hex(0x2563d4),
    accent_text: hex(0xffffff),
    accent_fill: hex(0x2563d4),
    accent_fill_text: hex(0xffffff),
    selection: hex(0xdfe8f8),
    hover: alpha(INK, 0.05),
    danger: hex(0xc8431d),
    warning_bg: hex(0xfdf1dc),
    warning_border: hex(0xeed3a4),
    caution: hex(0x9a4a0c),
    track: hex(0xe3e2dc),
    tm_folder: hex(0xe3e2dc),
    tm_group: hex(0xd3d2ca),
    tm_stripe: alpha(INK, 0.14),
    tm_ink: hex(INK),
    tm_hover: alpha(INK, 0.6),
    data: BINS,
    other: hex(0xb7b6ae),
};

pub const DARK: Palette = Palette {
    dark: true,
    shell: hex(0x0b100e),
    shell_raised: hex(0x1d2623),
    shell_border: hex(0x34413c),
    shell_text: hex(0xe8edea),
    shell_muted: hex(0x8f9d97),
    bg: hex(0x19201e),
    sidebar: hex(0x121816),
    sunk: hex(0x212a27),
    border: hex(0x2c3733),
    border_strong: hex(0x3d4a45),
    text: hex(0xe8edea),
    text_muted: hex(0xa1ada8),
    text_faint: hex(0x88958f),
    accent: hex(0x6f9cf0),
    accent_text: hex(0x0b100e),
    accent_fill: hex(0x2a6fd8),
    accent_fill_text: hex(0xffffff),
    selection: hex(0x1f2f4d),
    hover: alpha(0xffffff, 0.05),
    danger: hex(0xc8431d),
    warning_bg: hex(0x2c2414),
    warning_border: hex(0x4d3d1c),
    caution: hex(0xf0a46b),
    track: hex(0x2a3430),
    tm_folder: hex(0x212a27),
    tm_group: hex(0x2e3935),
    tm_stripe: alpha(0xffffff, 0.12),
    tm_ink: hex(INK),
    tm_hover: alpha(0xe8edea, 0.75),
    data: DARK_BINS,
    other: hex(0x8f9a96),
};

#[cfg(test)]
mod tests {
    use super::super::contrast;
    use super::*;

    #[test]
    fn every_theme_keeps_text_readable() {
        for (p, name) in ThemeId::ALL
            .into_iter()
            .flat_map(|id| [(id.palette(), id.name()), (id.shell_palette(), "shell")])
        {
            assert!(contrast(p.text, p.bg) >= 7.0, "{name}: text");
            assert!(contrast(p.text_muted, p.bg) >= 4.5, "{name}: muted text");
            assert!(
                contrast(p.text_muted, p.sidebar) >= 4.5,
                "{name}: muted text on the ground"
            );
            assert!(
                contrast(p.text_faint, p.sidebar) >= 3.0,
                "{name}: faint text"
            );
            assert!(
                contrast(p.accent_text, p.accent) >= 4.5,
                "{name}: accent button text"
            );
            assert!(
                contrast(p.accent_fill_text, p.accent_fill) >= 4.5,
                "{name}: text on accent fills"
            );
            assert!(
                contrast(Color32::WHITE, p.danger) >= 4.5,
                "{name}: danger button text"
            );
            assert!(contrast(p.shell_text, p.shell) >= 7.0, "{name}: shell text");
            assert!(
                contrast(p.shell_muted, p.shell) >= 4.5,
                "{name}: muted shell text"
            );
            assert!(contrast(p.caution, p.warning_bg) >= 4.5, "{name}: warnings");
            assert!(
                contrast(p.accent, p.bg) >= 3.0,
                "{name}: accent on the background"
            );
        }
    }

    /// Chart shapes need 3:1 against the panel they sit on. Light's yellow is the one
    /// exception (recycling yellow); every bin also carries its name and plate number.
    #[test]
    fn bins_stand_out_from_the_panels() {
        for id in ThemeId::ALL {
            let p = id.palette();
            for (i, color) in p.data.into_iter().enumerate() {
                if !p.dark && i == 2 {
                    continue;
                }
                assert!(
                    contrast(color, p.bg) >= 3.0,
                    "{}: bin {:02} on the panel",
                    id.name(),
                    i + 1
                );
            }
        }
    }

    #[test]
    fn labels_on_every_bin_stay_readable() {
        for id in ThemeId::ALL {
            let p = id.palette();
            for color in p.data.into_iter().chain([p.other, p.tm_group]) {
                assert!(
                    contrast(p.ink_on(color), color) >= 4.5,
                    "{}: label on {color:?}",
                    id.name()
                );
            }
        }
    }
}
