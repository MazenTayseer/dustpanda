//! Colors, fonts and sizes shared by every Dustpanda app. A theme is a palette: the
//! colors of the app and of its charts, its font and its corners.
//!
//! - `themes` Daylight and Ember
//! - `fonts`  the bundled fonts and the sizes used
//! - `ramp`   the six-step color scales of the charts (size, time untouched)

mod fonts;
mod ramp;
mod themes;

pub mod space;
pub mod text;

pub use fonts::{bold, condensed, heavy, medium, mono, regular, semibold};
pub use ramp::{AGE_STEPS, Ramp, age_step, size_steps};
pub use themes::{ThemeChoice, ThemeId};

use egui::{self, Color32, Theme, ThemePreference};

/// The height of buttons and other controls.
pub const CONTROL_HEIGHT: f32 = 36.0;

/// The colors of one theme.
#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    /// The cleanup bar along the bottom (navy in Daylight, a panel in Ember).
    pub shell: Color32,
    /// Controls sitting on the bar, and their borders.
    pub shell_raised: Color32,
    pub shell_border: Color32,
    pub shell_text: Color32,
    pub shell_muted: Color32,
    /// The window itself, under the top bar and between the panels.
    pub ground: Color32,
    /// Panels, dialogs and lists.
    pub bg: Color32,
    /// The ground the panels sit on (the same as `ground`).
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
    /// The line around the focus ring (`accent`), which keeps it visible on any color.
    pub focus_edge: Color32,
    /// The main action's fill (navy in Daylight, yellow in Ember) and its text.
    pub accent_fill: Color32,
    pub accent_fill_text: Color32,
    /// Something was done: the fill of the toast that says so, and its text.
    pub success: Color32,
    pub success_text: Color32,
    pub selection: Color32,
    pub hover: Color32,
    /// Deleting for good: the button's fill, the text on it, and the color as text.
    pub danger: Color32,
    pub danger_text: Color32,
    pub danger_ink: Color32,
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
    /// The outline (and tick badge) of items in Cleanup, on the map.
    pub got: Color32,
    /// The sunburst's folder rings, from the inside out: quiet, so the files carry the color.
    pub folder_ring: [Color32; 3],
    /// The size ramp, small to big, and the time-untouched ramp, recent to long ago.
    pub size: [Color32; 6],
    pub age: [Color32; 6],
    /// What the age ramp means, as its legend says: the two run opposite ways.
    pub age_legend: &'static str,
}

/// What the size ramp means, as its legend says, in both themes.
pub const SIZE_LEGEND: &str = "Hotter means bigger";

/// How round corners are, whatever the theme.
pub mod radius {
    /// Buttons, inputs and rows.
    pub const CONTROL: u8 = 6;
    /// Panels and menus.
    pub const PANEL: u8 = 6;
    pub const DIALOG: u8 = 10;
    /// Map tiles: square.
    pub const TILE: u8 = 0;
}

impl Palette {
    /// The fill of a field that is a page's main place to type: a step nearer than a panel.
    pub fn field(&self) -> Color32 {
        if self.dark { self.hover } else { self.bg }
    }

    /// What the map is drawn on: the window itself, not a panel.
    pub fn map_bg(&self) -> Color32 {
        self.ground
    }

    /// The text color for labels on `fill`: white on dark tiles, dark ink on light ones,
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
    if p.dark {
        Color32::from_black_alpha(150)
    } else {
        // Daylight dims toward its own navy rather than gray.
        Color32::from_rgba_unmultiplied(16, 40, 74, 90)
    }
}

/// `a` moved toward `b` by `t` (0 = a, 1 = b).
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let ch = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()))
}

fn active_key() -> egui::Id {
    egui::Id::unique("cleaning-kits-theme")
}

/// The theme showing now.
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

/// Marks `ui` as part of the shell (the cleanup bar) for this frame:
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

fn choice_key() -> egui::Id {
    egui::Id::unique("cleaning-kits-theme-choice")
}

