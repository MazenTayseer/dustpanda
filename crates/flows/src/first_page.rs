//! The first page of the apps that scan (Dustpanda Disk's and Dustpanda Dev's): the places
//! to scan, a button that just scans, and a box for a question to the AI helper. The page
//! stays while the scan runs: what it has read takes the title's place, a strip of colors
//! the button's row, and nothing else moves.

use crate::helper::{self, Offer};
use egui::{self, Rect, RichText, Sense, Ui, pos2, vec2};
use kit::frame::Surface;
use kit::widgets::icons::Icon;
use kit::widgets::places::{self, RecentRow};
use kit::widgets::{
    self, ASK_BUTTON, AskBox, AskClick, Kind, PlaceButton, PlacePick, StripTiles, text_line,
};
use kit::{format, theme};
use std::path::{Path, PathBuf};
use sweep::scan::session::ScanStatus;

/// What the person chose and typed, and the question that waits for the running scan.
#[derive(Default)]
pub struct Start {
    /// The place to scan; the first one until one is chosen.
    pub picked: Option<PathBuf>,
    /// The question for the AI helper, empty for just a scan.
    pub question: String,
    /// The question it gets once the running scan is done and shown.
    pub waiting: Option<String>,
}

impl Start {
    /// The question waits for the scan that runs, which the button said turns the helper on.
    pub fn ask_after_scan(&mut self, ctx: &egui::Context, question: String) {
        helper::switch(ctx, true);
        self.waiting = Some(question);
        self.question.clear();
    }

    /// Asks the question that waited about `app`'s scan. Call it once the results are on
    /// screen: in the hub the helper is about the section shown, which may have changed
    /// while the scan ran.
    pub fn ask_waiting(&mut self, ctx: &egui::Context, app: &'static str) {
        if let Some(question) = self.waiting.take() {
            helper::ask(ctx, app, question);
        }
    }
}

/// One place to scan: a disk, the home folder, or any other folder.
pub struct Place {
    pub icon: Icon,
    pub name: String,
    pub path: PathBuf,
    /// The page's title while it is chosen: what is known of it.
    pub title: String,
    /// The figure that helps to choose it, under its name.
    pub detail: String,
    /// The same while it is chosen, when the title already has the figure.
    pub chosen_detail: String,
}

/// A folder scanned before.
pub struct Recent {
    pub path: PathBuf,
    pub name: String,
    /// What its scan found.
    pub value: String,
    /// When that was ("3 days ago").
    pub when: String,
}

/// What an app's page says and shows.
pub struct Page<'a> {
    /// The places that always have a button; the first one is chosen at first.
    pub places: Vec<Place>,
    /// Any other folder as a place: one the person chose, or one that is being scanned.
    pub place_of: &'a dyn Fn(&Path) -> Place,
    pub recent: Vec<Recent>,
    /// The title without any place to choose.
    pub title: &'a str,
    /// What the app does, under the title.
    pub lede: &'a str,
    /// What has happened to what a running scan has read ("found", "checked").
    pub so_far: &'a str,
    /// Questions to start with.
    pub questions: [&'a str; 3],
    pub offer: Offer,
    /// What the page is drawn on.
    pub surface: Surface,
    /// The scan that runs.
    pub scan: Option<&'a ScanStatus>,
}

/// What the person did on the page.
#[derive(Clone, Debug, PartialEq)]
pub enum Click {
    /// Choose this place, for the buttons that scan.
    Pick(PathBuf),
    /// Open the panel to choose any other folder.
    ChooseFolder,
    Scan(PathBuf),
    /// Turn the AI helper on, scan this place, then ask the question.
    ScanAndAsk(PathBuf, String),
    /// Turn the AI helper on, and ask the question once the running scan is done.
    AskAfterScan(String),
    /// Don't ask the question that waits for the scan.
    RemoveQuestion,
    CancelScan,
}

/// The question box's hint, before a scan and during one.
pub const HINT: &str = "Or ask Claude about it";
pub const HINT_SCANNING: &str = "Ask something while it scans";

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

