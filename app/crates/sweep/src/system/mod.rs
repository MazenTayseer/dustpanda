//! Everything that touches the computer outside the scan itself.
//!
//! - `platform`   the few things that differ between macOS, Windows and Linux
//! - `volumes`    lists mounted disks
//! - `protection` decides which places must never be removed
//! - `removal`    moves items to the Trash or deletes them permanently

pub mod platform;
pub mod protection;
pub mod removal;
pub mod volumes;
