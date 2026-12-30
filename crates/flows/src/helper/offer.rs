//! The helper outside its panel: what a screen can offer before a scan, the question it
//! passes on, and the switch in Settings. Screens don't hold the helper (the window does),
//! so these go through the context.

use super::{Effort, Model, panel};
use ai::model::Models;
use egui::{Context, Id, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use kit::theme;
use kit::widgets::icons::{self, Icon};
use kit::widgets::{self, Kind};

/// What the helper is and never does, said before it is turned on.
pub(super) const FACTS: [(&str, &str); 3] = [
    (
        "What it sends",
        "Names, paths, sizes and dates from this scan and of anything you point at, what is \
         in Cleanup, Dustpanda’s notes, and your free disk space.",
    ),
    (
        "What it never does",
        "Open your files, or delete anything itself.",
    ),
    ("Runs on", "Claude Code on this Mac, with your own sign-in."),
];

/// The same in few words, beside the button that turns it on.
const SHORT_FACTS: [(&str, &str); 3] = [
    ("What it sends", "Names, paths, sizes and dates."),
    ("What it never does", "Open or delete your files."),
    ("What it runs on", "Claude Code, your own sign-in."),
];

/// What the helper can do for a screen now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Offer {
    /// Whether Claude Code is on this computer; None until that is known.
    pub installed: Option<bool>,
    /// The person turned the helper on.
    pub turned_on: bool,
    /// Claude Code is on this computer but not signed in: only known once turned on.
    pub signed_out: bool,
    /// The model and effort it answers with.
    pub model: Model,
    pub effort: Effort,
}

/// Something a screen asks of the helper from outside its panel.
#[derive(Clone, Copy)]
pub(super) enum Request {
    /// Look for Claude Code again.
    CheckAgain,
    Use(Model, Effort),
}

fn request_id() -> Id {
    Id::unique("dustpanda-ai-helper-request")
}

fn request(ctx: &Context, request: Request) {
    ctx.data_mut(|data| data.insert_temp(request_id(), Some(request)));
    ctx.request_repaint();
}

pub(super) fn take_request(ctx: &Context) -> Option<Request> {
    ctx.data_mut(|data| data.remove_temp(request_id()))
        .flatten()
}

fn offer_id() -> Id {
    Id::unique("dustpanda-ai-helper-offer")
}

fn models_id() -> Id {
    Id::unique("dustpanda-ai-helper-models")
}

fn question_id() -> Id {
    Id::unique("dustpanda-ai-helper-question")
}

fn switch_id() -> Id {
    Id::unique("dustpanda-ai-helper-switch")
}

/// What the helper can do, as of this frame.
pub fn offer(ctx: &Context) -> Offer {
    ctx.data(|data| data.get_temp(offer_id()))
        .unwrap_or_default()
}

/// `models` is what each model stands for, for `model_menu`.
pub(super) fn set(ctx: &Context, offer: Offer, models: &Models) {
    ctx.data_mut(|data| {
        data.insert_temp(offer_id(), offer);
        data.insert_temp(models_id(), models.clone());
    });
}

/// A question from outside the panel, and the app whose scan it is about: in the hub
/// another section may be shown by the time it can be sent.
#[derive(Clone, Default)]
pub(super) struct Question {
    pub app: &'static str,
    pub text: String,
}

/// Asks the helper about `app`'s scan (the name `Helper::set_app` got): its panel opens
/// with the question. The helper has to be on (`switch`): otherwise it is dropped.
pub fn ask(ctx: &Context, app: &'static str, text: String) {
    let question = Question { app, text };
    ctx.data_mut(|data| data.insert_temp(question_id(), question));
    ctx.request_repaint();
}

pub(super) fn take_question(ctx: &Context) -> Option<Question> {
    ctx.data_mut(|data| data.remove_temp(question_id()))
}

/// Turns the helper on, from a button that says so (`terms`), or off, which forgets its
/// chat and any question that waits.
pub fn switch(ctx: &Context, on: bool) {
    ctx.data_mut(|data| data.insert_temp(switch_id(), Some(on)));
    ctx.request_repaint();
}

pub(super) fn take_switch(ctx: &Context) -> Option<bool> {
    ctx.data_mut(|data| data.remove_temp(switch_id())).flatten()
}

