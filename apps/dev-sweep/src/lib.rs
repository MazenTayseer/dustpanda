//! Dev Sweep: finds the folders developer tools rebuild on their own (`node_modules`,
//! `target/`, `.venv`, …) and moves the ones you choose to the Trash.
//!
//! - `rules` what counts as junk: each rule, the project file that must sit beside it,
//!   and how the folder comes back
//! - `ui`    the egui interface, built on the shared Cleaning Kits kit (`kit`)
//!
//! Scanning uses Disk Sweep's scanner (`disksweep::scan`) until it moves to a shared crate.

pub mod rules;
pub mod ui;
