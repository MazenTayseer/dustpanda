//! Dev Sweep: finds the folders developer tools rebuild on their own (`node_modules`,
//! `target/`, `.venv`, …) and moves the ones you choose to the Trash.
//!
//! - `ui`  the egui interface, built on the shared Cleaning Kits kit (`kit`)

pub mod ui;
