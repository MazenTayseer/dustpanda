//! The first page: the places to scan, a button that just scans, and a box for a question
//! to the AI helper. The page stays while the scan runs: what is found takes the title's
//! place, a strip of colors the button's row, and nothing else moves.

use crate::ui::widgets::icons::Icon;
use crate::ui::widgets::places::{self, RecentRow};
use crate::ui::widgets::{
    self, ASK_BUTTON, AskBox, AskClick, Kind, PlaceButton, PlacePick, StripTiles, text_line,
};
use crate::ui::{Action, Places, RecentScan, file_name, format, theme};
use eframe::egui::{self, Rect, RichText, Sense, Ui, pos2, vec2};
use flows::helper::{self, Offer};
use kit::frame::Surface;
use std::path::{Path, PathBuf};
use sweep::scan::session::ScanStatus;

/// What the person chose and typed before the scan.
#[derive(Default)]
pub struct Start {
    /// The place to scan; the startup disk until one is chosen.
    pub picked: Option<PathBuf>,
    /// The question for the AI helper, empty for just a scan.
    pub question: String,
}

/// What the page shows.
pub struct Page<'a> {
    pub places: &'a Places,
    pub recent: &'a [RecentScan],
    /// Seconds since 1970.
    pub now: u64,
    pub offer: Offer,
    /// What the page is drawn on.
    pub surface: Surface,
    /// The scan that runs.
    pub scan: Option<&'a ScanStatus>,
    /// The question the AI helper gets once it is done.
    pub waiting: Option<&'a str>,
}

/// The question box's hint, before a scan and during one.
pub const HINT: &str = "Or ask Claude about it";
pub const HINT_SCANNING: &str = "Ask something while it scans";
/// Questions to start with.
const QUESTIONS: [&str; 3] = [
    "What’s safe to clear?",
    "Find big files I forgot about",
    "My disk is almost full",
];

/// The title's and the lede's lines.
const TITLE_HEIGHT: f32 = 48.0;
const LEDE_HEIGHT: f32 = 21.0;
/// What is under the box before the helper is on: as tall whether it holds the examples or
/// what a first question turns on, so typing moves nothing.
const FIRST_HEIGHT: f32 = 66.0;
/// What is under the box once it is on: the examples, or nothing.
const EXAMPLES_HEIGHT: f32 = 32.0;
/// Over the recent scans.
const RECENT_GAP: f32 = 48.0;

pub fn show(ui: &mut Ui, page: &Page, start: &mut Start, actions: &mut Vec<Action>) {
    let room = ui.available_size();
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            // Lower in a tall window, so the column doesn't hang from the top bar.
            let narrow = room.x < 700.0;
            let most = if narrow { 40.0 } else { 76.0 };
            ui.add_space((room.y - 640.0).clamp(36.0, most));
            places::column(ui, |ui, width| {
                ui.spacing_mut().item_spacing.y = 0.0;
                column(ui, page, start, width, actions);
            });
            ui.add_space(24.0);
        });
}

