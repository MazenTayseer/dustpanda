//! The apps' components, one file each: import them from here, and add new ones here.

mod breadcrumbs;
mod button;
mod checkbox;
mod chip;
mod command_box;
mod hatch;
pub mod icons;
mod legend;
mod link;
pub mod menu;
mod meter;
mod nav_tile;
mod pill;
pub mod places;
mod rows;
mod search_input;
mod segmented;
mod state;
mod steps;
mod toast;
mod total_tab;

pub use breadcrumbs::{breadcrumbs, path_parts};
pub use button::{
    Kind, MENU_BUTTON_INSET, Nav, button, button_sized, button_wide, hover_tint, icon_button,
    icon_button_sized, menu_button, nav_buttons, primary_icon_button, settings_button,
    small_icon_button, split_button, toggle_button,
};
pub use checkbox::{Tick, TickWords, paint_checkbox, paint_tick_badge, tick_box};
pub use chip::{CHIP_HEIGHT, ChipClick, ChipDetail, ChipWords, chip, color_chip};
pub use command_box::command_box;
pub use hatch::{paint_hatch, paint_hatch_swatch};
pub use legend::{LEGEND_HEIGHT, paint_legend, paint_swatch};
pub use link::link;
pub use meter::{paint_meter, paint_usage};
pub use nav_tile::nav_tile;
pub use pill::pill;
pub use rows::{COMMAND_CLICK, command_clicked, list_row, name_and_size};
pub use search_input::{SEARCH_HEIGHT, search_input};
pub use segmented::{segmented, segmented_small};
pub use state::{empty_state, waiting_state};
pub use steps::steps;
pub(crate) use toast::keep_toasts_above;
pub use toast::{ToastKind, keep_toasts_left_of, toast};
pub use total_tab::{TOTAL_TAB_HEIGHT, total_tab};

use egui::Color32;

/// One line of text, cut with "…" when it is wider than `max_width`.
pub fn text_line(
    painter: &egui::Painter,
    text: impl Into<String>,
    font: egui::FontId,
    color: Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width.max(1.0));
    painter.layout_job(job)
}
