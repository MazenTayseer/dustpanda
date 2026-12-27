//! The two themes: Daylight (the default, light) and Ember (dark).
//!
//! Daylight is a clear sky: white panels on a pale blue ground, navy ink, and charts
//! from cool blue (small) to warm red (big). Ember is a dark plum night: panels a step
//! above the ground, yellow for the main action, and charts that glow hotter, from deep
//! purple to yellow. Each theme has its own font (Hanken Grotesk, Onest).

use super::{Font, Palette, alpha, hex};
use egui::Color32;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum ThemeId {
    /// Saved settings from before the two themes were redrawn said "Light" and "Dark".
    #[serde(alias = "Light")]
    Daylight,
    /// The theme an app opens in until another is picked.
    #[default]
    #[serde(alias = "Dark")]
    Ember,
}

/// What Settings offers: a theme, or whichever matches the system. Saved under the theme's
/// own names, so settings from before "Match system" still read.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum ThemeChoice {
    System,
    #[serde(alias = "Light")]
    Daylight,
    #[default]
    #[serde(alias = "Dark")]
    Ember,
}

impl ThemeChoice {
    pub const ALL: [ThemeChoice; 3] = [
        ThemeChoice::Daylight,
        ThemeChoice::Ember,
        ThemeChoice::System,
    ];

    /// The theme chosen; None for whichever matches the system.
    pub fn theme(self) -> Option<ThemeId> {
        match self {
            ThemeChoice::System => None,
            ThemeChoice::Daylight => Some(ThemeId::Daylight),
            ThemeChoice::Ember => Some(ThemeId::Ember),
        }
    }

    pub fn name(self) -> &'static str {
        self.theme().map_or("Match System", ThemeId::name)
    }

    /// A few words on it, for the Settings picker.
    pub fn blurb(self) -> &'static str {
        self.theme().map_or(
            "Daylight while your Mac is light, Ember while it is dark.",
            ThemeId::blurb,
        )
    }
}

impl From<ThemeId> for ThemeChoice {
    fn from(id: ThemeId) -> Self {
        match id {
            ThemeId::Daylight => ThemeChoice::Daylight,
            ThemeId::Ember => ThemeChoice::Ember,
        }
    }
}

impl ThemeId {
    pub const ALL: [ThemeId; 2] = [ThemeId::Daylight, ThemeId::Ember];

    pub fn name(self) -> &'static str {
        match self {
            ThemeId::Daylight => "Daylight",
            ThemeId::Ember => "Ember",
        }
    }

    /// A few words on the theme, for the Settings picker.
    pub fn blurb(self) -> &'static str {
        match self {
            ThemeId::Daylight => "Light. White panels on a pale blue sky.",
            ThemeId::Ember => "Dark. Plum panels that glow warmer for bigger and older.",
        }
    }

    pub fn palette(self) -> &'static Palette {
        match self {
            ThemeId::Daylight => &DAYLIGHT,
            ThemeId::Ember => &EMBER,
        }
    }

    /// The palette for things drawn on the cleanup bar.
    pub fn shell_palette(self) -> &'static Palette {
        match self {
            ThemeId::Daylight => &DAYLIGHT_BAR,
            ThemeId::Ember => &EMBER_BAR,
        }
    }
}

/// Daylight's navy ink.
const NAVY: u32 = 0x10284a;
/// Dark ink for labels on Ember's yellow and orange.
const EMBER_INK: u32 = 0x1c2421;

