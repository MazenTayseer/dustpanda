//! The shared look of the Tidybara apps, drawn with egui. See DESIGN.md at the
//! workspace root for the rules behind it.
//!
//! - `frame`          the shared window: slate top bar (with the window buttons), cleanup
//!   bar, rounded panels, banners
//! - `theme`          colors (Light and Dark), fonts and sizes; `theme::install` once at startup
//! - `widgets`        buttons (Back/Forward and Settings too), segmented controls, bin plates,
//!   the capacity gauge, meters, empty states, links and the line icons
//! - `format`         sizes, counts, percents and times as people read them
//! - `window_buttons` macOS: centers the window buttons in the app's top bar

pub mod format;
pub mod frame;
pub mod theme;
pub mod widgets;
pub mod window_buttons;
