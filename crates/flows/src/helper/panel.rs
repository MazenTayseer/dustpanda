//! Drawing the AI helper's panel and its top bar button (the design: the canvas
//! "Dustpanda helper panel"). Reports what the person did as `Did`s.

use ai::effort::Effort;
use ai::model::{Model, Models};
use egui::{
    Align, Frame, Layout, Margin, RichText, Role, Sense, Stroke, Ui, Vec2, WidgetInfo, vec2,
};
use kit::frame::{PANEL_GAP, Surface};
use kit::theme::{self, Palette};
use kit::widgets::{self, Kind, icons::Icon, menu};

use super::HelperSettings;
use super::chat::{Chat, Entry, Pointed};
use super::refs::{MEASURE_LIMIT, Measure, Reference};
use super::suggest::{Progress, Stage, Suggestion};
use kit::format;
use kit::widgets::Tick;

/// The panel's width until the person drags its edge, without the gap to the window's.
pub(crate) const WIDTH: f32 = 360.0;
/// The narrowest it can be dragged: its header still fits.
const MIN_WIDTH: f32 = 320.0;
/// The widest: lines of an answer stay easy to read.
const MAX_WIDTH: f32 = 640.0;
/// What is always left for the screen beside it.
const SCREEN_WIDTH: f32 = 600.0;

/// How wide the panel is in a window with `room`, when the person asks for `wanted`.
pub(crate) fn fit(wanted: f32, room: f32) -> f32 {
    let widest = (room - SCREEN_WIDTH).clamp(MIN_WIDTH, MAX_WIDTH);
    // Settings read back from a file may hold anything.
    if wanted.is_finite() {
        wanted.clamp(MIN_WIDTH, widest)
    } else {
        WIDTH.min(widest)
    }
}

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
    /// Stop the answer being written.
    Stop,
    /// Forget this chat and start another.
    NewChat,
    /// Open this item in the map: a path in an answer was clicked.
    Open(sweep::scan::NodeId),
    /// Open or close the group of steps that starts at this entry.
    ToggleSteps(usize),
    /// The panel's edge was dragged: this wide now.
    Resize(f32),
    /// Another model was chosen, for the next question on.
    UseModel(Model),
    /// Another effort was chosen, for the next question on.
    UseEffort(Effort),
    /// The picker of items to point at was opened.
    OpenPicker,
    /// Point the question at this item.
    Point(std::path::PathBuf),
    /// Take the chip of what is open off the question.
    LookAway,
    /// Take the chip at this index off the question.
    Unpoint(usize),
    /// Choose something outside the scan in Finder: a folder when true, else a file.
    Choose(bool),
    /// Tick or untick item `.1` of the suggestion card at entry `.0`.
    Tick(usize, usize),
    /// Tick every item of the suggestion card at this entry, or none.
    TickAll(usize, bool),
    /// Add the ticked items of the card at this entry to Cleanup.
    AddToCleanup(usize),
}

/// The line an empty chat shows.
pub(crate) const EMPTY_CHAT: &str =
    "Ask what takes the space, what something is, or what’s safe to clear.";
/// What the panel promises, under the question. What it does send is said in full before
/// it is turned on (`offer::FACTS`).
pub const SENDS: &str = "Never sends what’s in your files.";

/// "AI Helper" with the sparkle, filled while the panel is open.
pub(crate) fn toggle_button(ui: &mut Ui, open: bool) -> egui::Response {
    widgets::toggle_button(ui, Icon::Sparkle, "AI Helper", open)
}