pub const DAYLIGHT: Palette = Palette {
    dark: false,
    font: Font::HankenGrotesk,
    shell: hex(NAVY),
    shell_raised: hex(0x223d63),
    shell_border: hex(0x3a5579),
    shell_text: hex(0xffffff),
    shell_muted: hex(0xbcd0df),
    ground: hex(0xd8ebf4),
    bg: hex(0xffffff),
    sidebar: hex(0xd8ebf4),
    sunk: hex(0xe4f0f6),
    border: hex(0xc3d9e5),
    border_strong: hex(0xb4cfdd),
    text: hex(NAVY),
    text_muted: hex(0x48607a),
    text_faint: hex(0x566c84),
    accent: hex(NAVY),
    accent_text: hex(0xffffff),
    focus_edge: hex(0xffffff),
    accent_fill: hex(NAVY),
    accent_fill_text: hex(0xffffff),
    success: hex(0x1a7349),
    success_text: hex(0xffffff),
    selection: hex(0xdbdfe4),
    hover: hex(0xf1f2f4),
    danger: hex(0xb01e50),
    danger_text: hex(0xffffff),
    danger_ink: hex(0xb01e50),
    warning_bg: hex(0xfff0cf),
    warning_border: hex(0xefcf8c),
    caution: hex(0x7d4300),
    track: hex(0xe4f0f6),
    tm_folder: hex(0xffffff),
    tm_group: hex(0xdbe6ec),
    tm_stripe: alpha(NAVY, 0.14),
    tm_ink: hex(NAVY),
    tm_hover: alpha(NAVY, 0.6),
    got: hex(NAVY),
    map_on_panel: true,
    folder_ring: [hex(0xe9f1f5), hex(0xdce8ee), hex(0xcfdfe8)],
    size: [
        hex(0xc4e2ec),
        hex(0xefc93c),
        hex(0xf4a52d),
        hex(0xec7c31),
        hex(0xc74a23),
        hex(0x9f2c1a),
    ],
    age: [
        hex(0xec7d38),
        hex(0xf8b950),
        hex(0xf6e48e),
        hex(0xbfe0ec),
        hex(0x74b6d6),
        hex(0x2d6da6),
    ],
    size_legend: "Warmer means bigger",
    age_legend: "Colder means longer untouched",
    r_control: 8,
    r_panel: 10,
    r_dialog: 14,
    r_tile: 3,
};

pub const EMBER: Palette = Palette {
    dark: true,
    font: Font::Onest,
    shell: hex(0x1e1529),
    shell_raised: hex(0x2b2235),
    shell_border: hex(0x62556c),
    shell_text: hex(0xf7eff8),
    shell_muted: hex(0xb9a8c0),
    ground: hex(0x100b17),
    bg: hex(0x1e1529),
    sidebar: hex(0x100b17),
    sunk: hex(0x100b17),
    border: hex(0x382a45),
    border_strong: hex(0x62556c),
    text: hex(0xf7eff8),
    text_muted: hex(0xb9a8c0),
    text_faint: hex(0xa594ad),
    accent: hex(0xfbd65a),
    accent_text: hex(EMBER_INK),
    focus_edge: hex(0x100b17),
    accent_fill: hex(0xfbd65a),
    accent_fill_text: hex(EMBER_INK),
    success: hex(0x5fcb96),
    success_text: hex(EMBER_INK),
    selection: hex(0x3f3648),
    hover: hex(0x2b2235),
    danger: hex(0xff8095),
    danger_text: hex(0x2a0710),
    danger_ink: hex(0xff8095),
    warning_bg: hex(0x35231b),
    warning_border: hex(0x6b4a2c),
    caution: hex(0xffc98a),
    track: hex(0x100b17),
    tm_folder: hex(0x100b17),
    tm_group: hex(0x2a1f38),
    tm_stripe: alpha(0xffffff, 0.12),
    tm_ink: hex(EMBER_INK),
    tm_hover: alpha(0xf7eff8, 0.75),
    got: hex(0xffffff),
    map_on_panel: false,
    folder_ring: [hex(0x2a2035), hex(0x251c30), hex(0x20182a)],
    size: EMBER_RAMP,
    age: EMBER_RAMP,
    size_legend: "Hotter means bigger",
    age_legend: "Hotter means longer untouched",
    r_control: 6,
    r_panel: 6,
    r_dialog: 10,
    r_tile: 0,
};

/// Ember's one ramp, cool to hot: for size and for time untouched alike.
const EMBER_RAMP: [Color32; 6] = [
    hex(0x34205a),
    hex(0x642578),
    hex(0xa1326f),
    hex(0xe2624f),
    hex(0xf58b33),
    hex(0xfbd65a),
];

/// `p` as seen on the cleanup bar: the bar is the background, and its main button turns
/// over (white on Daylight's navy bar; Ember keeps its yellow).
const fn on_bar(p: Palette) -> Palette {
    let (fill, ink) = if p.dark {
        (p.accent_fill, p.accent_fill_text)
    } else {
        (hex(0xffffff), hex(NAVY))
    };
    Palette {
        ground: p.shell,
        bg: p.shell,
        sidebar: p.shell,
        sunk: p.shell_raised,
        border: p.shell_border,
        border_strong: p.shell_border,
        text: p.shell_text,
        text_muted: p.shell_muted,
        text_faint: p.shell_muted,
        accent: if p.dark { p.accent } else { hex(0xffffff) },
        accent_text: ink,
        accent_fill: fill,
        accent_fill_text: ink,
        selection: p.shell_raised,
        hover: alpha(0xffffff, 0.08),
        ..p
    }
}

