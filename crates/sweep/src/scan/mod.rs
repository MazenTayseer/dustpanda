//! What is on disk: walking folders, the scan result, and the scan running in the background.
//!
//! - `scanner`    walks folders in parallel and measures sizes
//! - `tree`       stores the scan result compactly and answers questions about it
//! - `session`    the current scan result and the scan running in the background
//! - `file_types` sorts files into types (image, video, ...) by extension

pub mod file_types;
pub mod scanner;
pub mod session;
pub mod tree;

pub use file_types::FileType;
pub use session::{RemovalStatus, Removed, ScanStatus, Session, Summary};
pub use tree::{Flags, HIDDEN_SPACE, HiddenSpace, NodeId, NodeKind, SortBy, Tree, TypeTotal};