/// The panel on the window's right.
pub(crate) fn show(
    ui: &mut Ui,
    surface: Surface,
    view: &View,
    settings: HelperSettings,
    chat: &mut Chat,
    did: &mut Vec<Did>,
) {
    let p = theme::palette(ui.ctx());
    let room = ui.available_width();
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
    let pane = egui::Panel::right("ai-helper")
        .exact_size(fit(settings.width, room) + margin.sum().x)
        .resizable(false)
        .show_separator_line(surface.divides())
        .frame(Frame::new().fill(outer).inner_margin(margin))
        .show(ui, |ui| {
            kit::frame::pane(ui, surface, Margin::ZERO, |ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                let is_ready = matches!(view, View::Ready);
                header(ui, p, is_ready, chat, did);
                match view {
                    View::Off => off(ui, p, did),
                    View::Checking => checking(ui),
                    View::Missing => missing(ui, p, did),
                    View::SignedOut => signed_out(ui, p, did),
                    View::Failed(why) => failed(ui, p, why, did),
                    View::Ready => ready(ui, p, settings, chat, did),
                }
            });
        });
    let rect = pane.response.rect;
    if let Some(x) = kit::frame::resize_edge(ui, "ai-helper-edge", rect.left(), rect.y_range()) {
        let width = (rect.right() - f32::from(margin.right) - x).round();
        did.push(Did::Resize(fit(width, room)));
    }
    widgets::keep_toasts_left_of(ui.ctx(), rect.left());
}

/// The sparkle, "AI helper", New Chat once there is a chat, and the close button, over a
/// line.
fn header(ui: &mut Ui, p: &Palette, ready: bool, chat: &Chat, did: &mut Vec<Did>) {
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
        if ready && !chat.entries.is_empty() {
            let new = widgets::small_icon_button(bar, Icon::Compose, "New Chat", 28.0);
            if new.clicked() {
                did.push(Did::NewChat);
            }
        }
    });
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, p.border),
    );
}

/// The model that answers and how hard it thinks, and the menu that changes them.
fn model_menu(ui: &mut Ui, settings: HelperSettings, chat: &Chat, did: &mut Vec<Did>) {
    let HelperSettings { model, effort, .. } = settings;
    let name = chat.models.name(model);
    // The version is in the tooltip: the row is narrow.
    let family = name.split(' ').next().unwrap_or(name);
    let label = format!("Model: {name}, effort: {}", effort.name());
    let button = widgets::menu_button(ui, family, effort.name(), &label);
    let align = egui::RectAlign::TOP_END;
    if let Some((use_model, use_effort)) =
        model_choices(&button, align, &chat.models, model, effort)
    {
        if use_model != model {
            did.push(Did::UseModel(use_model));
        }
        if use_effort != effort {
            did.push(Did::UseEffort(use_effort));
        }
    }
}

/// The menu of `button`: the models, and the efforts beside them. Returns what is chosen
/// from now on, when that changed.
pub(super) fn model_choices(
    button: &egui::Response,
    align: egui::RectAlign,
    models: &Models,
    model: Model,
    effort: Effort,
) -> Option<(Model, Effort)> {
    let mut chosen = (model, effort);
    menu::dropdown(button, align, 216.0, |ui| {
        menu::heading(ui, "Model");
        for choice in Model::ALL {
            let is_used = models.choice(model) == Some(choice);
            let item = menu::Item::choice(is_used, models.name(choice));
            if item.show(ui).clicked() {
                chosen.0 = choice;
            }
        }
        menu::separator(ui);
        menu::submenu(
            ui,
            "Effort",
            effort.name(),
            (132.0, Effort::ALL.len()),
            |ui| {
                for choice in Effort::ALL {
                    let item = menu::Item::choice(choice == effort, choice.name());
                    if item.show(ui).clicked() {
                        chosen.1 = choice;
                    }
                }
            },
        );
    });
    (chosen != (model, effort)).then_some(chosen)
}