fn column(ui: &mut Ui, page: &Page, start: &mut Start, width: f32, actions: &mut Vec<Action>) {
    let list = places_to_scan(page, start.picked.as_deref());
    // A folder scanned from elsewhere (a recent scan) takes the last button's place while
    // its scan runs, as nothing can be chosen then: the page keeps its lines.
    let guest = page.scan.map(|scan| scan.path.as_path());
    let guest = guest.filter(|path| !list.iter().any(|place| place.path == *path));
    let guest = guest.map(|path| page.place(Icon::Folder, page.places.name_of(path), path));
    let chosen = match (page.scan, &guest) {
        (Some(_), Some(_)) => Some(list.len()),
        (Some(scan), None) => list.iter().position(|place| place.path == scan.path),
        (None, _) => chosen(start, &list),
    };
    let place = chosen.map(|i| list.get(i).or(guest.as_ref()).expect("one of them"));

    match page.scan {
        Some(scan) => {
            let name = place.map_or("", |place| &place.name);
            let found = format::bytes(scan.bytes);
            title(ui, &format!("{found} found in {name}"), width);
            counts(ui, scan, width);
        }
        None => {
            title(ui, &page.title(place), width);
            let lede = "Pick a place to look at. You choose what moves to the Trash.";
            let p = theme::palette(ui.ctx());
            let (rect, response) = ui.allocate_exact_size(vec2(width, LEDE_HEIGHT), Sense::hover());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, lede));
            let font = theme::text::lede();
            let line = text_line(ui.painter(), lede, font, p.text_muted, width);
            ui.painter().galley(rect.min, line, p.text_muted);
        }
    }
    ui.add_space(32.0);

    let shown = list.iter().chain(&guest).enumerate();
    let details: Vec<String> = shown
        .clone()
        .map(|(i, place)| place.detail(chosen == Some(i)))
        .collect();
    let buttons: Vec<PlaceButton> = shown
        .map(|(i, place)| PlaceButton {
            icon: place.icon,
            name: &place.name,
            detail: &details[i],
        })
        .collect();
    let another = PlaceButton {
        icon: Icon::Folder,
        name: "Another folder…",
        detail: "Or drop it here",
    };
    let another = guest.is_none().then_some(&another);
    let busy = page.scan.is_some();
    match widgets::place_picker(ui, &buttons, chosen, another, busy, width) {
        Some(PlacePick::Place(i)) => actions.push(Action::PickPlace(list[i].path.clone())),
        Some(PlacePick::Another) => actions.push(Action::ChooseFolder),
        None => {}
    }

    if let Some(place) = place {
        ui.add_space(12.0);
        scan_row(ui, page, place, start, width, actions);
        ask_part(ui, page, place, start, width, actions);
    }
    ui.add_space(RECENT_GAP);
    recent_part(ui, page, &list, start, width, actions);
    if page.offer.installed == Some(false) {
        setup_line(ui, width);
    }
}

fn title(ui: &mut Ui, words: &str, width: f32) {
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(width, TITLE_HEIGHT), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, words));
    // Large type reads better set a little closer.
    let format = egui::TextFormat {
        extra_letter_spacing: -1.0,
        ..egui::TextFormat::simple(theme::text::headline_large(), p.text)
    };
    let mut job = egui::text::LayoutJob::single_section(words.to_owned(), format);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    let line = ui.painter().layout_job(job);
    let cut = line.elided;
    let at = pos2(rect.left(), rect.center().y - line.size().y / 2.0);
    ui.painter().galley(at, line, p.text);
    if cut {
        response.on_hover_text(words);
    }
    ui.add_space(8.0);
}

/// "268,114 files  31,902 folders  6.4 s so far", in the lede's place.
fn counts(ui: &mut Ui, scan: &ScanStatus, width: f32) {
    let p = theme::palette(ui.ctx());
    let mut counts = vec![
        (format::count(scan.files), "files"),
        (format::count(scan.dirs), "folders"),
        (format!("{:.1} s", scan.elapsed.as_secs_f32()), "so far"),
    ];
    if scan.errors > 0 {
        counts.push((format::count(scan.errors), "couldn’t be read"));
    }
    let (rect, _) = ui.allocate_exact_size(vec2(width, LEDE_HEIGHT), Sense::hover());
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Min)),
    );
    row.spacing_mut().item_spacing.x = 0.0;
    for (value, what) in counts {
        let value = RichText::new(value).font(theme::text::lede_strong());
        row.label(value.color(p.text));
        row.add_space(4.0);
        let what = RichText::new(what).font(theme::text::lede());
        row.label(what.color(p.text_muted));
        row.add_space(20.0);
    }
}

