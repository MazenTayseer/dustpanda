//! Dustpanda Disk's own dialogs: what the hidden space is, and the folders it could not open.
//! Settings and the Full Disk Access help are shared and come from `flows::dialogs`.

mod hidden_space;
mod locked;

pub use hidden_space::hidden_space;
pub use locked::{Locked, locked};