/// The first screen, before it is turned on: what it does, what it sends, and the switch.
fn off(ui: &mut Ui, p: &Palette, did: &mut Vec<Did>) {
    Frame::new().inner_margin(Margin::same(24)).show(ui, |ui| {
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
            .font(theme::text::body())
            .color(p.text_muted),
        );
        Frame::new()
            .fill(p.sunk)
            .corner_radius(theme::radius::CONTROL)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.0;
                for (i, (title, text)) in super::offer::FACTS.iter().enumerate() {
                    if i > 0 {
                        let y = ui.cursor().top();
                        ui.painter()
                            .hline(ui.max_rect().x_range(), y, Stroke::new(1.0, p.border));
                    }
                    Frame::new()
                        .inner_margin(Margin::symmetric(16, 12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(
                                RichText::new(*title)
                                    .font(theme::text::small_strong())
                                    .color(p.text),
                            );
                            ui.label(
                                RichText::new(*text)
                                    .font(theme::text::small())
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
            if widgets::button_wide(ui, "Turn On AI Helper", Kind::Primary, true, width).clicked() {
                did.push(Did::TurnOn);
            }
        });
    });
}

fn checking(ui: &mut Ui) {
    widgets::waiting_state(ui, None, &["Looking for Claude Code…"]);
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
    Frame::new().inner_margin(Margin::same(24)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add_space((ui.available_height() / 2.0 - 110.0).max(0.0));
        ui.spacing_mut().item_spacing.y = 10.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
        widgets::icons::paint(ui.painter(), rect, icon, p.text_muted);
        ui.label(
            RichText::new(title)
                .font(theme::text::title())
                .color(p.text),
        );
        ui.label(
            RichText::new(line)
                .font(theme::text::body())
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
        "The AI helper runs on Claude Code",
        "Install it and sign in, then check again.",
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
        "Claude Code isn’t signed in",
        "Run this in Terminal to sign in, then check again.",
        |ui| {
            let width = ui.available_width();
            if widgets::command_box(ui, ai::detect::CLAUDE, width, true) {
                did.push(Did::CopySignIn);
            }
            ui.add_space(4.0);
            if widgets::button(ui, "Check Again", Kind::Primary, true).clicked() {
                did.push(Did::CheckAgain);
            }
        },
    );
}

fn failed(ui: &mut Ui, p: &Palette, why: &str, did: &mut Vec<Did>) {
    let line = format!("It didn’t say whether it’s signed in ({why}).");
    notice(
        ui,
        p,
        Icon::Sparkle,
        "Claude Code didn’t answer",
        &line,
        |ui| {
            if widgets::button(ui, "Check Again", Kind::Primary, true).clicked() {
                did.push(Did::CheckAgain);
            }
        },
    );
}

/// The chat: what was said, scrolling, over the question box.
fn ready(ui: &mut Ui, p: &Palette, settings: HelperSettings, chat: &mut Chat, did: &mut Vec<Did>) {
    egui::Panel::bottom("ai-helper-ask")
        .show_separator_line(false)
        .frame(Frame::new().inner_margin(Margin {
            left: 16,
            right: 16,
            top: 16,
            bottom: 10,
        }))
        .show(ui, |ui| ask(ui, p, settings, chat, did));
    let rect = ui.available_rect_before_wrap();
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, p.border),
    );
    egui::CentralPanel::default()
        .frame(Frame::new().inner_margin(Margin::same(16)))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .stick_to_bottom(true)
                // While it glides to a new question it wouldn't follow the answer.
                .animated(false)
                .show(ui, |ui| {
                    conversation(ui, p, chat, did);
                    if std::mem::take(&mut chat.asked) {
                        ui.scroll_to_cursor(Some(Align::Max));
                    }
                });
        });
}

