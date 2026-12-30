//! Lists every folder the scan could not open, by who or what could open it.

use crate::ui::widgets::icons::{self, Icon};
use crate::ui::widgets::{self, Kind};
use crate::ui::{Action, format, theme};
use eframe::egui::{
    self, Align, Align2, Color32, Frame, Layout, Margin, RichText, Sense, Stroke, Ui, vec2,
};
use flows::dialogs::dialog;
use std::path::PathBuf;
use sweep::scan::Tree;
use sweep::system::locks::{Lock, Locks, Owner};
use sweep::system::platform;

/// How many folders of a kind are listed before "Show More".
const SHOWN: usize = 3;
const ROW_HEIGHT: f32 = 30.0;

/// The kinds of lock in the order they are listed: what the person can do something
/// about first. `None` is a folder closed for some other reason.
const KINDS: [Option<Lock>; 5] = [
    Some(Lock::NeedsAccess),
    Some(Lock::MayNeedAccess),
    Some(Lock::Administrator),
    Some(Lock::System),
    None,
];

/// The folders a scan could not open, read once when the list is opened.
pub struct Locked {
    groups: Vec<Group>,
    root: PathBuf,
}

struct Group {
    lock: Option<Lock>,
    /// Each folder's path, and whose it is or what it holds.
    folders: Vec<(String, String)>,
    /// Whether all of them are listed.
    open: bool,
}

impl Locked {
    pub fn of(tree: &Tree) -> Self {
        let locks = Locks::here();
        let ids = tree.unreadable();
        let groups = KINDS
            .into_iter()
            .map(|lock| {
                let mut folders: Vec<(String, String)> = ids
                    .iter()
                    .filter(|&&id| tree.node(id).flags.lock == lock)
                    .map(|&id| {
                        let path = tree.path(id);
                        let note = match lock {
                            Some(Lock::NeedsAccess) => {
                                locks.private_place(&path).unwrap_or_default().to_string()
                            }
                            Some(Lock::Administrator) => match platform::owner(&path) {
                                Some(Owner::Person(name)) => format!("Belongs to {name}"),
                                Some(Owner::System) => "Belongs to the system".into(),
                                _ => String::new(),
                            },
                            _ => String::new(),
                        };
                        (path.display().to_string(), note)
                    })
                    .collect();
                // Other people's folders before the system's many.
                folders.sort_by_cached_key(|(path, note)| {
                    (note == "Belongs to the system", path.to_lowercase())
                });
                Group {
                    lock,
                    folders,
                    open: false,
                }
            })
            .filter(|group| !group.folders.is_empty())
            .collect();
        Locked {
            groups,
            root: tree.root_path.clone(),
        }
    }

    fn count(&self) -> usize {
        self.groups.iter().map(|g| g.folders.len()).sum()
    }

    /// Whether the scan met a folder that Full Disk Access opens, or may open.
    fn waits_for_access(&self) -> bool {
        self.groups
            .iter()
            .any(|g| matches!(g.lock, Some(Lock::NeedsAccess | Lock::MayNeedAccess)))
    }
}

/// A kind of lock in words: its icon, its name and what it means.
fn words(lock: Option<Lock>) -> (Icon, &'static str, &'static str) {
    match lock {
        Some(Lock::NeedsAccess) => (
            Icon::Lock,
            "Needs Full Disk Access",
            "Private until you allow Dustpanda to read them.",
        ),
        Some(Lock::MayNeedAccess) => (
            Icon::Lock,
            "May open with Full Disk Access",
            "macOS doesn’t say which until access is on. Some stay locked.",
        ),
        Some(Lock::Administrator) => (
            Icon::Person,
            "Needs an administrator",
            "They belong to someone else on this Mac, or to the system.",
        ),
        Some(Lock::System) => (
            Icon::Shield,
            "Locked by macOS",
            "No app can open these, on any Mac. There is nothing to turn on.",
        ),
        None => (
            Icon::Folder,
            "Could not be read",
            "Often a folder’s own permissions. Finder’s Get Info shows them.",
        ),
    }
}

/// The list of locked folders. `access` is whether the app has Full Disk Access now, and
/// `hidden` whether the scan shows hidden space.
pub fn locked(
    ctx: &egui::Context,
    locked: &mut Locked,
    access: Option<bool>,
    hidden: bool,
    actions: &mut Vec<Action>,
) {
    let p = theme::palette(ctx);
    let mut close = false;
    let on = access == Some(true);
    let waits = locked.waits_for_access();
    let title = format::plural(locked.count() as u64, "locked folder");
    let root = locked.root.clone();
    let dismissed = dialog(
        ctx,
        "locked-folders",
        &title,
        |ui| {
            if on && !waits {
                access_is_on(ui);
            } else {
                let what = if hidden {
                    "Dustpanda skipped these, so what’s inside them counts as hidden space."
                } else {
                    "Dustpanda skipped these, so what’s inside them is not in the totals."
                };
                ui.label(RichText::new(what).color(p.text_muted));
            }
            let height = (ui.ctx().content_rect().height() - 230.0).max(160.0);
            egui::ScrollArea::vertical()
                .max_height(height)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 8.0;
                    let mut offered = false;
                    for (i, group) in locked.groups.iter_mut().enumerate() {
                        if i > 0 {
                            ui.add_space(6.0);
                        }
                        // One button for both kinds that access may open.
                        let opens =
                            matches!(group.lock, Some(Lock::NeedsAccess | Lock::MayNeedAccess));
                        let button = (opens && !offered).then(|| {
                            if on {
                                ("Scan Again", Action::Scan(root.clone()))
                            } else {
                                ("How to Allow Access", Action::ShowFullDiskAccess)
                            }
                        });
                        offered |= opens;
                        show_group(ui, group, button, actions);
                    }
                });
        },
        |ui| close = widgets::button_sized(ui, "Close", Kind::Primary, true, 34.0).clicked(),
    );
    if close || dismissed {
        actions.push(Action::CloseDialog);
    }
}

