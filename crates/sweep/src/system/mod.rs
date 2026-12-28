//! Everything that touches the computer outside the scan itself.
//!
//! - `platform`   the few things that differ between macOS, Windows and Linux
//! - `volumes`    lists mounted disks and measures what is in use on one
//! - `bulk`       lists a folder with one macOS call for many files
//! - `listing`    lists one folder and measures what is in it
//! - `locks`      tells why a folder could not be opened
//! - `protection` decides which places must never be removed
//! - `removal`    moves items to the Trash or deletes them permanently

#[cfg(target_os = "macos")]
pub(crate) mod bulk;
pub(crate) mod listing;
pub mod locks;
pub mod platform;
pub mod protection;
pub mod removal;
pub mod volumes;
