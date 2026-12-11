//! Colors, fonts and sizes shared by every Cleaning Kits app. A theme is a palette: the
//! colors of the app and of its charts.
//!
//! - `themes` Light and Dark
//! - `fonts`  the bundled fonts and the sizes used

mod fonts;
mod themes;

pub use fonts::{bold, condensed, medium, mono, regular, semibold};
pub use themes::ThemeId;

use egui::{self, Color32, Theme};

/// Corner radii, from small to large: buttons and inputs, panels and menus, dialogs.
pub const RADIUS_CONTROL: u8 = 4;
pub const RADIUS_PANEL: u8 = 6;
pub const RADIUS_DIALOG: u8 = 8;
/// The height of buttons and other controls.
pub const CONTROL_HEIGHT: f32 = 36.0;

/// The colors of one theme.
#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    /// The shell: the top bar and the cleanup bar, darker than the work area in both themes.
    pub shell: Color32,
    /// Controls sitting on the shell (the view switch), and their borders.
    pub shell_raised: Color32,
    pub shell_border: Color32,
    pub shell_text: Color32,
    pub shell_muted: Color32,
    /// Panels, dialogs and lists.
    pub bg: Color32,
    /// The ground the panels sit on.
    pub sidebar: Color32,
    pub sunk: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub text_faint: Color32,
    /// The accent as text, lines and outlines.
    pub accent: Color32,
    pub accent_text: Color32,
    /// The accent as a filled shape (Accent buttons, the Trash bin): a saturated blue
    /// under white text in both themes, where `accent` is lifted for Dark.
    pub accent_fill: Color32,
    pub accent_fill_text: Color32,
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
    /// Dark text, for labels on light tiles (see `ink_on`).
    pub tm_ink: Color32,
    pub tm_hover: Color32,
    /// The eight bin colors, for charts: one per category (file type, top folder, ...).
    pub data: [Color32; 8],
    /// Files of no particular type.
    pub other: Color32,
}

impl Palette {
    /// The chart color for category `index` (file type, top folder, ...): one of `data`,
    /// or `other` past the end.
    pub fn data_color(&self, index: usize) -> Color32 {
        self.data.get(index).copied().unwrap_or(self.other)
    }

    /// The text color for labels on `fill`: white on dark bins, dark ink on light ones,
    /// whichever reads better.
    pub fn ink_on(&self, fill: Color32) -> Color32 {
        if contrast(Color32::WHITE, fill) >= contrast(self.tm_ink, fill) {
            Color32::WHITE
        } else {
            self.tm_ink
        }
    }
}

/// WCAG contrast ratio between two opaque colors.
pub fn contrast(a: Color32, b: Color32) -> f32 {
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
    egui::Id::unique("cleaning-kits-theme")
}

/// The theme the user chose.
pub fn active(ctx: &egui::Context) -> ThemeId {
    ctx.data(|d| d.get_temp(active_key())).unwrap_or_default()
}

/// The palette showing now, for the work area. Inside the shell use `palette_in`.
pub fn palette(ctx: &egui::Context) -> &'static Palette {
    active(ctx).palette()
}

fn shell_key() -> egui::Id {
    egui::Id::unique("cleaning-kits-shell")
}

/// Marks `ui` as part of the shell (the dark top bar, the cleanup bar) for this frame:
/// call it first thing in the panel. Text in it takes the shell's colors, and widgets
/// drawn in it pick the shell palette through `palette_in`.
pub fn shell(ui: &mut egui::Ui) {
    let frame = ui.ctx().cumulative_frame_nr();
    let rect = ui.max_rect();
    ui.ctx().data_mut(|d| {
        let (marked_in, rects) = d.get_temp_mut_or_default::<(u64, Vec<egui::Rect>)>(shell_key());
        if *marked_in != frame {
            *marked_in = frame;
            rects.clear();
        }
        rects.push(rect);
    });
    let p = active(ui.ctx()).shell_palette();
    ui.visuals_mut().override_text_color = Some(p.text);
}

/// The palette for drawing in `ui`: the shell palette inside a panel marked with `shell`,
/// the normal one everywhere else (popups and dialogs included, even over the shell).
pub fn palette_in(ui: &egui::Ui) -> &'static Palette {
    let id = active(ui.ctx());
    if ui.layer_id().order != egui::Order::Background {
        return id.palette();
    }
    let frame = ui.ctx().cumulative_frame_nr();
    let at = ui.max_rect().center();
    let on_shell = ui.ctx().data(|d| {
        d.get_temp::<(u64, Vec<egui::Rect>)>(shell_key())
            .is_some_and(|(marked_in, rects)| {
                marked_in == frame && rects.iter().any(|r| r.contains(at))
            })
    });
    if on_shell {
        id.shell_palette()
    } else {
        id.palette()
    }
}

/// Installs the fonts and the default theme (Light).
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
            (Small, regular(12.0)),
            (Body, regular(14.0)),
            (Button, semibold(14.0)),
            (Heading, bold(20.0)),
            (Monospace, mono(12.0)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(16.0, 8.0);
        style.spacing.interact_size.y = CONTROL_HEIGHT;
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
        v.window_corner_radius = RADIUS_DIALOG.into();
        v.menu_corner_radius = RADIUS_PANEL.into();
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
            w.corner_radius = RADIUS_CONTROL.into();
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
