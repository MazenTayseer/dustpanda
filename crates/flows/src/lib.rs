//! The parts every Cleaning Kits app shares between finding things and removing them,
//! drawn with the shared kit and working on a `sweep` scan:
//!
//! - `Collector`   the gathered items, waiting in the Trash bin
//! - `bar`         the cleanup bar's contents: the blue Trash bin, the total, Review
//! - `review`      the review before removing, and the "Delete permanently?" question
//! - `dialogs`     Settings (the theme), the Full Disk Access help, the plain dialog frame
//! - `scanning`    the screen shown while a new scan runs
//! - `toast`       a short message above the cleanup bar
//!
//! They don't change the app's state: they report what the person did as `Event`s,
//! which the app turns into its own actions.

mod bar;
mod collector;
pub mod dialogs;
mod review;
mod scanning;
mod toast;

pub use bar::bar;
pub use collector::Collector;
pub use review::{Review, review};
pub use scanning::scanning;
pub use toast::toast;

use egui::Color32;
use kit::theme::ThemeId;
use sweep::scan::NodeId;
use sweep::system::removal::Removal;

/// What the person did in a shared part.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Open the review for these items (the Trash bin's button).
    Review(Vec<NodeId>),
    /// Show this item (a chip in the Trash bin was clicked).
    Select(NodeId),
    /// Take this item out of the Trash bin.
    RemoveFromCleanup(NodeId),
    /// Remove these items, to the Trash or permanently (confirmed).
    Remove(Vec<NodeId>, Removal),
    /// Close the review without removing anything.
    CancelRemoval,
    SetTheme(ThemeId),
    ShowFullDiskAccess,
    OpenFullDiskAccessSettings,
    /// Close the open dialog.
    CloseDialog,
}

/// How the app marks an item in the shared parts.
pub trait Marks {
    /// The item's bin (0 to 7) and the color to fill its plate with, when it has one.
    fn plate(&self, id: NodeId) -> Option<(usize, Color32)>;
    /// A line about the item for the review, under its path (Dev Sweep: how it comes back).
    fn note(&self, _id: NodeId) -> Option<String> {
        None
    }
}
