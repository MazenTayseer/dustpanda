//! Drawing the AI helper's panel and its top bar button (the design: the canvas
//! "Tidybara helper panel"). Reports what the person did as `Did`s.

use egui::{
    Align, Color32, Frame, Layout, Margin, Rect, RichText, Role, Sense, Stroke, StrokeKind, Ui,
    Vec2, WidgetInfo, vec2,
};
use kit::frame::{PANEL_GAP, Surface};
use kit::theme::{self, Palette};
use kit::widgets::{self, Kind, icons::Icon};

use super::chat::{Chat, Entry};
use super::suggest::Suggestion;
use kit::format;
use kit::widgets::Tick;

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
    Send,
    NewChat,
    /// Tick or untick item `.1` of the suggestion card at entry `.0`.
    Tick(usize, usize),
    /// Add the ticked items of the card at this entry to Cleanup.
    AddToCleanup(usize),
}

/// The line an empty chat shows.
pub(crate) const EMPTY_CHAT: &str =
    "Ask what takes the space, what something is, or what's safe to clear.";
/// What the panel says it sends, under the question.
pub(crate) const SENDS: &str = "Sends names, sizes and dates. Never what's inside your files.";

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
pub(crate) fn show(
    ui: &mut Ui,
    surface: Surface,
    view: &View,
    chat: &mut Chat,
    did: &mut Vec<Did>,
) {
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
                header(ui, p, matches!(view, View::Ready), did);
                match view {
                    View::Off => off(ui, p, did),
                    View::Checking => checking(ui, p),
                    View::Missing => missing(ui, p, did),
                    View::SignedOut => signed_out(ui, p, did),
                    View::Failed(why) => failed(ui, p, why, did),
                    View::Ready => ready(ui, p, chat, did),
                }
            });
        });
}

/// The sparkle, "AI helper", and the close button, over a line.
fn header(ui: &mut Ui, p: &Palette, ready: bool, did: &mut Vec<Did>) {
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
    if ready {
        bar.add_space(2.0);
        pill(&mut bar, p, "Claude Code");
    }
    bar.with_layout(Layout::right_to_left(Align::Center), |bar| {
        if widgets::icon_button(bar, Icon::Close, "Close AI helper", false, true).clicked() {
            did.push(Did::Close);
        }
        if ready && widgets::icon_button(bar, Icon::Plus, "New chat", false, true).clicked() {
            did.push(Did::NewChat);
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

/// A small label on a sunk background: which program the helper runs on.
fn pill(ui: &mut Ui, p: &Palette, text: &str) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), theme::medium(12.0), p.text_muted);
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x + 16.0, 22.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    ui.painter().rect_filled(rect, p.r_control.min(6), p.sunk);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, p.text_muted);
}

/// The chat: what was said, scrolling, over the question box.
fn ready(ui: &mut Ui, p: &Palette, chat: &mut Chat, did: &mut Vec<Did>) {
    egui::Panel::bottom("ai-helper-ask")
        .show_separator_line(false)
        .frame(Frame::new().inner_margin(Margin {
            left: 12,
            right: 12,
            top: 10,
            bottom: 12,
        }))
        .show(ui, |ui| ask(ui, p, chat, did));
    let rect = ui.available_rect_before_wrap();
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, p.border),
    );
    egui::CentralPanel::default()
        .frame(Frame::new().inner_margin(Margin::symmetric(14, 12)))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .stick_to_bottom(true)
                .show(ui, |ui| conversation(ui, p, chat, did));
        });
}

fn conversation(ui: &mut Ui, p: &Palette, chat: &Chat, did: &mut Vec<Did>) {
    ui.spacing_mut().item_spacing.y = 12.0;
    if chat.entries.is_empty() {
        ui.label(
            RichText::new(EMPTY_CHAT)
                .font(theme::regular(14.0))
                .color(p.text_muted),
        );
    }
    for (index, entry) in chat.entries.iter().enumerate() {
        match entry {
            Entry::Suggestion(card) => suggestion(ui, p, index, card, did),
            Entry::User(text) => {
                ui.with_layout(Layout::top_down(Align::Max), |ui| {
                    Frame::new()
                        .fill(p.sunk)
                        .corner_radius(p.r_panel)
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_max_width(260.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(text).font(theme::regular(14.0)).color(p.text),
                                )
                                .wrap(),
                            );
                        });
                });
            }
            Entry::Assistant(text) => {
                ui.add(
                    egui::Label::new(RichText::new(text).font(theme::regular(14.0)).color(p.text))
                        .wrap(),
                );
            }
            Entry::Looked(text) => {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (icon, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                    widgets::icons::paint(ui.painter(), icon, Icon::Check, p.text_faint);
                    ui.label(
                        RichText::new(text)
                            .font(theme::regular(12.0))
                            .color(p.text_faint),
                    );
                });
            }
            Entry::Notice(text) => {
                ui.add(
                    egui::Label::new(
                        RichText::new(text)
                            .font(theme::regular(13.0))
                            .color(p.caution),
                    )
                    .wrap(),
                );
            }
        }
    }
    if chat.waiting && !matches!(chat.entries.last(), Some(Entry::Assistant(_))) {
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new().size(13.0).color(p.text_muted));
            ui.label(
                RichText::new("Thinking…")
                    .font(theme::regular(13.0))
                    .color(p.text_muted),
            );
        });
    }
}

