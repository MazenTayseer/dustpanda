//! Disk Sweep: a disk usage analyzer.
//!
//! - `scan`   what is on disk: the scanner, the scan result, the background session
//! - `layout` treemap and sunburst geometry
//! - `system` the computer around the scan: disks, Trash, protected places
//! - `ui`     the egui interface

pub mod layout;
pub mod scan;
pub mod system;
pub mod ui;
