//! The parts every Tidybara app shares between finding things and removing them,
//! drawn with the shared kit and working on a `sweep` scan:
//!
//! - `browser`     the welcome screens' folder panel: disks and home as a tree
//! - `Collector`   the gathered items, waiting in the Trash bin
//! - `bar`         the cleanup bar's contents: the gathered items as chips, the total, Review
//!   (and `basket`, the hub's bar for several apps' items)
//! - `review`      the review before removing, and the "Delete permanently?" question
//! - `Screen`      one app's screen as a window holds it (the standalone app, or the hub),
//!   and `standalone`, one frame of the standalone app's window
//! - `dialogs`     Settings (the theme), the Full Disk Access help, the plain dialog frame
//! - `scanning`    the screen shown while a new scan runs
//! - `toast`       a short message above the cleanup bar (`progress`: one with a spinner)
//! - `helper`      the AI helper's panel, on the person's own Claude Code
//!
//! They don't change the app's state: they report what the person did as `Event`s,
//! which the app turns into its own actions.

mod bar;
mod browser;
mod collector;
pub mod dialogs;
pub mod helper;
mod review;
mod scanning;
mod screen;
mod toast;

/// Runs the AI helper's tools when the app was started as their server, and returns the
/// exit code; None when it wasn't. Every app's `main` calls it first.
pub use ai::mcp::run_from_args as run_helper_tools;
pub use bar::{bar, basket};
pub use browser::{Browser, Pick, Root, folders};
pub use collector::Collector;
pub use helper::{Helper, HelperSettings, paint_suggested, paint_suggested_mark, rect_points};
pub use review::{Part, Review, review, review_parts};
pub use scanning::scanning;
pub use screen::{Picks, Screen, standalone};
pub use toast::{Toast, progress, removal_message, toast};

use egui::Color32;
use kit::theme::ThemeId;
use sweep::scan::{NodeId, Tree};
use sweep::system::removal::Removal;

/// What the person did in a shared part.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Open the review for these items (the cleanup bar's button).
    Review(Vec<NodeId>),
    /// Show this item (a chip on the cleanup bar was clicked).
    Select(NodeId),
    /// Take this item out of Cleanup.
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
    /// Put these items in Cleanup (the AI helper's suggestions the person added).
    AddToCleanup(Vec<NodeId>),
    /// The AI helper suggests these items: mark them until they are added or the chat is
    /// cleared (empty: none).
    Suggest(Vec<NodeId>),
}

/// How the app marks an item in the shared parts.
pub trait Marks {
    /// The item's color in the app's charts (its size or age step), when it has one.
    fn color(&self, id: NodeId) -> Option<Color32>;
    /// A line about the item for the review, under its path (Tidybara Dev: how it comes back).
    fn note(&self, _id: NodeId) -> Option<String> {
        None
    }
    /// What the AI helper offers for Cleanup when it suggests the item: the item itself,
    /// what stands for it (Tidybara Apps: a file an app keeps offers the app), or None when
    /// it can't be offered (Tidybara Dev: anything but a junk folder that isn't kept).
    fn suggest_as(&self, id: NodeId) -> Option<NodeId> {
        Some(id)
    }
    /// The item's name in the bar and the review, when its own name says too little
    /// (Tidybara Dev: "raycaster/target" instead of "target").
    fn name(&self, _id: NodeId) -> Option<String> {
        None
    }
    /// The item's size, when it stands for more than itself (Tidybara Apps: an app with
    /// everything it keeps).
    fn size(&self, _id: NodeId) -> Option<u64> {
        None
    }
    /// The line under the item's name in the review, instead of its path.
    fn place(&self, _id: NodeId) -> Option<String> {
        None
    }
    /// A warning about the item for the review (Tidybara Apps: "asks for your password").
    fn caution(&self, _id: NodeId) -> Option<String> {
        None
    }
    /// The review's title and the sentence under it, instead of the general ones.
    fn review_heading(&self, _ids: &[NodeId]) -> Option<(String, String)> {
        None
    }
    /// What the review's total covers ("in 3 apps, 12 places"), instead of "in 3 items".
    fn review_count(&self, _ids: &[NodeId]) -> Option<String> {
        None
    }
    /// What removing these items does, when it isn't only moving them to the Trash: the
    /// cleanup bar's button and the review's (Tidybara Dev: "Review & Clear…", "Clear").
    fn remove_labels(&self, _ids: &[NodeId]) -> Option<(String, String)> {
        None
    }
}

/// The item's size as the app wants it counted.
pub(crate) fn size_of(marks: &dyn Marks, tree: &Tree, id: NodeId) -> u64 {
    marks.size(id).unwrap_or_else(|| tree.node(id).size)
}

/// The item's name as the app wants it shown.
pub(crate) fn name_of(marks: &dyn Marks, tree: &Tree, id: NodeId) -> String {
    marks.name(id).unwrap_or_else(|| tree.name(id))
}