/// A suggestion card: the items with a tick box, size and reason, and the button that
/// adds the ticked ones to Cleanup.
fn suggestion(ui: &mut Ui, p: &Palette, entry: usize, card: &Suggestion, did: &mut Vec<Did>) {
    Frame::new()
        .fill(p.bg)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(p.r_panel)
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label(
                RichText::new("Suggested to clear")
                    .font(theme::bold(13.0))
                    .color(p.text),
            );
            for (index, item) in card.items.iter().enumerate() {
                let tick = if item.ticked { Tick::On } else { Tick::Off };
                let row = ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let (boxed, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    widgets::paint_checkbox(ui.painter(), boxed, tick, p);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&item.name)
                                    .font(theme::medium(13.0))
                                    .color(p.text),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format::bytes(item.size))
                                        .font(theme::regular(12.0))
                                        .color(p.text_muted),
                                );
                            });
                        });
                        if !item.reason.is_empty() {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&item.reason)
                                        .font(theme::regular(12.0))
                                        .color(p.text_muted),
                                )
                                .wrap(),
                            );
                        }
                    });
                });
                let response = ui.interact(
                    row.response.rect,
                    ui.scope_id().with(("suggested", entry, index)),
                    if card.added {
                        Sense::hover()
                    } else {
                        Sense::click()
                    },
                );
                response.widget_info(|| {
                    WidgetInfo::selected(Role::CheckBox, !card.added, item.ticked, &item.name)
                });
                if response.clicked() {
                    did.push(Did::Tick(entry, index));
                }
            }
            let (count, size) = card.ticked();
            if card.added {
                ui.label(
                    RichText::new("Added to Cleanup")
                        .font(theme::medium(13.0))
                        .color(p.text_muted),
                );
            } else {
                let text = format!("Add {count} to Cleanup · {}", format::bytes(size));
                let width = ui.available_width();
                if widgets::button_wide(ui, &text, Kind::Primary, count > 0, width).clicked() {
                    did.push(Did::AddToCleanup(entry));
                }
            }
        });
}

/// The question box, its Send button, and what it sends.
fn ask(ui: &mut Ui, p: &Palette, chat: &mut Chat, did: &mut Vec<Did>) {
    ui.spacing_mut().item_spacing.y = 8.0;
    let can_send = !chat.waiting && !chat.input.trim().is_empty();
    Frame::new()
        .stroke(Stroke::new(1.0, p.border_strong))
        .corner_radius(p.r_control)
        .inner_margin(Margin {
            left: 12,
            right: 8,
            top: 8,
            bottom: 8,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let width = ui.available_width() - 32.0 - 8.0;
                let edit = egui::TextEdit::multiline(&mut chat.input)
                    .hint_text("Ask about this scan…")
                    .font(theme::regular(14.0))
                    .text_color(p.text)
                    .frame(Frame::NONE)
                    .desired_rows(2)
                    .desired_width(width)
                    .return_key(egui::KeyboardShortcut::new(
                        egui::Modifiers::SHIFT,
                        egui::Key::Enter,
                    ));
                let response = ui.add(edit);
                let entered = response.has_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
                ui.with_layout(Layout::bottom_up(Align::Max), |ui| {
                    if send_button(ui, p, can_send).clicked() || (entered && can_send) {
                        did.push(Did::Send);
                    }
                });
            });
        });
    ui.label(
        RichText::new(SENDS)
            .font(theme::regular(12.0))
            .color(p.text_faint),
    );
}

/// The square button with an arrow that sends the question.
fn send_button(ui: &mut Ui, p: &Palette, enabled: bool) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(32.0), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, "Send"));
    if ui.is_rect_visible(rect) {
        let (fill, ink) = if enabled {
            (p.accent_fill, p.accent_fill_text)
        } else {
            (p.sunk, p.text_faint)
        };
        ui.painter().rect_filled(rect, p.r_control, fill);
        let icon = Rect::from_center_size(rect.center(), Vec2::splat(14.0));
        widgets::icons::paint(ui.painter(), icon, Icon::SortUp, ink);
    }
    response
}