fn conversation(ui: &mut Ui, p: &Palette, chat: &Chat, did: &mut Vec<Did>) {
    ui.spacing_mut().item_spacing.y = 12.0;
    if chat.entries.is_empty() {
        ui.label(
            RichText::new(EMPTY_CHAT)
                .font(theme::text::body())
                .color(p.text_muted),
        );
    }
    for (index, entry) in chat.entries.iter().enumerate() {
        match entry {
            Entry::Suggestion(card) => suggestion(ui, p, index, card, did),
            Entry::User(text, pointed) => {
                ui.with_layout(Layout::top_down(Align::Max), |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    sent_chips(ui, pointed);
                    if text.is_empty() {
                        return;
                    }
                    Frame::new()
                        .fill(p.sunk)
                        .corner_radius(theme::radius::PANEL)
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_max_width(ui.available_width() * 0.85);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(text).font(theme::text::body()).color(p.text),
                                )
                                // The bubble is on the right, its lines start at the left.
                                .halign(Align::Min)
                                .wrap(),
                            );
                        });
                });
            }
            Entry::Assistant(text) => {
                let is_link = |code: &str| chat.links.get(code).is_some();
                let font = theme::text::body();
                let clicked =
                    widgets::code_text_with_links(ui, text, font, is_link, "Open in the map");
                if let Some(id) = clicked.and_then(|code| chat.links.get(&code)) {
                    did.push(Did::Open(id));
                }
            }
            // One line for all it looked at in a row, at the first of them.
            Entry::Looked(_) if index > 0 && is_step(&chat.entries[index - 1]) => {}
            Entry::Looked(_) => {
                let steps = chat.steps_from(index);
                let working = chat.waiting && index + steps.len() == chat.entries.len();
                let summary = match steps.as_slice() {
                    [.., last] if working || steps.len() == 1 => (*last).to_owned(),
                    _ => format!("Looked at {} things", steps.len()),
                };
                let open = chat.opened.contains(&index);
                let clicked = ui
                    .scope(|ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        widgets::steps(ui, &summary, &steps, working, open)
                    })
                    .inner;
                if clicked {
                    did.push(Did::ToggleSteps(index));
                }
            }
            Entry::Notice(text) => {
                ui.add(
                    egui::Label::new(
                        RichText::new(text)
                            .font(theme::text::small())
                            .color(p.caution),
                    )
                    .wrap(),
                );
            }
        }
    }
    // The answer being written, or the spinner beside the last step, say it is at work.
    let shows_work = matches!(
        chat.entries.last(),
        Some(Entry::Assistant(_) | Entry::Looked(_))
    );
    let line = match chat.waits_for() {
        None if chat.waiting && !shows_work => Some("Thinking…"),
        line => line,
    };
    if let Some(line) = line {
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new().size(13.0).color(p.text_muted));
            let line = RichText::new(line).font(theme::text::small());
            ui.add(egui::Label::new(line.color(p.text_muted)).wrap());
        });
    }
}

fn is_step(entry: &Entry) -> bool {
    matches!(entry, Entry::Looked(_))
}

/// On a card with a goal: why the space isn't there at once.
const TRASH_NOTE: &str = "What goes to the Trash takes up space until you empty it.";

/// How far a card gets towards its goal: a line, a bar, and a word when even everything on
/// the card isn't enough.
fn goal(ui: &mut Ui, p: &Palette, progress: Progress, open: bool) {
    let Progress { goal, done, all } = progress;
    ui.spacing_mut().item_spacing.y = 6.0;
    let what = if open { "ticked" } else { "added" };
    let rest = match progress.left() {
        0 => "goal reached".to_owned(),
        left => format!("{} to go", format::bytes(left)),
    };
    let line = format!(
        "Goal: {} · {} {what} · {rest}",
        goal_text(goal),
        format::bytes(done)
    );
    let line = RichText::new(line).font(theme::text::small()).color(p.text);
    ui.add(egui::Label::new(line).wrap());
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover());
    let fraction = (done as f64 / goal as f64) as f32;
    widgets::paint_meter(ui.painter(), bar, fraction, p.sunk, p.accent);
    ui.add_space(4.0);
    if let Some(all) = all.filter(|all| *all < goal) {
        let short = format!(
            "Everything here adds up to {}, less than your goal.",
            format::bytes(all)
        );
        let short = RichText::new(short).font(theme::text::caption());
        ui.add(egui::Label::new(short.color(p.caution)).wrap());
    }
    ui.spacing_mut().item_spacing.y = 8.0;
}

/// A goal as the person said it: "20 GB", not "20.0 GB".
fn goal_text(goal: u64) -> String {
    let (value, unit) = format::split_bytes(goal);
    format!("{} {unit}", value.strip_suffix(".0").unwrap_or(&value))
}