/// Said instead of a way to turn access on, once it is.
fn access_is_on(ui: &mut Ui) {
    let p = theme::palette(ui.ctx());
    Frame::new()
        .fill(p.sunk)
        .corner_radius(theme::radius::CONTROL)
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                icons::paint(ui.painter(), rect, Icon::Check, p.text);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(
                        RichText::new("Full Disk Access is on.").font(theme::text::small_strong()),
                    );
                    ui.label(
                        RichText::new("It opened everything it can. The folders below stay locked, which is normal.")
                            .font(theme::text::small())
                            .color(p.text_muted),
                    );
                });
            });
        });
}

fn show_group(
    ui: &mut Ui,
    group: &mut Group,
    button: Option<(&str, Action)>,
    actions: &mut Vec<Action>,
) {
    let p = theme::palette(ui.ctx());
    let (icon, name, why) = words(group.lock);
    let count = group.folders.len();
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some((label, action)) = button
                && widgets::button_sized(ui, label, Kind::Normal, true, 32.0).clicked()
            {
                actions.push(action);
            }
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                    let ink = if group.lock == Some(Lock::NeedsAccess) {
                        p.caution
                    } else {
                        p.text_muted
                    };
                    icons::paint(ui.painter(), rect, icon, ink);
                    ui.label(RichText::new(name).font(theme::text::strong()));
                    ui.label(
                        RichText::new(format::plural(count as u64, "folder"))
                            .font(theme::text::small())
                            .color(p.text_muted),
                    );
                });
                indented(ui, |ui| {
                    ui.label(
                        RichText::new(why)
                            .font(theme::text::small())
                            .color(p.text_muted),
                    );
                });
            });
        });
    });
    // Two rows never hide behind a "Show 1 More" as tall as the row itself.
    let all = group.open || count <= SHOWN + 1;
    let shown = if all { count } else { SHOWN };
    indented(ui, |ui| {
        Frame::new()
            .fill(p.sunk)
            .corner_radius(theme::radius::CONTROL)
            .inner_margin(Margin::symmetric(12, 2))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (i, (path, note)) in group.folders[..shown].iter().enumerate() {
                    folder_row(ui, path, note, i > 0);
                }
                if !all {
                    let (rect, _) = ui.allocate_exact_size(
                        vec2(ui.available_width(), ROW_HEIGHT),
                        Sense::hover(),
                    );
                    line_above(ui, rect);
                    let mut row = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(rect)
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    let more = format!("Show {} More", format::count((count - shown) as u64));
                    if widgets::link(&mut row, &more, 13.0).clicked() {
                        group.open = true;
                    }
                }
            });
    });
}

/// Lines `add` up with a group's name, past its icon.
fn indented(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let margin = Margin {
        left: 24,
        ..Margin::ZERO
    };
    Frame::new().inner_margin(margin).show(ui, add);
}

fn line_above(ui: &Ui, rect: egui::Rect) {
    let p = theme::palette(ui.ctx());
    ui.painter()
        .hline(rect.x_range(), rect.top(), Stroke::new(1.0, p.border));
}

/// A folder's path, cut to fit (whole when pointed at), and a note at the right.
fn folder_row(ui: &mut Ui, path: &str, note: &str, line: bool) {
    let p = theme::palette(ui.ctx());
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::hover());
    let said = if note.is_empty() {
        path.to_string()
    } else {
        format!("{path}, {note}")
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
    if line {
        line_above(ui, rect);
    }
    let font = theme::text::small();
    let noted = ui.painter().text(
        rect.right_center(),
        Align2::RIGHT_CENTER,
        note,
        font.clone(),
        p.text_muted,
    );
    let width = noted.left() - rect.left() - if note.is_empty() { 0.0 } else { 12.0 };
    let shown = widgets::text_line(ui.painter(), path, font, p.text, width);
    let cut = shown.elided;
    let at = rect.left_center() - vec2(0.0, shown.size().y / 2.0);
    ui.painter().galley(at, shown, Color32::PLACEHOLDER);
    if cut {
        response.on_hover_text(path);
    }
}
