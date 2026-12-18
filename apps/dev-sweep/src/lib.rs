//! Dev Sweep: finds the folders developer tools rebuild on their own (`node_modules`,
//! `target/`, `.venv`, …) and moves the ones you choose to the Trash.
//!
//! - `rules` what counts as junk: each rule, the project file that must sit beside it,
//!   and how the folder comes back
//! - `report` a scan's junk grouped into projects, with sizes and last-touched dates
//! - `tools` what Docker, Xcode's simulators and Ollama report, and how each is cleared
//! - `ui`    the egui interface, built on the shared Cleaning Kits kit (`kit`)
//!
//! Scanning and removal come from the shared `sweep` crate (crates/sweep).

pub mod report;
pub mod rules;
pub mod tools;
pub mod ui;
