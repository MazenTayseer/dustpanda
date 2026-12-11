//! What the Cleaning Kits apps scan with. No UI.
//!
//! - `scan`   what is on disk: the scanner, the scan result, the background session
//! - `system` the computer around the scan: disks, the Trash, protected places
//! - `layout` treemap and sunburst geometry

pub mod layout;
pub mod scan;
pub mod system;
