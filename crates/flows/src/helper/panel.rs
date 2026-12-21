//! Drawing the AI helper's panel and its top bar button (the design: the canvas
//! "Tidybara helper panel"). Reports what the person did as `Did`s.

use egui::{
    Align, Color32, Frame, Layout, Margin, Rect, RichText, Role, Sense, Stroke, StrokeKind, Ui,
    Vec2, WidgetInfo, vec2,
};
use kit::frame::{PANEL_GAP, Surface};
use kit::theme::{self, Palette};
use kit::widgets::{self, Kind, icons::Icon};

/// The panel's width, without the gap to the window's edge.
pub(crate) const WIDTH: f32 = 360.0;

/// What the panel shows.
pub(crate) enum View {
    Off,
    Checking,
    Missing,
    SignedOut,
    Failed(String),
    Ready,
}

/// What the person did in the panel.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Did {
    TurnOn,
    NotNow,
    Close,
    CheckAgain,
    CopySignIn,
    GetClaudeCode,
}

/// "AI Helper" with the sparkle, filled while the panel is open.
pub(crate) fn toggle_button(ui: &mut Ui, open: bool) -> egui::Response {
    let p = theme::palette_in(ui);
    let label = "AI Helper";
    let galley =
        ui.painter()
            .layout_no_wrap(label.into(), theme::semibold(14.0), Color32::PLACEHOLDER);
    let size = vec2(
        14.0 + 16.0 + 7.0 + galley.size().x + 14.0,
        theme::CONTROL_HEIGHT,
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, open, label));
    if ui.is_rect_visible(rect) {
        let (fill, border, ink) = if open {
            (p.accent_fill, p.accent_fill, p.accent_fill_text)
        } else if response.hovered() {
            (p.hover, p.border_strong, p.text)
        } else {
            (p.bg, p.border_strong, p.text)
        };
        ui.painter().rect(
            rect,
            p.r_control,
            fill,
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        let icon = Rect::from_min_size(rect.left_center() + vec2(14.0, -8.0), Vec2::splat(16.0));
        widgets::icons::paint(ui.painter(), icon, Icon::Sparkle, ink);
        ui.painter().galley(
            icon.right_top() + vec2(7.0, 8.0 - galley.size().y / 2.0),
            galley,
            ink,
        );
    }
    response
}

/// The panel on the window's right.
pub(crate) fn show(ui: &mut Ui, surface: Surface, view: &View, did: &mut Vec<Did>) {
    let p = theme::palette(ui.ctx());
    let (margin, outer) = match surface {
        Surface::Panels => (
            Margin {
                left: 0,
                right: PANEL_GAP,
                top: 0,
                bottom: PANEL_GAP,
            },
            p.ground,
        ),
        Surface::Card => (Margin::ZERO, p.bg),
    };
    egui::Panel::right("ai-helper")
        .exact_size(WIDTH + margin.sum().x)
        .resizable(false)
        .show_separator_line(surface.divides())
        .frame(Frame::new().fill(outer).inner_margin(margin))
        .show(ui, |ui| {
            kit::frame::pane(ui, surface, Margin::ZERO, |ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                header(ui, p, did);
                match view {
                    View::Off => off(ui, p, did),
                    View::Checking => checking(ui, p),
                    View::Missing => missing(ui, p, did),
                    View::SignedOut => signed_out(ui, p, did),
                    View::Failed(why) => failed(ui, p, why, did),
                    View::Ready => ready(ui, p),
                }
            });
        });
}

/// The sparkle, "AI helper", and the close button, over a line.
fn header(ui: &mut Ui, p: &Palette, did: &mut Vec<Did>) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
    let mut bar = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(8.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    bar.add_space(8.0);
    let (icon, _) = bar.allocate_exact_size(Vec2::splat(17.0), Sense::hover());
    widgets::icons::paint(bar.painter(), icon, Icon::Sparkle, p.text);
    bar.add_space(-2.0);
    bar.label(
        RichText::new("AI helper")
            .font(theme::bold(15.0))
            .color(p.text),
    );
    bar.with_layout(Layout::right_to_left(Align::Center), |bar| {
        if widgets::icon_button(bar, Icon::Close, "Close AI helper", false, true).clicked() {
            did.push(Did::Close);
        }
    });
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, p.border),
    );
}

