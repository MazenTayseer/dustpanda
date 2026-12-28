//! The pieces of a selectable list: its rows and the name-and-size line
//! that heads the details of what is selected.

use crate::format;
use crate::theme::{self, space};
use egui::{self, Color32, Rect, Response, RichText, Sense, Ui, vec2};

/// A row `height` tall across the whole width, with its hover and selection fill;
/// clicking it selects. `label` names it for screen readers.
pub fn list_row(ui: &mut Ui, height: f32, selected: bool, label: &str) -> (Rect, Response) {
    let p = theme::palette(ui.ctx());
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::ListItem, true, selected, label));
    let fill = if selected {
        p.selection
    } else if response.contains_pointer() {
        // Also over what sits on the row and takes its own clicks (an arrow, a tick box).
        p.hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(
        rect.shrink2(vec2(space::ROW_INSET, 0.0)),
        theme::radius::CONTROL,
        fill,
    );
    (
        rect,
        response.on_hover_cursor(egui::CursorIcon::PointingHand),
    )
}

/// A bold name and its size on one line `width` wide: the size at the right, the name
/// cut to fit the rest.
pub fn name_and_size(ui: &mut Ui, name: String, size: u64, width: f32) {
    let p = theme::palette(ui.ctx());
    ui.scope(|ui| {
        // As tall as the text, not a button: the space around it is the caller's.
        ui.spacing_mut().interact_size.y = 0.0;
        ui.horizontal(|ui| {
            ui.set_width(width);
            let size_text = format::bytes(size);
            let size_width = ui
                .painter()
                .layout_no_wrap(size_text.clone(), theme::bold(16.0), p.text)
                .size()
                .x;
            ui.scope(|ui| {
                ui.set_max_width(width - size_width - 12.0);
                ui.add(egui::Label::new(RichText::new(&name).font(theme::bold(16.0))).truncate())
                    .on_hover_text(&name);
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(size_text).font(theme::bold(16.0)));
            });
        });
    });
}

/// Whether `response` was clicked with ⌘ held (Ctrl elsewhere): the shortcut that puts an
/// item in Cleanup, or takes it back out. Check it before a plain click.
pub fn command_clicked(response: &Response) -> bool {
    response.clicked() && response.ctx.input(|i| i.modifiers.command)
}

/// How `command_clicked` is written beside the menu item that does the same.
pub const COMMAND_CLICK: &str = if cfg!(target_os = "macos") {
    "⌘ click"
} else {
    "Ctrl click"
};