/// A suggestion card: the items with a tick box, size and reason, and the button that
/// adds the ticked ones to Cleanup.
fn suggestion(ui: &mut Ui, p: &Palette, entry: usize, card: &Suggestion, did: &mut Vec<Did>) {
    // A new scan has none of them any more.
    if card.items.is_empty() {
        return;
    }
    let open = card.is_open();
    Frame::new()
        .fill(p.bg)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(theme::radius::PANEL)
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Suggested to clear")
                        .font(theme::bold(13.0))
                        .color(p.text),
                );
                if !open || card.items.len() < 2 {
                    return;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let any = card.items.iter().any(|item| item.ticked);
                    let label = if any { "Untick All" } else { "Tick All" };
                    if widgets::link(ui, label, 12.0).clicked() {
                        did.push(Did::TickAll(entry, !any));
                    }
                });
            });
            if let Some(progress) = card.progress() {
                goal(ui, p, progress, open);
            }
            // The rows are click targets, not text to select.
            ui.style_mut().interaction.selectable_labels = false;
            for (index, item) in card.items.iter().enumerate() {
                let tick = if item.ticked { Tick::On } else { Tick::Off };
                let row = ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let (boxed, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    widgets::paint_checkbox(ui.painter(), boxed, tick, p);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        // Lines as tall as their text, level with the tick box.
                        ui.spacing_mut().interact_size.y = 0.0;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&item.name)
                                    .font(theme::text::label())
                                    .color(p.text),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format::bytes(item.size))
                                        .font(theme::text::caption())
                                        .color(p.text_muted),
                                );
                            });
                        });
                        if !item.reason.is_empty() {
                            let font = theme::text::caption();
                            let reason = widgets::code_text(p, &item.reason, font, p.text_muted);
                            ui.add(egui::Label::new(reason).wrap());
                        }
                        if let Some(caution) = &item.caution {
                            let line = RichText::new(caution).font(theme::text::caption());
                            ui.add(egui::Label::new(line.color(p.caution)).wrap());
                        }
                    });
                });
                let response = ui.interact(
                    row.response.rect,
                    ui.scope_id().with(("suggested", entry, index)),
                    if open { Sense::click() } else { Sense::hover() },
                );
                response.widget_info(|| {
                    WidgetInfo::selected(Role::CheckBox, open, item.ticked, &item.name)
                });
                // Where it is: a name alone doesn't say which "Cache" this is.
                let response = response.on_hover_text(item.path.to_string_lossy());
                let response = if open {
                    response.on_hover_cursor(egui::CursorIcon::PointingHand)
                } else {
                    response
                };
                if response.clicked() {
                    did.push(Did::Tick(entry, index));
                }
            }
            let (count, size) = card.ticked();
            if card.goal.is_some() {
                let note = RichText::new(TRASH_NOTE).font(theme::text::caption());
                ui.add(egui::Label::new(note.color(p.text_muted)).wrap());
            }
            if let Stage::Added { added, asked, .. } = card.stage {
                let text = if added == asked {
                    "Added to Cleanup".to_owned()
                } else {
                    format!("Added {added} of {asked} to Cleanup")
                };
                ui.label(
                    RichText::new(text)
                        .font(theme::text::label())
                        .color(p.text_muted),
                );
            } else {
                // The top of a long card is out of sight while its last items are ticked.
                if let Some(progress) = card.progress() {
                    let line = match progress.left() {
                        0 => "Goal reached".to_owned(),
                        left => format!("{} to go", format::bytes(left)),
                    };
                    let line = RichText::new(line).font(theme::text::label());
                    ui.label(line.color(p.text));
                }
                let text = format!("Add {count} to Cleanup · {}", format::bytes(size));
                let width = ui.available_width();
                if widgets::button_wide(ui, &text, Kind::Primary, open && count > 0, width)
                    .clicked()
                {
                    did.push(Did::AddToCleanup(entry));
                }
            }
        });
}