const DAYLIGHT_BAR: Palette = on_bar(DAYLIGHT);
const EMBER_BAR: Palette = on_bar(EMBER);

#[cfg(test)]
mod tests {
    use super::super::contrast;
    use super::*;

    #[test]
    fn every_theme_keeps_text_readable() {
        for (p, name) in ThemeId::ALL
            .into_iter()
            .flat_map(|id| [(id.palette(), id.name()), (id.shell_palette(), "bar")])
        {
            assert!(contrast(p.text, p.bg) >= 7.0, "{name}: text");
            assert!(
                contrast(p.text, p.ground) >= 7.0,
                "{name}: text on the ground"
            );
            assert!(contrast(p.text_muted, p.bg) >= 4.5, "{name}: muted text");
            assert!(
                contrast(p.text_muted, p.sidebar) >= 4.5,
                "{name}: muted text on the ground"
            );
            assert!(
                contrast(p.text_muted, p.selection) >= 4.5,
                "{name}: muted text on a selected row"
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
                contrast(p.danger_text, p.danger) >= 4.5,
                "{name}: danger button text"
            );
            assert!(
                contrast(p.success_text, p.success) >= 4.5,
                "{name}: text on success"
            );
            // Nothing on the bar is set in red.
            assert!(
                name == "bar" || contrast(p.danger_ink, p.bg) >= 4.5,
                "{name}: danger as text"
            );
            assert!(contrast(p.shell_text, p.shell) >= 7.0, "{name}: bar text");
            assert!(
                contrast(p.shell_muted, p.shell) >= 4.5,
                "{name}: muted bar text"
            );
            assert!(contrast(p.caution, p.warning_bg) >= 4.5, "{name}: warnings");
            assert!(
                contrast(p.accent, p.bg) >= 3.0,
                "{name}: accent on the background"
            );
        }
    }

    /// Every step of both ramps carries a readable label, and the ends of each ramp
    /// are told apart by more than color: the legend names every step.
    #[test]
    fn labels_on_every_ramp_step_stay_readable() {
        for id in ThemeId::ALL {
            let p = id.palette();
            for color in p.size.into_iter().chain(p.age).chain([p.tm_group]) {
                assert!(
                    contrast(p.ink_on(color), color) >= 4.5,
                    "{}: label on {color:?}",
                    id.name()
                );
            }
        }
    }

    /// A toast saying something was done stands out from what it floats over, and is not
    /// taken for a button.
    #[test]
    fn success_stands_out_and_is_no_action_color() {
        for id in ThemeId::ALL {
            let p = id.palette();
            for behind in [p.bg, p.ground] {
                assert!(contrast(p.success, behind) >= 3.0, "{}", id.name());
            }
            for other in [p.accent_fill, p.danger, p.caution] {
                assert_ne!(p.success, other, "{}", id.name());
            }
        }
    }

    /// The focus ring is two lines, and one of them stands out from anything it can sit on:
    /// panels, the ground, the bar, buttons and every map tile.
    #[test]
    fn the_focus_ring_shows_on_everything() {
        for id in ThemeId::ALL {
            let p = id.palette();
            let grounds = [p.bg, p.ground, p.sunk, p.shell, p.selection];
            let fills = [p.accent_fill, p.danger, p.success];
            for behind in grounds.into_iter().chain(fills).chain(p.size).chain(p.age) {
                let best = contrast(p.accent, behind).max(contrast(p.focus_edge, behind));
                assert!(best >= 3.0, "{}: on {behind:?}", id.name());
            }
            assert!(contrast(p.accent, p.focus_edge) >= 3.0, "{}", id.name());
        }
    }

    /// Bigger is always further from the panel in lightness too, so the size colors keep
    /// their order in gray and for people who don't tell the hues apart.
    #[test]
    fn the_size_ramp_reads_in_order_without_its_hues() {
        for id in ThemeId::ALL {
            let p = id.palette();
            let steps = p.size.map(|c| contrast(c, p.map_bg()));
            for pair in steps.windows(2) {
                assert!(pair[1] >= pair[0] * 1.15, "{}: {steps:?}", id.name());
            }
        }
    }

    /// The selected item's ring and the Cleanup outline need 3:1 against the map.
    #[test]
    fn map_outlines_stand_out() {
        for id in ThemeId::ALL {
            let p = id.palette();
            let map = p.map_bg();
            assert!(
                contrast(p.got, map) >= 3.0,
                "{}: cleanup outline",
                id.name()
            );
            assert!(contrast(p.text, map) >= 3.0, "{}: selected ring", id.name());
        }
    }
}
