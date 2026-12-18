//! Removing items of the scan: to the Trash, or permanently.
//! Both refuse protected places, and the UI always asks the user to confirm first.

use crate::scan::tree::{NodeId, Tree};
use crate::system::platform;
use crate::system::protection::{self, Protection};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Removal {
    /// To the Trash, where it can be put back.
    Trash,
    /// Gone for good.
    Delete,
}

/// Why an item was not removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoveError {
    pub message: String,
    /// True when the item is fine to remove but could not go to the Trash (some external
    /// and network drives have none). Deleting it permanently may still work.
    pub trash_failed: bool,
}

impl RemoveError {
    /// The item may not be removed at all (protected, gone, mid-scan...).
    pub fn refused(message: impl Into<String>) -> Self {
        RemoveError {
            message: message.into(),
            trash_failed: false,
        }
    }
}

/// Moves an item to the Trash and removes it from the scan.
pub fn trash_node(tree: &mut Tree, id: NodeId) -> Result<(), String> {
    remove_node(tree, id, Removal::Trash).map_err(|e| e.message)
}

/// Deletes an item permanently (folders with everything inside) and removes it from the scan.
/// A symlink is removed itself; what it points to is never touched.
pub fn delete_node(tree: &mut Tree, id: NodeId) -> Result<(), String> {
    remove_node(tree, id, Removal::Delete).map_err(|e| e.message)
}

pub fn remove_node(tree: &mut Tree, id: NodeId, how: Removal) -> Result<(), RemoveError> {
    let path = removable_path(tree, id).map_err(RemoveError::refused)?;
    match how {
        Removal::Trash => platform::move_to_trash(&path).map_err(|e| RemoveError {
            message: format!("Could not move {} to the Trash: {e}", path.display()),
            trash_failed: true,
        })?,
        Removal::Delete => delete_path(&path).map_err(|e| {
            RemoveError::refused(format!("Could not delete {}: {e}", path.display()))
        })?,
    }
    tree.remove(id);
    Ok(())
}

/// The item's path, after checking it may be removed and is still there.
fn removable_path(tree: &Tree, id: NodeId) -> Result<PathBuf, String> {
    if !tree.contains(id) {
        return Err("That item is no longer part of the scan.".into());
    }
    if id == Tree::ROOT {
        return Err("The scanned folder itself can't be removed from here.".into());
    }
    let path = tree.path(id);
    // Something a probe reported (see `Session::start_scan_with_probe`) has no place on
    // disk; a relative path would point into whatever the current folder is.
    if !path.is_absolute() {
        return Err("That item is not a file, so it can't be removed from here.".into());
    }
    if let Protection::Blocked(reason) = protection::check_here(&path) {
        return Err(format!("{} can't be removed. {reason}", path.display()));
    }
    // It may have been moved or deleted since the scan.
    fs::symlink_metadata(&path).map_err(|_| format!("{} no longer exists.", path.display()))?;
    Ok(path)
}

fn delete_path(path: &Path) -> std::io::Result<()> {
    // `symlink_metadata` describes a symlink itself, so a link to a folder is removed as a file.
    if fs::symlink_metadata(path)?.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}
