# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

(A native desktop app in pure Rust with an egui interface. macOS is the primary target; Windows and Linux builds exist but are secondary.)

## Users

The author and other Mac users they share it with. People whose disk is filling up and who want to find out, quickly and safely, what is using the space and get rid of what they no longer need. Sessions are occasional and goal-driven: open the app, scan a disk or folder, hunt for the big offenders, clean up, close.

## Product Purpose

Tidybara Disk scans a folder or a whole disk and shows what takes up space, as a sortable folder tree beside a visual map of the same data. Success is the user finding the large, forgotten items within a minute of the scan finishing, and freeing space without fear of deleting something important.

## Positioning

Fast native scanning (a parallel Rust walker) with sizes that match `du` exactly: size on disk, hard links counted once, symlinks never followed, other volumes not entered, privacy-protected folders reported honestly instead of silently undercounted. Free and written from scratch, in the lineage of QDirStat, WinDirStat, DaisyDisk and SquirrelDisk.

## Operating Context

- Launched from Applications or the Dock; picks a disk, the home folder, a recent scan or any folder.
- Scans can take from a second to a few minutes; live counters show progress and can be cancelled.
- After a scan the user browses: drills into folders, compares sizes, reveals items in Finder, copies paths, rescans a folder after changing it, and moves items to the Trash.
- macOS Full Disk Access gates some folders; the app explains how to grant it.
- Light and dark appearance both matter (Light by default, switchable in Settings).

## Capabilities and Constraints

- One Rust program: scanning, the tree, treemap and sunburst layouts, file operations and the egui interface. Scans can hold millions of nodes, so views must stay virtualized / summarized.
- Actions: Reveal in Finder, Copy Path, Rescan folder, Add to Cleanup, Move to Trash, Delete Permanently (a second, confirmed choice in the review).
- Inspired by SquirrelDisk (no code copied): a sunburst view as an alternative to the treemap, a cleanup collector that gathers items and trashes them together with a running total, and protected locations that refuse to trash system folders, the home folder or whole disks.
- No network access, no accounts, no telemetry.

## Brand Commitments

- Name: Tidybara Disk. Existing app icon in `assets/icons/`.
- Voice: plain, friendly, exact. Short sentences, no jargon where a plain word works ("on disk", "unreadable folder").

## Evidence on Hand

No testimonials, benchmarks, or user counts exist; do not invent any.

## Product Principles

1. Truthful numbers first: every size shown must be the size on disk, and missing data is labeled, never hidden.
2. Safe by default: nothing is removed without a review; the Trash is the default, and permanent delete is always a second, confirmed choice.
3. Find the big thing fast: the biggest items should be obvious without reading.
4. Feels like a Mac app: native shortcuts, Finder vocabulary, light and dark.

## Accessibility & Inclusion

Keyboard navigation of the tree; file types never told apart by colour alone (labels and patterns back it up); respect reduced motion.
