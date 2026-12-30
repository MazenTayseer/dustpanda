//! One app's screen as a window holds it: the standalone app's own window, or the
//! Dustpanda hub, which holds Dustpanda Disk's, Dustpanda Dev's and Dustpanda Apps' screens and
//! gathers what is picked in all of them into one Cleanup basket.

use crate::{Collector, Event, Helper, Marks};
use egui::{Context, Ui};
use kit::frame::{self, Surface};
use kit::theme;
use kit::window_buttons::WindowButtons;
use sweep::scan::{NodeId, Tree};

/// What a screen has picked for Cleanup, with how the app names, sizes and colors it.
#[derive(Clone, Copy)]
pub struct Picks<'a> {
    pub tree: &'a Tree,
    pub marks: &'a dyn Marks,
    pub collector: &'a Collector,
    /// What the person has open: a folder (Dustpanda Disk), a project (Dev) or an app (Apps).
    /// None, or the scan's root, while all of the scan shows.
    pub open: Option<NodeId>,
}

/// A screen, drawn each frame in this order: `poll` (every screen the window holds),
/// `handle_input` (the one shown), then `toolbar`, the cleanup bar, `body` and
/// `overlays`, and last `apply_queued`, which carries out what the person did.
pub trait Screen {
    /// Picks up finished work (scans, searches, commands) and refreshes what it shows.
    fn poll(&mut self, ctx: &Context);
    /// The keyboard and dropped files.
    fn handle_input(&mut self, ctx: &Context);
    /// The top bar's contents, right of the window buttons, from back and forward to
    /// Settings. `helper` draws the AI helper's button: call it just left of Settings, so
    /// Settings stays last.
    fn toolbar(&mut self, ui: &mut Ui, helper: &mut dyn FnMut(&mut Ui));
    /// Whether there is anything to pick from, so a cleanup bar is worth showing.
    fn has_results(&self) -> bool;
    /// Whether a scan or a removal is under way, when the picks can't be removed yet.
    fn busy(&self) -> bool;
    /// Whether it takes a question for the AI helper now, before there are results
    /// (the first page): Claude Code is only looked for then.
    fn takes_questions(&self) -> bool {
        false
    }
    /// The screen's own cleanup bar (the standalone window's).
    fn cleanup_bar(&mut self, ui: &mut Ui);
    /// The content, as rounded panels or as panes in one card (with the screen's notices,
    /// errors and reminders, at its top: a standalone window shows them under its top bar).
    fn body(&mut self, ui: &mut Ui, surface: Surface);
    /// The screen's review, dialogs and toast.
    fn overlays(&mut self, ctx: &Context);
    /// Carries out what the person did while the frame was drawn.
    fn apply_queued(&mut self, ctx: &Context);
    /// Calls `f` with what is picked (None while there are no results).
    fn picks(&self, ctx: &Context, f: &mut dyn FnMut(Option<Picks<'_>>));
    /// Something done with this screen's picks outside it (in the hub's basket or its
    /// review): select one, take one out, or remove them the app's own way.
    fn handle(&mut self, event: Event);
}

/// One frame of a standalone app's window holding `screen` alone: the top bar (with the
/// window buttons and the AI helper's button), what sits under it (`under_top_bar`: Dustpanda
/// Disk's notices), the screen's own cleanup bar, the AI helper's panel while it is open,
/// and the content as rounded panels.
pub fn standalone<S: Screen>(
    ui: &mut Ui,
    screen: &mut S,
    helper: &mut Helper,
    buttons: Option<&WindowButtons>,
    under_top_bar: impl FnOnce(&mut S, &mut Ui),
) {
    let ctx = ui.ctx().clone();
    screen.poll(&ctx);
    screen.handle_input(&ctx);
    helper.poll_offer(&ctx, screen.takes_questions());
    let results = screen.has_results();
    // Under everything: it shows around a banner, which is narrower than the window.
    ui.painter()
        .rect_filled(ui.max_rect(), 0, theme::palette(&ctx).ground);
    frame::top_bar(ui, buttons, |ui, inset| {
        ui.add_space(inset);
        if results {
            screen.toolbar(ui, &mut |ui| helper.button(ui));
        } else {
            screen.toolbar(ui, &mut |_| {});
        }
    });
    under_top_bar(screen, ui);
    if results {
        frame::cleanup_bar(ui, |ui| screen.cleanup_bar(ui));
        let mut events = Vec::new();
        screen.picks(&ctx, &mut |picks| {
            events = helper.panel(ui, picks, Surface::Panels);
        });
        for event in events {
            screen.handle(event);
        }
    }
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::palette(&ctx).ground))
        .show(ui, |ui| screen.body(ui, Surface::Panels));
    screen.overlays(&ctx);
    screen.apply_queued(&ctx);
}