/// What a question runs on, with the menu that changes the model and effort. Its words
/// start where the `ui` does, and its highlight reaches out around them.
pub fn model_menu(ui: &mut Ui) {
    let Offer { model, effort, .. } = offer(ui.ctx());
    let models = ui.data(|data| data.get_temp::<Models>(models_id()));
    let models = models.unwrap_or_default();
    let (name, how) = (models.name(model), effort.name());
    let label = format!("Model: {name}, effort: {how}");
    ui.add_space(-widgets::MENU_BUTTON_INSET);
    let detail = match (model, models.version(model)) {
        (Model::Default, None) => how.to_owned(),
        _ => format!("{name} {how}"),
    };
    let button = widgets::menu_button_up_to(ui, "Claude Code", &detail, &label, 140.0);
    ui.add_space(-widgets::MENU_BUTTON_INSET);
    let align = egui::RectAlign::BOTTOM_START;
    if let Some((model, effort)) = panel::model_choices(&button, align, &models, model, effort) {
        request(ui.ctx(), Request::Use(model, effort));
    }
}

/// In a question box's place while Claude Code is signed out: how to sign in, with the
/// command to copy, and a button that looks again.
pub fn signed_out(ui: &mut Ui, width: f32) {
    const INSET: f32 = 16.0;
    const ICON: f32 = 20.0;
    const BUTTONS: f32 = 252.0;
    let p = theme::palette_in(ui);
    let left = INSET + ICON + 14.0;
    let title = "Claude Code isn’t signed in";
    let painter = ui.painter();
    let title = widgets::text_line(
        painter,
        title,
        theme::text::lede_strong(),
        p.text,
        width - left - INSET,
    );
    let mut how = egui::text::LayoutJob::default();
    let command = ai::detect::CLAUDE;
    for (words, font, ink) in [
        ("Run ", theme::text::body(), p.text_muted),
        (command, theme::text::code(), p.text),
        (
            " in Terminal to sign in, then ask questions.",
            theme::text::body(),
            p.text_muted,
        ),
    ] {
        how.append(words, 0.0, egui::TextFormat::simple(font, ink));
    }
    how.wrap.max_width = width - left - BUTTONS - INSET;
    let how = painter.layout_job(how);
    let words = title.size().y + 2.0 + how.size().y;
    let (rect, response) = ui.allocate_exact_size(vec2(width, words + 30.0), Sense::hover());
    response.widget_info(|| {
        let label = format!("{}. {}", title.text(), how.text());
        egui::WidgetInfo::labeled(egui::Role::Label, true, label)
    });
    let edge = Stroke::new(1.0, p.border_strong);
    let painter = ui.painter();
    painter.rect(rect, theme::radius::PANEL, p.bg, edge, StrokeKind::Inside);
    let y = rect.center().y;
    let icon = Rect::from_center_size(pos2(rect.left() + INSET + ICON / 2.0, y), Vec2::splat(ICON));
    icons::paint(painter, icon, Icon::Lock, p.text);
    let top = pos2(rect.left() + left, y - words / 2.0);
    let under = top + vec2(0.0, title.size().y + 2.0);
    painter.galley(top, title, p.text);
    painter.galley(under, how, p.text_muted);

    let mut end = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(10.0, 0.0)))
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    end.spacing_mut().item_spacing.x = 12.0;
    if widgets::button(&mut end, "Check Again", Kind::Normal, true).clicked() {
        request(end.ctx(), Request::CheckAgain);
    }
    if widgets::button(&mut end, "Copy Command", Kind::Normal, true).clicked() {
        end.ctx().copy_text(command.to_string());
    }
}

/// What turning the helper on means, side by side in `width`: shown with the button that
/// asks the first question.
pub fn terms(ui: &mut Ui, width: f32) {
    let p = theme::palette_in(ui);
    const GAP: f32 = 16.0;
    ui.label(
        RichText::new("This turns on the AI helper. You’re only asked this once.")
            .font(theme::text::lede_strong())
            .color(p.text),
    );
    ui.add_space(8.0);
    let column = (width - 2.0 * 2.0 * GAP) / 3.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let mut lines = Vec::new();
        let mut bottom = ui.cursor().top();
        for (i, (title, text)) in SHORT_FACTS.iter().enumerate() {
            if i > 0 {
                lines.push(ui.cursor().left() + GAP);
                ui.add_space(2.0 * GAP);
            }
            let fact = ui.allocate_ui(vec2(column, 0.0), |ui| {
                ui.vertical(|ui| {
                    ui.set_width(column);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let title = RichText::new(*title).font(theme::text::strong());
                    ui.label(title.color(p.text));
                    let text = RichText::new(*text).font(theme::text::body());
                    ui.label(text.color(p.text_muted));
                });
            });
            bottom = bottom.max(fact.response.rect.bottom());
        }
        let y = egui::Rangef::new(ui.min_rect().top(), bottom);
        for x in lines {
            ui.painter().vline(x, y, Stroke::new(1.0, p.border));
        }
    });
}