/// The plain scan, on open ground so it doesn't read as a field: what it scans and its
/// button, or the strip of colors and Cancel while it runs.
fn scan_row(
    ui: &mut Ui,
    page: &Page,
    place: &Place,
    start: &Start,
    width: f32,
    actions: &mut Vec<Action>,
) {
    const GAP: f32 = 16.0;
    const STRIP: f32 = 28.0;
    let p = theme::palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(width, ASK_BUTTON.y), Sense::hover());
    let button = Rect::from_min_max(pos2(rect.right() - ASK_BUTTON.x, rect.top()), rect.max);
    let left = rect.with_max_x(button.left() - GAP);
    let asks = !start.question.trim().is_empty();
    if page.scan.is_some() {
        let strip = Rect::from_center_size(left.center(), vec2(left.width(), STRIP));
        let tiles = StripTiles {
            gap: if p.r_tile > 0 { 3.0 } else { 1.0 },
            radius: p.r_tile,
            // On a card of the panels' own color they would not show.
            rest: match page.surface {
                Surface::Panels => p.bg,
                Surface::Card => p.sunk,
            },
        };
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(strip));
        widgets::scan_strip(&mut child, strip.size(), &tiles);
    } else {
        let can_ask = page.has_box() && !page.offer.signed_out;
        let (what, aside) = match (can_ask, asks) {
            (false, _) => ("Scan", ""),
            (true, false) => ("Just scan", "No AI"),
            (true, true) => ("Just scan", "Without your question"),
        };
        let painter = ui.painter();
        let font = theme::text::body();
        let aside = text_line(painter, aside, font, p.text_muted, left.width());
        let words = format!("{what} {}", place.name);
        let room = left.width() - aside.size().x - 10.0;
        let words = text_line(painter, words, theme::text::section(), p.text, room);
        let y = left.center().y;
        let baseline = |galley: &egui::Galley| {
            let glyph = galley.rows.first().and_then(|row| row.glyphs.first());
            glyph.map_or(0.0, |glyph| glyph.pos.y)
        };
        let top = y - words.size().y / 2.0;
        let aside_at = pos2(
            left.left() + words.size().x + 10.0,
            top + baseline(&words) - baseline(&aside),
        );
        painter.galley(pos2(left.left(), top), words, p.text);
        painter.galley(aside_at, aside, p.text_muted);
    }
    let mut end = ui.new_child(egui::UiBuilder::new().max_rect(button));
    let (label, kind) = match page.scan {
        Some(_) => ("Cancel", Kind::Normal),
        None if asks && page.has_box() => ("Scan", Kind::Normal),
        None => ("Scan", Kind::Primary),
    };
    if widgets::button_min(&mut end, label, kind, true, ASK_BUTTON).clicked() {
        actions.push(match page.scan {
            Some(_) => Action::CancelScan,
            None => Action::Scan(place.path.clone()),
        });
    }
}

/// The question box and what is under it: examples, or what a first question turns on.
fn ask_part(
    ui: &mut Ui,
    page: &Page,
    place: &Place,
    start: &mut Start,
    width: f32,
    actions: &mut Vec<Action>,
) {
    let offer = page.offer;
    if !page.has_box() {
        return;
    }
    ui.add_space(16.0);
    // A question that waits stays in sight; the helper's panel asks to sign in after.
    if offer.signed_out && page.waiting.is_none() {
        helper::signed_out(ui, width);
        return;
    }
    let on = offer.turned_on || page.waiting.is_some();
    let ready = !start.question.trim().is_empty();
    let ask = AskBox {
        hint: if page.scan.is_some() {
            HINT_SCANNING
        } else {
            HINT
        },
        action: if ready && !on {
            "Turn On and Ask"
        } else {
            "Ask"
        },
        width,
        waits: page.waiting.is_some(),
    };
    let (long, short) = match (page.scan, page.waiting) {
        (_, Some(_)) if offer.signed_out => (
            "Claude Code isn’t signed in. You can sign in after the scan".to_string(),
            "Sign in after the scan",
        ),
        (_, Some(_)) => (
            "Claude answers this when the scan is done".into(),
            "Answers after the scan",
        ),
        (Some(_), None) => ("Answers after the scan".into(), "Answers after the scan"),
        (None, None) => (
            format!("Scans first, then answers. {}", helper::SENDS),
            "Scans first, then answers",
        ),
    };
    let mut foot = |ui: &mut Ui| {
        helper::model_menu(ui);
        let p = theme::palette(ui.ctx());
        let line = |words: &str, room| {
            let font = theme::text::small();
            text_line(ui.painter(), words, font, p.text_muted, room)
        };
        let room = ui.available_width();
        let whole = line(&long, f32::INFINITY);
        let line = if whole.size().x <= room {
            whole
        } else {
            line(short, room)
        };
        ui.add(egui::Label::new(line).selectable(false));
    };
    let mut waiting = page.waiting.map(str::to_owned);
    let text = waiting.as_mut().unwrap_or(&mut start.question);
    let foot: Option<&mut dyn FnMut(&mut Ui)> = if on { Some(&mut foot) } else { None };
    match widgets::ask_box(ui, text, &ask, foot) {
        Some(AskClick::Ask) => {
            let question = start.question.trim().to_owned();
            actions.push(if page.scan.is_some() {
                Action::AskAfterScan(question)
            } else {
                Action::ScanAndAsk(place.path.clone(), question)
            });
        }
        Some(AskClick::Remove) => actions.push(Action::RemoveQuestion),
        None => {}
    }

    // Drawn apart, so what it holds never moves what follows.
    let top = ui.cursor().min;
    let at = Rect::from_min_size(top, vec2(width, FIRST_HEIGHT));
    let mut under = ui.new_child(egui::UiBuilder::new().max_rect(at));
    under.spacing_mut().item_spacing.y = 0.0;
    under.add_space(12.0);
    if ready && !on {
        helper::terms(&mut under, width);
    } else if page.waiting.is_none() {
        examples(&mut under, start);
        if !on {
            under.add_space(8.0);
            let p = theme::palette(under.ctx());
            let note = format!(
                "Answers come from Claude Code on this Mac. {}",
                helper::SENDS
            );
            let note = RichText::new(note).font(theme::text::small());
            under.label(note.color(p.text_muted));
        }
    }
    let usual = if on { EXAMPLES_HEIGHT } else { FIRST_HEIGHT };
    // The words need more lines in a narrow window, and may use some of the gap after them.
    let used = under.min_rect().height() - RECENT_GAP / 2.0;
    ui.add_space(usual.max(used));
}