/// What was chosen in Settings: a theme, or whichever matches the system.
pub fn choice(ctx: &egui::Context) -> ThemeChoice {
    ctx.data(|d| d.get_temp(choice_key())).unwrap_or_default()
}

/// Installs the fonts and the default theme, and what runs around every frame: following
/// the system's appearance and Reduce Motion, the menu bar's shortcuts, the focus ring.
/// Once per window.
pub fn install(ctx: &egui::Context) {
    apply(ctx, ThemeChoice::default());
    ctx.on_begin_pass(
        "dustpanda",
        std::sync::Arc::new(|ui| {
            let ctx = ui.ctx();
            follow_system(ctx);
            crate::motion::follow_system(ctx);
            crate::shortcuts::begin_pass(ctx);
        }),
    );
    ctx.on_end_pass(
        "dustpanda focus ring",
        std::sync::Arc::new(crate::focus::draw_ring),
    );
}

/// Switches the whole app to a theme, or to whichever matches the system from now on.
pub fn apply(ctx: &egui::Context, choice: impl Into<ThemeChoice>) {
    let choice = choice.into();
    ctx.data_mut(|d| d.insert_temp(choice_key(), choice));
    for id in ThemeId::ALL {
        let p = id.palette();
        style(ctx, egui_theme(p), p);
    }
    match choice.theme() {
        Some(id) => {
            ctx.set_theme(egui_theme(id.palette()));
            show(ctx, id);
        }
        None => {
            ctx.set_theme(ThemePreference::System);
            show(ctx, matching(ctx.system_theme()));
        }
    }
}

fn egui_theme(p: &Palette) -> Theme {
    if p.dark { Theme::Dark } else { Theme::Light }
}

/// The theme for the system's appearance; the default one where it says nothing.
fn matching(system: Option<Theme>) -> ThemeId {
    match system {
        Some(Theme::Light) => ThemeId::Daylight,
        Some(Theme::Dark) => ThemeId::Ember,
        None => ThemeId::default(),
    }
}

/// While "Match system" is chosen, switches when the system does (macOS at dusk).
fn follow_system(ctx: &egui::Context) {
    if choice(ctx) == ThemeChoice::System {
        let id = matching(ctx.system_theme());
        if id != active(ctx) {
            show(ctx, id);
        }
    }
}

/// Puts a theme's colors in use, and the font the first time.
fn show(ctx: &egui::Context, id: ThemeId) {
    let fonts_key = egui::Id::unique("cleaning-kits-font");
    if ctx.data(|d| d.get_temp::<()>(fonts_key)).is_none() {
        ctx.set_fonts(fonts::definitions());
        ctx.data_mut(|d| d.insert_temp(fonts_key, ()));
    }
    ctx.data_mut(|d| d.insert_temp(active_key(), id));
}

fn style(ctx: &egui::Context, theme: Theme, p: &Palette) {
    ctx.style_mut_of(theme, |style| {
        use egui::TextStyle::*;
        style.text_styles = [
            (Small, text::caption()),
            (Body, text::body()),
            (Button, text::button()),
            (Heading, text::heading()),
            (Monospace, text::code()),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(16.0, 8.0);
        style.spacing.interact_size.y = CONTROL_HEIGHT;
        style.interaction.selectable_labels = true;

        let v = &mut style.visuals;
        v.dark_mode = p.dark;
        v.interact_cursor = Some(egui::CursorIcon::PointingHand);
        v.panel_fill = p.ground;
        v.window_fill = p.bg;
        v.extreme_bg_color = p.bg;
        v.faint_bg_color = p.sunk;
        v.override_text_color = Some(p.text);
        v.hyperlink_color = p.accent;
        v.selection.bg_fill = p.selection;
        v.selection.stroke = egui::Stroke::new(1.0, p.accent);
        v.window_stroke = egui::Stroke::NONE;
        v.window_corner_radius = radius::DIALOG.into();
        v.menu_corner_radius = radius::PANEL.into();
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
            w.corner_radius = radius::CONTROL.into();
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