/// Draws the page, and returns what was clicked.
pub fn show(ui: &mut Ui, page: &Page, start: &mut Start) -> Option<Click> {
    // The scan was cancelled or failed, so its question is still open.
    if page.scan.is_none()
        && let Some(question) = start.waiting.take()
    {
        start.question = question;
    }
    let mut click = None;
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
                click = column(ui, page, start, width);
            });
            ui.add_space(24.0);
        });
    click
}

fn column(ui: &mut Ui, page: &Page, start: &mut Start, width: f32) -> Option<Click> {
    let mut click = None;
    let picked = start.picked.as_deref();
    let folder = picked.filter(|path| !page.places.iter().any(|place| place.path == *path));
    let folder = folder.map(page.place_of);
    let list: Vec<&Place> = page.places.iter().chain(&folder).collect();
    // A folder scanned from elsewhere (a recent scan) takes the last button's place while
    // its scan runs, as nothing can be chosen then: the page keeps its lines.
    let guest = page.scan.map(|scan| scan.path.as_path());
    let guest = guest.filter(|path| !list.iter().any(|place| place.path == *path));
    let guest = guest.map(page.place_of);
    let shown: Vec<&Place> = list.iter().copied().chain(&guest).collect();
    let target = page.scan.map(|scan| scan.path.as_path()).or(picked);
    let chosen = shown
        .iter()
        .position(|place| Some(place.path.as_path()) == target)
        .or((!shown.is_empty()).then_some(0));
    let place = chosen.map(|i| shown[i]);

    match page.scan {
        Some(scan) => {
            let name = place.map_or("", |place| place.name.as_str());
            let read = format::bytes(scan.bytes);
            title(ui, &format!("{read} {} in {name}", page.so_far), width);
            counts(ui, scan, width);
        }
        None => {
            title(ui, place.map_or(page.title, |place| &place.title), width);
            let lede = page.lede;
            let p = theme::palette(ui.ctx());
            let (rect, response) = ui.allocate_exact_size(vec2(width, LEDE_HEIGHT), Sense::hover());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, lede));
            let font = theme::text::lede();
            let line = text_line(ui.painter(), lede, font, p.text_muted, width);
            ui.painter().galley(rect.min, line, p.text_muted);
        }
    }
    ui.add_space(32.0);

    let buttons: Vec<PlaceButton> = shown
        .iter()
        .enumerate()
        .map(|(i, place)| PlaceButton {
            icon: place.icon,
            name: &place.name,
            detail: if chosen == Some(i) {
                &place.chosen_detail
            } else {
                &place.detail
            },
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
        Some(PlacePick::Place(i)) => click = Some(Click::Pick(shown[i].path.clone())),
        Some(PlacePick::Another) => click = Some(Click::ChooseFolder),
        None => {}
    }

    if let Some(place) = place {
        ui.add_space(12.0);
        click = click.or(scan_row(ui, page, place, start, width));
        click = click.or(ask_part(ui, page, place, start, width));
    }
    ui.add_space(RECENT_GAP);
    click = click.or(recent_part(ui, page, &list, start, width));
    if page.offer.installed == Some(false) {
        setup_line(ui, width);
    }
    click
}

