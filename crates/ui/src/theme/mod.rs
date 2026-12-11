//! Colors, fonts and sizes. A theme is a palette: the colors of the app and of the maps.
//!
//! - `themes` Disk Sweep Light and Dark
//! - `fonts`  the Geist fonts and the sizes used

mod fonts;
mod themes;

pub use fonts::{medium, mono, regular, semibold};
pub use themes::ThemeId;

use crate::scan::FileType;
use eframe::egui::{self, Color32, Theme};

/// The colors of one theme.
#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub sidebar: Color32,
    pub sunk: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub text_faint: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub selection: Color32,
    pub hover: Color32,
    pub danger: Color32,
    pub warning_bg: Color32,
    pub warning_border: Color32,
    pub caution: Color32,
    pub track: Color32,
    /// Treemap: the frame around a folder's contents.
    pub tm_folder: Color32,
    /// Treemap and sunburst: "small items" tiles, and their stripes.
    pub tm_group: Color32,
    pub tm_stripe: Color32,
    /// Text on the colored tiles.
    pub tm_ink: Color32,
    pub tm_hover: Color32,
    /// Colors for the maps, one per file type (see `type_color`) or per top folder.
    pub data: [Color32; 8],
    /// Files of no particular type.
    pub other: Color32,
}

impl Palette {
    pub fn type_color(&self, t: FileType) -> Color32 {
        match t {
            FileType::Video => self.data[0],
            FileType::Code => self.data[1],
            FileType::Archive => self.data[2],
            FileType::App => self.data[3],
            FileType::Image => self.data[4],
            FileType::Audio => self.data[5],
            FileType::Document => self.data[6],
            FileType::Data => self.data[7],
            FileType::Other => self.other,
        }
    }
}

pub fn type_label(t: FileType) -> &'static str {
    match t {
        FileType::Image => "Images",
        FileType::Video => "Video",
        FileType::Audio => "Audio",
        FileType::Document => "Documents",
        FileType::Archive => "Archives",
        FileType::Code => "Code",
        FileType::App => "Apps",
        FileType::Data => "Data",
        FileType::Other => "Other",
    }
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

const fn alpha(rgb: u32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied_const(
        (rgb >> 16) as u8,
        (rgb >> 8) as u8,
        rgb as u8,
        (a * 255.0) as u8,
    )
}

/// The shade laid over the window behind a dialog: deep enough to read as "the app is paused".
pub fn backdrop(p: &Palette) -> Color32 {
    Color32::from_black_alpha(if p.dark { 150 } else { 100 })
}

/// `a` moved toward `b` by `t` (0 = a, 1 = b).
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let ch = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()))
}

fn active_key() -> egui::Id {
    egui::Id::unique("disksweep-theme")
}

/// The theme the user chose.
pub fn active(ctx: &egui::Context) -> ThemeId {
    ctx.data(|d| d.get_temp(active_key())).unwrap_or_default()
}

/// The palette showing now.
pub fn palette(ctx: &egui::Context) -> &'static Palette {
    active(ctx).palette()
}

/// Installs the fonts and the default theme (dark).
pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(fonts::definitions());
    apply(ctx, ThemeId::default());
}

/// Switches the whole app, egui's own widgets included, to a theme.
pub fn apply(ctx: &egui::Context, id: ThemeId) {
    ctx.data_mut(|d| d.insert_temp(active_key(), id));
    let p = id.palette();
    let theme = if p.dark { Theme::Dark } else { Theme::Light };
    style(ctx, theme, p);
    ctx.set_theme(theme);
}

fn style(ctx: &egui::Context, theme: Theme, p: &Palette) {
    ctx.style_mut_of(theme, |style| {
        use egui::TextStyle::*;
        style.text_styles = [
            (Small, regular(11.0)),
            (Body, regular(13.0)),
            (Button, medium(13.0)),
            (Heading, semibold(20.0)),
            (Monospace, mono(12.0)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.interact_size.y = 30.0;
        style.interaction.selectable_labels = false;

        let v = &mut style.visuals;
        v.dark_mode = p.dark;
        v.panel_fill = p.bg;
        v.window_fill = p.bg;
        v.extreme_bg_color = p.bg;
        v.faint_bg_color = p.sunk;
        v.override_text_color = Some(p.text);
        v.hyperlink_color = p.accent;
        v.selection.bg_fill = p.selection;
        v.selection.stroke = egui::Stroke::new(1.0, p.accent);
        v.window_stroke = egui::Stroke::NONE;
        v.window_corner_radius = 16.into();
        v.menu_corner_radius = 10.into();
        v.popup_shadow = egui::Shadow {
            offset: [0, 12],
            blur: 32,
            spread: 0,
            color: Color32::from_black_alpha(36),
        };
        v.window_shadow = egui::Shadow {
            offset: [0, 24],
            blur: 64,
            spread: 0,
            color: Color32::from_black_alpha(56),
        };
        for w in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.corner_radius = 7.into();
            w.fg_stroke.color = p.text;
        }
        v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, p.border);
        v.widgets.noninteractive.fg_stroke.color = p.text;
        v.widgets.inactive.weak_bg_fill = p.bg;
        v.widgets.inactive.bg_fill = p.sunk;
        v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, p.border);
        v.widgets.hovered.weak_bg_fill = p.sunk;
        v.widgets.hovered.bg_fill = p.sunk;
        v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, p.border_strong);
        v.widgets.active.weak_bg_fill = p.sunk;
        v.widgets.active.bg_stroke = egui::Stroke::new(1.0, p.border_strong);
    });
}