/// The first screen, before it is turned on: what it does, what it sends, and the switch.
fn off(ui: &mut Ui, p: &Palette, did: &mut Vec<Did>) {
    Frame::new()
        .inner_margin(Margin::symmetric(24, 24))
        .show(ui, |ui| {
            ui.set_min_height(ui.available_height());
            ui.spacing_mut().item_spacing.y = 16.0;
            ui.label(
                RichText::new("Ask about this scan")
                    .font(theme::heavy(24.0))
                    .color(p.text),
            );
            ui.label(
                RichText::new(
                    "The AI helper explains what things are and suggests what to clear. Its \
                 suggestions go to Cleanup. You still decide what moves to the Trash.",
                )
                .font(theme::regular(14.0))
                .color(p.text_muted),
            );
            Frame::new()
                .fill(p.sunk)
                .corner_radius(p.r_control)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let facts = [
                        ("What it sends", "Names, sizes and dates from this scan."),
                        (
                            "What it never does",
                            "Open your files, or delete anything itself.",
                        ),
                        ("Runs on", "Claude Code on this Mac, with your own sign-in."),
                    ];
                    for (i, (title, text)) in facts.iter().enumerate() {
                        if i > 0 {
                            let y = ui.cursor().top();
                            ui.painter().hline(
                                ui.max_rect().x_range(),
                                y,
                                Stroke::new(1.0, p.border),
                            );
                        }
                        Frame::new()
                            .inner_margin(Margin::symmetric(14, 12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.label(
                                    RichText::new(*title)
                                        .font(theme::semibold(13.0))
                                        .color(p.text),
                                );
                                ui.label(
                                    RichText::new(*text)
                                        .font(theme::regular(13.0))
                                        .color(p.text_muted),
                                );
                            });
                    }
                });
            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                let width = ui.available_width();
                if widgets::button_wide(ui, "Not Now", Kind::Normal, true, width).clicked() {
                    did.push(Did::NotNow);
                }
                if widgets::button_wide(ui, "Turn On AI Helper", Kind::Primary, true, width)
                    .clicked()
                {
                    did.push(Did::TurnOn);
                }
            });
        });
}

fn checking(ui: &mut Ui, p: &Palette) {
    ui.with_layout(
        Layout::centered_and_justified(egui::Direction::TopDown),
        |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space((ui.available_height() / 2.0 - 30.0).max(0.0));
                ui.add(egui::Spinner::new().size(24.0).color(p.text));
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Looking for Claude Code…")
                        .font(theme::regular(14.0))
                        .color(p.text_muted),
                );
            });
        },
    );
}

/// A short notice in the middle of the panel: an icon, a title, a line, then `actions`.
fn notice(
    ui: &mut Ui,
    p: &Palette,
    icon: Icon,
    title: &str,
    line: &str,
    actions: impl FnOnce(&mut Ui),
) {
    Frame::new()
        .inner_margin(Margin::symmetric(28, 24))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add_space((ui.available_height() / 2.0 - 110.0).max(0.0));
            ui.spacing_mut().item_spacing.y = 10.0;
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
            widgets::icons::paint(ui.painter(), rect, icon, p.text_muted);
            ui.label(RichText::new(title).font(theme::bold(19.0)).color(p.text));
            ui.label(
                RichText::new(line)
                    .font(theme::regular(14.0))
                    .color(p.text_muted),
            );
            ui.add_space(6.0);
            actions(ui);
        });
}

fn missing(ui: &mut Ui, p: &Palette, did: &mut Vec<Did>) {
    notice(
        ui,
        p,
        Icon::Sparkle,
        "The AI helper works with Claude Code or Codex",
        "Install one and sign in, then check again.",
        |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                if widgets::button(ui, "Check Again", Kind::Primary, true).clicked() {
                    did.push(Did::CheckAgain);
                }
                if widgets::link(ui, "Get Claude Code", 14.0).clicked() {
                    did.push(Did::GetClaudeCode);
                }
            });
        },
    );
}

fn signed_out(ui: &mut Ui, p: &Palette, did: &mut Vec<Did>) {
    notice(
        ui,
        p,
        Icon::Lock,
        "Claude Code isn't signed in",
        "Run this in Terminal to sign in, then check again.",
        |ui| {
            Frame::new()
                .fill(p.sunk)
                .corner_radius(p.r_control)
                .inner_margin(Margin {
                    left: 14,
                    right: 6,
                    top: 5,
                    bottom: 5,
                })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(ai::detect::CLAUDE)
                                .font(theme::mono(14.0))
                                .color(p.text),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if widgets::button_sized(ui, "Copy", Kind::Normal, true, 30.0).clicked()
                            {
                                did.push(Did::CopySignIn);
                            }
                        });
                    });
                });
            ui.add_space(4.0);
            if widgets::button(ui, "Check Again", Kind::Primary, true).clicked() {
                did.push(Did::CheckAgain);
            }
        },
    );
}

fn failed(ui: &mut Ui, p: &Palette, why: &str, did: &mut Vec<Did>) {
    let line = format!("It didn't say whether it's signed in ({why}).");
    notice(
        ui,
        p,
        Icon::Sparkle,
        "Claude Code didn't answer",
        &line,
        |ui| {
            if widgets::button(ui, "Check Again", Kind::Primary, true).clicked() {
                did.push(Did::CheckAgain);
            }
        },
    );
}

fn ready(ui: &mut Ui, p: &Palette) {
    notice(
        ui,
        p,
        Icon::Sparkle,
        "Ask about this scan",
        "Claude Code is ready.",
        |_| {},
    );
}
