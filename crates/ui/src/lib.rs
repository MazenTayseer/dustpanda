//! The shared look of the Dustpanda apps, drawn with egui. See DESIGN.md at the
//! workspace root for the rules behind it.
//!
//! - `frame`          the shared window: slate top bar (with the window buttons), cleanup
//!   bar, rounded panels, banners
//! - `theme`          colors (Light and Dark), fonts and sizes; `theme::install` once at startup
//! - `widgets`        buttons (Back/Forward and Settings too), segmented controls, bin plates,
//!   the capacity gauge, meters, empty states, links and the line icons
//! - `a11y`           what a screen reader hears for charts and messages
//! - `shortcuts`      the keys every app shares, and the macOS menus that list them
//! - `motion`         whether to move things (macOS's Reduce Motion)
//! - `format`         sizes, counts, percents and times as people read them
//! - `window_buttons` macOS: centers the window buttons in the app's top bar
//! - `window_colors`  macOS: keeps colors the same on every screen

pub mod a11y;
mod focus;
pub mod format;
pub mod frame;
pub mod motion;
pub mod shortcuts;
pub mod theme;
pub mod widgets;
pub mod window_buttons;
pub mod window_colors;