/// The question box: what it points at, the question, "Add a file or folder" and Send.
/// Under it, what it sends and the model that answers.
fn ask(ui: &mut Ui, p: &Palette, settings: HelperSettings, chat: &mut Chat, did: &mut Vec<Did>) {
    ui.spacing_mut().item_spacing.y = 4.0;
    let can_send = chat.can_send();
    Frame::new()
        .stroke(Stroke::new(1.0, p.border_strong))
        .corner_radius(theme::radius::CONTROL)
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = vec2(6.0, 12.0);
            if chat.open.is_some() || !chat.chips.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    if let Some(open) = &chat.open
                        && question_chip(ui, open, "You have this open. ")
                    {
                        did.push(Did::LookAway);
                    }
                    for (index, reference) in chat.chips.iter().enumerate() {
                        if question_chip(ui, reference, "") {
                            did.push(Did::Unpoint(index));
                        }
                    }
                });
            }
            let hint = match (chat.chips.is_empty(), &chat.open) {
                (false, _) => "Ask about these, or just send…",
                (true, Some(_)) => "Ask about this, or anything else…",
                (true, None) => "Ask about this scan…",
            };
            let edit = egui::TextEdit::multiline(&mut chat.input)
                .hint_text(hint)
                .font(theme::text::body())
                .text_color(p.text)
                .frame(Frame::NONE)
                .margin(Margin::ZERO)
                .desired_rows(1)
                .desired_width(f32::INFINITY)
                .return_key(egui::KeyboardShortcut::new(
                    egui::Modifiers::SHIFT,
                    egui::Key::Enter,
                ));
            // One line is as tall as its text, not as a button.
            let response = ui
                .scope(|ui| {
                    ui.spacing_mut().interact_size.y = 0.0;
                    ui.add(edit)
                })
                .inner;
            let entered = response.has_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
            ui.horizontal(|ui| {
                let add = widgets::small_icon_button(ui, Icon::At, ADD_ITEM, 32.0);
                if add.clicked() {
                    did.push(Did::OpenPicker);
                }
                picker(p, &add, chat, did);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    // While an answer is written, Stop takes Send's place.
                    if chat.waiting {
                        let can_stop = !chat.is_stopping();
                        let stop =
                            widgets::primary_icon_button(ui, Icon::Stop, "Stop", can_stop, 32.0);
                        if stop.clicked() {
                            did.push(Did::Stop);
                        }
                        return;
                    }
                    let send =
                        widgets::primary_icon_button(ui, Icon::SortUp, "Send", can_send, 32.0);
                    if send.clicked() || (entered && can_send) {
                        did.push(Did::Send);
                    }
                });
            });
        });

    let sends = || {
        RichText::new(SENDS)
            .font(theme::text::caption())
            .color(p.text_faint)
    };
    let width = ui
        .painter()
        .layout_no_wrap(SENDS.to_owned(), theme::text::caption(), p.text_faint)
        .size()
        .x;
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    // The model's text, not its button, ends where the box does.
    let mut line = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(row.with_max_x(row.right() + widgets::MENU_BUTTON_INSET))
            .layout(Layout::right_to_left(Align::Center)),
    );
    model_menu(&mut line, settings, chat, did);
    // A narrow panel has no room for both on one line.
    if line.available_width() >= width {
        line.with_layout(Layout::left_to_right(Align::Center), |ui| ui.label(sends()));
    } else {
        ui.label(sends());
    }
}

/// The button that opens the picker.
pub(crate) const ADD_ITEM: &str = "Add a file or folder";

/// A chip on the question being typed, with its ×; `why` it is there starts its tooltip.
/// Returns whether the × was clicked.
fn question_chip(ui: &mut Ui, reference: &Reference, why: &str) -> bool {
    let size;
    let (detail, about) = match &reference.measure {
        Measure::Scan(bytes) => {
            size = format::bytes(*bytes);
            let about = format!("{why}{}", home_path(&reference.path));
            (widgets::ChipDetail::Text(&size), about)
        }
        Measure::Measuring(_) => {
            let about = format!(
                "Not in this scan: Dustpanda is measuring it (at most {} seconds). {}",
                MEASURE_LIMIT.as_secs(),
                home_path(&reference.path)
            );
            match reference.so_far() {
                Some(bytes) if bytes > 0 => {
                    size = format::bytes(bytes);
                    (widgets::ChipDetail::Working(&size), about)
                }
                _ => (widgets::ChipDetail::Busy, about),
            }
        }
        Measure::Measured(_, true) => {
            size = format!("{}+", format::bytes(reference.size().unwrap_or(0)));
            (
                widgets::ChipDetail::Text(&size),
                format!(
                    "Not in this scan: Dustpanda stopped measuring after {} seconds, so it \
                     holds at least this much. {}",
                    MEASURE_LIMIT.as_secs(),
                    home_path(&reference.path)
                ),
            )
        }
        Measure::Measured(_, false) => {
            size = reference.size().map(format::bytes).unwrap_or_default();
            (
                widgets::ChipDetail::Text(&size),
                format!(
                    "Not in this scan: Dustpanda measured it apart. {}",
                    home_path(&reference.path)
                ),
            )
        }
        Measure::Failed(why) => (
            widgets::ChipDetail::Text("Can’t read"),
            format!("Dustpanda couldn’t read it: {why}"),
        ),
    };
    widgets::chip(
        ui,
        kind_icon(reference.folder),
        &reference.name,
        detail,
        &about,
        Some(&format!("Remove {} from your question", reference.name)),
    )
}

