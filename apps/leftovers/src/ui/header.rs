//! The header over the map (the figure, a line about it, and the age legend), what shows
//! while the apps are looked through, and what shows when a list is empty.

use super::screen::{Action, Shown};
use crate::inventory::Tab;
use eframe::egui::{self, Align2, Rect, RichText, Sense, Ui, pos2, vec2};
use kit::format;
use kit::theme::{self, AGE_STEPS};
use kit::widgets;
use kit::widgets::icons::Icon;
use std::time::Instant;
use sweep::system::locks::Lock;

/// How tall the header is.
const HEADER_HEIGHT: f32 = 76.0;

/// "73.3 GB in 11 apps" with what it is made of under it, or the same for the app taken
/// apart; the age legend on the right.
pub fn header(ui: &mut Ui, shown: &Shown, actions: &mut Vec<Action>) {
    let p = shown.palette;
    let tree = &shown.inventory.tree;
    let (top, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), HEADER_HEIGHT), Sense::hover());

    let legend_width = (top.width() * 0.46).clamp(0.0, 430.0);
    if legend_width >= 320.0 {
        let legend = Rect::from_min_size(
            pos2(top.right() - legend_width, top.top() + 6.0),
            vec2(legend_width, widgets::LEGEND_HEIGHT),
        );
        let title = match shown.view.tab {
            Tab::Installed => p.age_legend.replace("untouched", "unopened"),
            Tab::Removed => p.age_legend.to_string(),
        };
        widgets::paint_legend(ui.painter(), legend, &title, &p.age, &AGE_STEPS, p);
    }

    let (figure, words, line) = match (shown.opened(), shown.view.tab) {
        (Some(entry), _) if shown.is_removed(entry) => (
            shown.size(entry),
            format!("left by {}", entry.name),
            format!(
                "{} · {}",
                format::plural(entry.pieces.len() as u64, "place"),
                shown.used_line(entry)
            ),
        ),
        (Some(entry), _) => {
            let bundle = entry.bundle().map_or(0, |b| tree.node(b).size);
            (
                shown.size(entry),
                format!("in {}", entry.name),
                format!(
                    "{} app, {} in your Library · {}",
                    format::bytes(bundle),
                    format::bytes(shown.size(entry).saturating_sub(bundle)),
                    shown.used_line(entry)
                ),
            )
        }
        (None, Tab::Installed) => {
            let apps = shown.inventory.list(Tab::Installed);
            let bundles: u64 = apps
                .iter()
                .filter_map(|e| e.bundle())
                .map(|b| tree.node(b).size)
                .sum();
            let library: u64 = apps.iter().map(|e| e.library_size(tree)).sum();
            (
                bundles + library,
                format!("in {}", format::plural(apps.len() as u64, "app")),
                format!(
                    "{} of apps, {} kept in your Library",
                    format::bytes(bundles),
                    format::bytes(library)
                ),
            )
        }
        (None, Tab::Removed) => {
            let apps = shown.inventory.list(Tab::Removed);
            (
                apps.iter().map(|e| e.size(tree)).sum(),
                match apps.len() {
                    1 => "left by 1 removed app".to_string(),
                    n => format!("left by {} removed apps", format::count(n as u64)),
                },
                "Files they left in your Library".to_string(),
            )
        }
    };
    let painter = ui.painter();
    let (value, unit) = format::split_bytes(figure);
    let big = painter.text(
        pos2(top.left(), top.top() + 2.0),
        Align2::LEFT_TOP,
        format!("{value} {unit}"),
        theme::heavy(34.0),
        p.text,
    );
    let words_right = top.right() - legend_width - 16.0;
    let words = widgets::text_line(
        painter,
        &words,
        theme::text::title(),
        p.text,
        (words_right - big.right() - 12.0).max(40.0),
    );
    let words_height = words.size().y;
    painter.galley(
        pos2(big.right() + 12.0, big.bottom() - words_height - 3.0),
        words,
        p.text,
    );
    let line = widgets::text_line(
        painter,
        &line,
        theme::text::small(),
        p.text_muted,
        (words_right - top.left()).max(80.0),
    );
    let line_rect = Rect::from_min_size(pos2(top.left() + 1.0, big.bottom() + 4.0), line.size());
    painter.galley(line_rect.min, line, p.text_muted);

    // Places macOS kept from being measured, as a link to how to allow them.
    let blocked = shown
        .inventory
        .installed
        .iter()
        .chain(&shown.inventory.removed)
        .flat_map(|e| &e.pieces)
        .filter(|piece| tree.node(piece.id).flags.lock == Some(Lock::NeedsAccess))
        .count() as u64;
    if blocked > 0 && shown.opened().is_none() && shown.full_disk_access == Some(false) {
        let text = format!("{} not fully measured", format::plural(blocked, "place"));
        let link = painter.layout_no_wrap(text.clone(), theme::text::small(), p.text);
        let at = pos2(line_rect.left(), line_rect.bottom() + 4.0);
        let link_rect = Rect::from_min_size(at, link.size());
        painter.galley(at, link, p.text);
        let response = ui
            .interact(link_rect, ui.scope_id().with("blocked"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("macOS keeps some places out until Dustpanda has Full Disk Access");
        painter.hline(
            link_rect.x_range(),
            link_rect.bottom() - 1.0,
            egui::Stroke::new(if response.hovered() { 1.5 } else { 1.0 }, p.text),
        );
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &text));
        if response.clicked() {
            actions.push(Action::ShowFullDiskAccess);
        }
    }
}