fn title(ui: &mut Ui, words: &str, width: f32) {
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(width, TITLE_HEIGHT), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, words));
    // Large type reads better set a little closer.
    let format = egui::TextFormat {
        extra_letter_spacing: -1.0,
        ..egui::TextFormat::simple(theme::text::headline(), p.text)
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
fn scan_row(ui: &mut Ui, page: &Page, place: &Place, start: &Start, width: f32) -> Option<Click> {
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
            gap: 1.0,
            radius: theme::radius::TILE,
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
    let clicked = widgets::button_min(&mut end, label, kind, true, ASK_BUTTON).clicked();
    clicked.then(|| match page.scan {
        Some(_) => Click::CancelScan,
        None => Click::Scan(place.path.clone()),
    })
}

/// The question box and what is under it: examples, or what a first question turns on.
fn ask_part(
    ui: &mut Ui,
    page: &Page,
    place: &Place,
    start: &mut Start,
    width: f32,
) -> Option<Click> {
    let offer = page.offer;
    if !page.has_box() {
        return None;
    }
    ui.add_space(16.0);
    // A question that waits stays in sight; the helper's panel asks to sign in after.
    if offer.signed_out && start.waiting.is_none() {
        helper::signed_out(ui, width);
        return None;
    }
    let on = offer.turned_on || start.waiting.is_some();
    let ready = !start.question.trim().is_empty();
    let ask = AskBox {
        hint: if page.scan.is_some() {
            HINT_SCANNING
        } else {
            HINT
        },
        action: if ready && !on {
            "Turn On and Ask"
        } else if page.scan.is_some() {
            "Ask"
        } else {
            "Scan & Ask"
        },
        width,
        waits: start.waiting.is_some(),
    };
    let (long, short) = match (page.scan, &start.waiting) {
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
    let text = start.waiting.as_mut().unwrap_or(&mut start.question);
    let foot: Option<&mut dyn FnMut(&mut Ui)> = if on { Some(&mut foot) } else { None };
    let click = match widgets::ask_box(ui, text, &ask, foot) {
        Some(AskClick::Ask) => {
            let question = start.question.trim().to_owned();
            Some(if page.scan.is_some() {
                Click::AskAfterScan(question)
            } else {
                Click::ScanAndAsk(place.path.clone(), question)
            })
        }
        Some(AskClick::Remove) => Some(Click::RemoveQuestion),
        None => None,
    };

    // Drawn apart, so what it holds never moves what follows.
    let top = ui.cursor().min;
    let at = Rect::from_min_size(top, vec2(width, FIRST_HEIGHT));
    let mut under = ui.new_child(egui::UiBuilder::new().max_rect(at));
    under.spacing_mut().item_spacing.y = 0.0;
    under.add_space(12.0);
    if ready && !on {
        helper::terms(&mut under, width);
    } else if start.waiting.is_none() {
        examples(&mut under, page, start);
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
    click
}

fn examples(ui: &mut Ui, page: &Page, start: &mut Start) {
    let p = theme::palette(ui.ctx());
    // As tall as the words, not as buttons.
    ui.spacing_mut().interact_size.y = 20.0;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(22.0, 6.0);
        let lead = RichText::new("Try").font(theme::text::body());
        ui.label(lead.color(p.text_muted));
        for question in page.questions {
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
    list: &[&Place],
    start: &Start,
    width: f32,
) -> Option<Click> {
    let p = theme::palette(ui.ctx());
    let recent: Vec<&Recent> = page
        .recent
        .iter()
        .filter(|scan| !list.iter().any(|place| place.path == scan.path))
        .collect();
    if recent.is_empty() {
        return None;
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
            name: scan.name.clone(),
            path: scan.path.display().to_string(),
            value: scan.value.clone(),
            when: scan.when.clone(),
        })
        .collect();
    let clicked = ui.scope(|ui| {
        if page.scan.is_some() {
            ui.visuals_mut().disabled_alpha = 0.65;
            ui.disable();
        }
        let (x, y) = (ui.max_rect().x_range(), ui.cursor().top() - 0.5);
        ui.painter().hline(x, y, egui::Stroke::new(1.0, p.border));
        places::recent_rows(ui, &rows, width)
    });
    let path = recent[clicked.inner?].path.clone();
    let question = start.question.trim();
    Some(if question.is_empty() || !page.has_box() {
        Click::Scan(path)
    } else if page.offer.turned_on {
        Click::ScanAndAsk(path, question.into())
    } else {
        // A first question needs the button that says it turns the helper on.
        Click::Pick(path)
    })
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

impl Page<'_> {
    /// Without Claude Code there is nobody to ask, so there is no question box.
    fn has_box(&self) -> bool {
        self.offer.installed != Some(false)
    }
}
