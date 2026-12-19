//! Cleaning Kits (a working name): Disk Sweep, Dev Sweep and Leftovers in one window.
//! Each app's screen comes from its own crate, drawn as panes in one card; a rail on the
//! left switches between them, and what is picked in any of them waits in one Cleanup
//! basket along the bottom.
//!
//! - `ui` the window: the rail, the card, the basket and its review

pub mod ui;