/// The map's place while the apps are looked through. Without Full Disk Access, macOS may
/// hold the search until its question about other apps' data is answered.
pub fn waiting(ui: &mut Ui, started: Option<Instant>, full_disk_access: Option<bool>) {
    let mut lines = vec!["Measuring each app and what it keeps in your Library."];
    if started.is_some_and(|t| t.elapsed().as_secs() >= 4) {
        lines.push("Large apps and libraries take a little longer.");
        if full_disk_access == Some(false) {
            lines.push("If macOS asks about data from other apps, choose Allow. The search waits for your answer.");
        }
    }
    widgets::waiting_state(ui, Some("Looking through your apps"), &lines);
}

/// The map's place when there is no home folder to look in, instead of waiting for ever.
pub fn no_home(ui: &mut Ui, actions: &mut Vec<Action>) {
    let text = "Dustpanda couldn’t find your home folder, so it can’t see what your apps keep there. Log out of your Mac and back in, then try again.";
    if widgets::empty_state(
        ui,
        Icon::Home,
        "Can’t look through your apps",
        text,
        Some("Try Again"),
    ) {
        actions.push(Action::Refresh);
    }
}

/// The app panel while the apps are looked through.
pub fn waiting_list(ui: &mut Ui) {
    let p = theme::palette(ui.ctx());
    ui.add_space(16.0);
    ui.horizontal(|ui| {
        ui.add_space(16.0);
        ui.label(RichText::new("Finding your apps…").color(p.text_muted));
    });
    ui.allocate_space(ui.available_size());
}

/// The map's place when the list shown has no apps.
pub fn nothing(ui: &mut Ui, shown: &Shown) {
    let searching = !shown.view.search.trim().is_empty();
    let (title, text) = match (searching, shown.view.tab) {
        (true, _) => (
            "No apps match".to_string(),
            format!("Nothing here is called “{}”.", shown.view.search.trim()),
        ),
        (false, Tab::Removed) => (
            "Nothing left behind".to_string(),
            "No app you removed left files in your Library. When you remove an app by dragging it to the Trash, what it kept shows up here.".to_string(),
        ),
        (false, Tab::Installed) => (
            "No apps found".to_string(),
            "Dustpanda looked in /Applications and in the Applications folder of your home folder.".to_string(),
        ),
    };
    // Only a clean Library is good news.
    let icon = match (searching, shown.view.tab) {
        (false, Tab::Removed) => Icon::Check,
        _ => Icon::Search,
    };
    widgets::empty_state(ui, icon, &title, &text, None);
}