/// What a question sent pointed at, over its bubble.
fn sent_chips(ui: &mut Ui, pointed: &[Pointed]) {
    if pointed.is_empty() {
        return;
    }
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), widgets::CHIP_HEIGHT),
        Layout::right_to_left(Align::Min).with_main_wrap(true),
        |ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for item in pointed.iter().rev() {
                widgets::chip(
                    ui,
                    kind_icon(item.folder),
                    &item.name,
                    widgets::ChipDetail::None,
                    "",
                    None,
                );
            }
        },
    );
}

fn kind_icon(folder: bool) -> Icon {
    if folder { Icon::Folder } else { Icon::File }
}

/// A path with home written as ~.
fn home_path(path: &std::path::Path) -> String {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    super::refs::place(path, home.as_deref())
}

/// The picker under "Add a file or folder": a search of the scan, then Finder for
/// anything else.
fn picker(p: &Palette, add: &egui::Response, chat: &mut Chat, did: &mut Vec<Did>) {
    let opened = add.clicked();
    let width = 316.0;
    menu::dropdown_with_input(add, egui::RectAlign::TOP_START, width, |ui| {
        let search = widgets::search_input(ui, &mut chat.picker.query, SEARCH, width);
        if opened {
            search.request_focus();
        }
        ui.add_space(4.0);
        let searching = !chat.picker.query.trim().is_empty();
        menu::heading(
            ui,
            if searching {
                "In this scan"
            } else {
                "Biggest in this scan"
            },
        );
        if chat.picker.found.is_empty() && searching {
            Frame::new()
                .inner_margin(Margin::symmetric(menu::ITEM_INSET as i8, 6))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Nothing in this scan has that in its name.")
                            .font(theme::text::small())
                            .color(p.text_muted),
                    );
                });
        }
        for found in &chat.picker.found {
            let size = format::bytes(found.size);
            let row = menu::Item::new(kind_icon(found.folder), &found.name)
                .detail(&found.place)
                .value(&size)
                .show(ui);
            if row.clicked() {
                did.push(Did::Point(found.path.clone()));
                ui.close();
            }
        }
        menu::separator(ui);
        menu::heading(ui, "Anywhere on this Mac");
        for (icon, label, folder) in [
            (Icon::File, "Choose a File…", false),
            (Icon::Folder, "Choose a Folder…", true),
        ] {
            if menu::Item::new(icon, label).show(ui).clicked() {
                ui.close();
                did.push(Did::Choose(folder));
            }
        }
    });
}

/// The picker's search field.
const SEARCH: &str = "Search this scan";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_goal_reads_as_the_person_said_it() {
        assert_eq!(super::goal_text(20_000_000_000), "20 GB");
        assert_eq!(super::goal_text(1_500_000_000), "1.5 GB");
    }

    #[test]
    fn the_width_leaves_room_for_the_screen() {
        assert_eq!(fit(500.0, 1400.0), 500.0);
        assert_eq!(fit(100.0, 1400.0), MIN_WIDTH);
        assert_eq!(fit(900.0, 1400.0), MAX_WIDTH);
        assert_eq!(fit(900.0, 1100.0), 500.0);
        // The smallest window still shows the header whole.
        assert_eq!(fit(900.0, 700.0), MIN_WIDTH);
        assert_eq!(fit(f32::NAN, 1400.0), WIDTH);
    }
}