fn examples(ui: &mut Ui, start: &mut Start) {
    let p = theme::palette(ui.ctx());
    // As tall as the words, not as buttons.
    ui.spacing_mut().interact_size.y = 20.0;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(22.0, 6.0);
        let lead = RichText::new("Try").font(theme::text::body());
        ui.label(lead.color(p.text_muted));
        for question in QUESTIONS {
            if widgets::link_strong(ui, question).clicked() {
                start.question = question.into();
            }
        }
    });
}

/// The folders scanned before that have no button of their own.
fn recent_part(
    ui: &mut Ui,
    page: &Page,
    list: &[Place],
    start: &Start,
    width: f32,
    actions: &mut Vec<Action>,
) {
    let p = theme::palette(ui.ctx());
    let recent: Vec<&RecentScan> = page
        .recent
        .iter()
        .filter(|scan| !list.iter().any(|place| place.path == scan.path))
        .collect();
    if recent.is_empty() {
        return;
    }
    let row = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(vec2(width, 24.0), row, |ui| {
        ui.set_min_size(vec2(width, 24.0));
        let title = RichText::new("Recent").font(theme::text::section());
        ui.label(title.color(p.text));
    });
    ui.add_space(8.0);
    let rows: Vec<RecentRow> = recent
        .iter()
        .map(|scan| RecentRow {
            name: page.places.name_of(&scan.path),
            path: scan.path.display().to_string(),
            value: format::bytes(scan.total_size),
            when: page.ago(scan),
        })
        .collect();
    let clicked = ui.scope(|ui| {
        if page.scan.is_some() {
            ui.visuals_mut().disabled_alpha = 0.65;
            ui.disable();
        }
        let (x, y) = (ui.max_rect().x_range(), ui.cursor().top() - 0.5);
        ui.painter().hline(x, y, egui::Stroke::new(1.0, p.border));
        places::recent_rows(ui, &rows, 1.0, width)
    });
    if let Some(i) = clicked.inner {
        let path = recent[i].path.clone();
        let question = start.question.trim();
        actions.push(if question.is_empty() || !page.has_box() {
            Action::Scan(path)
        } else if page.offer.turned_on {
            Action::ScanAndAsk(path, question.into())
        } else {
            // A first question needs the button that says it turns the helper on.
            Action::PickPlace(path)
        });
    }
}

/// What Claude Code would add, for who doesn't have it.
fn setup_line(ui: &mut Ui, width: f32) {
    let p = theme::palette(ui.ctx());
    ui.add_space(14.0);
    ui.allocate_ui(vec2(width, 20.0), |ui| {
        ui.spacing_mut().interact_size.y = 20.0;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let line = "Have Claude Code? It can answer questions about a scan.";
            let line = RichText::new(line).font(theme::text::body());
            ui.label(line.color(p.text_muted));
            if widgets::link(ui, "Set It Up", 14.0).clicked() {
                let page = egui::OpenUrl::new_tab(helper::GET_CLAUDE_CODE);
                ui.ctx().open_url(page);
            }
        });
    });
}

/// One place to scan: a disk, the home folder, or a folder the person chose.
struct Place {
    icon: Icon,
    name: String,
    path: PathBuf,
    known: Known,
}

/// The figure that helps to choose a place.
enum Known {
    /// A disk, with what is free on it.
    Free(u64),
    /// A folder, with what its last scan found and when.
    Scanned(u64, String),
    Nothing,
}

impl Place {
    /// The line under its name. The title has a chosen folder's size.
    fn detail(&self, chosen: bool) -> String {
        match &self.known {
            Known::Free(bytes) => format!("{} free", format::bytes(*bytes)),
            Known::Scanned(_, when) if chosen => format!("Scanned {when}"),
            Known::Scanned(bytes, when) => format!("{}, {when}", format::bytes(*bytes)),
            Known::Nothing => "Not scanned yet".into(),
        }
    }
}

impl Page<'_> {
    /// Without Claude Code there is nobody to ask, so there is no question box.
    fn has_box(&self) -> bool {
        self.offer.installed != Some(false)
    }

    fn ago(&self, scan: &RecentScan) -> String {
        format::ago(self.now.saturating_sub(scan.scanned_at))
    }

    fn place(&self, icon: Icon, name: String, path: &Path) -> Place {
        let last = self.recent.iter().find(|scan| scan.path == path);
        let known = last.map_or(Known::Nothing, |scan| {
            Known::Scanned(scan.total_size, self.ago(scan))
        });
        Place {
            icon,
            name,
            path: path.into(),
            known,
        }
    }

    /// What is known of the chosen place: how full a disk is, how big a folder was.
    fn title(&self, place: Option<&Place>) -> String {
        let Some(place) = place else {
            return "What’s filling your disk?".into();
        };
        let mut volumes = self.places.volumes.iter();
        let volume = volumes.find(|v| Path::new(&v.mount_point) == place.path);
        match (volume, &place.known) {
            (Some(volume), _) if volume.total_bytes > 0 => {
                let used = volume.total_bytes.saturating_sub(volume.available_bytes);
                let share = used as f64 / volume.total_bytes as f64 * 100.0;
                format!("{} is {share:.0}% full", place.name)
            }
            (_, Known::Scanned(bytes, _)) => {
                format!("{} takes up {}", place.name, format::bytes(*bytes))
            }
            _ => format!("What’s filling {}?", place.name),
        }
    }
}

/// The startup disk, Home, the other disks, and the picked folder when it is none of them.
fn places_to_scan(page: &Page, picked: Option<&Path>) -> Vec<Place> {
    let volumes = page.places.volumes.iter();
    let mut list: Vec<Place> = volumes
        .map(|v| Place {
            icon: Icon::Disk,
            name: v.name.clone(),
            path: v.mount_point.clone().into(),
            known: Known::Free(v.available_bytes),
        })
        .collect();
    if let Some(home) = &page.places.home {
        let place = page.place(Icon::Home, "Home".into(), home);
        list.insert(1.min(list.len()), place);
    }
    if let Some(path) = picked
        && !list.iter().any(|place| place.path == path)
    {
        list.push(page.place(Icon::Folder, file_name(path), path));
    }
    list
}

/// Which of `list` is chosen: the picked one, or the first (the startup disk) until then.
fn chosen(start: &Start, list: &[Place]) -> Option<usize> {
    let picked = start.picked.as_deref();
    let at = list
        .iter()
        .position(|place| Some(place.path.as_path()) == picked);
    at.or((!list.is_empty()).then_some(0))
}
