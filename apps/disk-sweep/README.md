# Disk Sweep

A fast disk usage analyzer: scan a folder or a whole disk and see what takes up
space, as a sortable folder tree next to a treemap or a sunburst. Gather what
you no longer need in the Cleanup bar and move it to the Trash in one go.
Inspired by QDirStat, WinDirStat, DaisyDisk and SquirrelDisk; all code here is
written from scratch.

Written in pure Rust: the scanner and the scan result are plain Rust modules,
and the interface is drawn with [egui](https://github.com/emilk/egui) (via
eframe). One program, no web view, no JavaScript.

## Run it

You need Rust and (on macOS) the Xcode Command Line Tools.

```sh
cargo run --release
```

## Build an installable app

```sh
cargo install cargo-bundle --locked   # once (--locked: newer Rust can't build its latest deps)
cargo bundle --release                # macOS: "../../target/release/bundle/osx/Disk Sweep.app"
                                      #   and "../../target/release/bundle/dmg/Disk Sweep.dmg"
```

Drag `Disk Sweep.app` into your Applications folder. Apps built on your own Mac
open normally. To give the app to other people without macOS warnings, it must
be signed and notarized with an Apple Developer account.

On Windows and Linux, `cargo build --release` makes `../../target/release/disksweep` (the workspace's `target/`)
(`.exe` on Windows); `cargo bundle` can also make `.deb` and `.msi` packages.

## Tests

```sh
cargo test                       # scanner, tree, layouts, protection, removal, session and UI tests
cargo test -- --ignored          # also the Move to Trash test (puts one test file in your Trash)
DISKSWEEP_SCREENSHOTS=/tmp/shots cargo test ui::tests   # also save a picture of each screen
cargo run --release --example scan -- ~/Downloads       # scan from the command line: totals, speed, memory
```

The scanner tests build small folders with known contents in a temporary
directory and check sizes, hard links, symlinks, unreadable folders, other
volumes (using a small mounted disk image), and that the total matches `du`.
The UI tests run the real app without a window (egui_kittest), scan a sample
folder and check the screens through the accessibility tree.

## How sizes are counted

- **Size on disk** (allocated blocks), not the file length, the same as `du`.
  A 1-byte file uses a whole block; a sparse file only counts what is stored.
- **Hard links** are counted once, at the first place they are found; other
  copies are labeled "hard link" and count as 0.
- **Symlinks** are shown but never followed.
- **Other volumes** mounted inside a folder are not entered (labeled "other volume").
- **Unreadable folders** are skipped, labeled, counted under the folder name,
  and listed when you click that count.

## Removing things

Gather files and folders in the Cleanup bar (or pick one), then review them.
From the review you choose **Move to Trash**, which keeps a way back, or
**Delete Permanently**, which frees the space right away and always asks once
more first. Some places are protected and can't be removed at all (whole disks,
your home folder and its standard folders like Downloads, and the folders the
operating system needs). App data in `~/Library` and hidden settings folders in
your home folder get a warning instead.

If an item can't go to the Trash (some external and network drives have none),
nothing is removed: Disk Sweep asks first whether to delete it permanently instead.

## Themes and colors

Disk Sweep starts in Light. Settings (the gear at the top right, or ⌘,) switches
between Light and Dark. The look, fonts (Barlow and Overpass Mono, SIL Open Font
License) and controls come from the shared Cleaning Kits UI kit in `crates/ui`. The treemap and sunburst can color each top folder in
its own hue, or color files by type: the "Color by" switch above the map.

## Keyboard

| Keys | Does |
|---|---|
| ⌘⌫ | Review the selected item for removal |
| ⌥⌘⌫ | Delete the selected item permanently (asks first) |
| ⌘, | Open Settings |
| Esc | Show the folder above in the map |
| ↑ ↓ ← → Return | Move through the folder list, open and close folders, show a folder in the map |

## Full Disk Access (macOS)

macOS hides some folders (Mail, Messages, Safari, other apps' data) unless an
app has Full Disk Access. Step-by-step help is one click away: the link under
"Choose a Folder…" on the first screen, "How to Allow Access" in Settings, or the
banner Disk Sweep shows when a scan hits these folders. With `cargo run` the app runs from Terminal, so the
permission must be given to **Terminal** (or iTerm / VS Code, whichever you
use); the installed app needs its own permission for **Disk Sweep**.

Disk Sweep checks whether it has the permission (by trying to read macOS's own
privacy database). Once it does, the banner no longer appears: the few folders
still unreadable, mostly when scanning the whole disk, are locked by macOS for
every app, and no setting can open them. They are still listed under
"unreadable folders".

## Where things are

```
src/
  main.rs              starts the app
  scan/                what is on disk
    scanner.rs         parallel folder walk, size rules, cancel
    tree.rs            compact in-memory scan result, sorting, removing, rescanning
    session.rs         the current result and the scan running in the background
    file_types.rs      file extension -> type (image, video, code, ...)
  layout/              pictures of a folder as plain geometry
    treemap.rs         squarified treemap layout (Bruls et al.)
    sunburst.rs        rings of arcs
  system/              the computer around the scan
    platform.rs        the few OS-specific bits (sizes, Trash, Finder, macOS volumes)
    volumes.rs         mounted disks for the start screen and Scan menu
    protection.rs      places that must never be removed
    removal.rs         move to the Trash, or delete permanently
  ui/                  the egui interface
    app.rs             app state, screen layout, and what each action does
    screens/           welcome, scanning, results (summary header, selection bar)
    views/             what is shown (zoom, selection, colors); folder list; maps/ (treemap, sunburst)
    panels/            toolbar (with its Scan menu), banners
    cleanup/           cleanup collector, its bar, the review, the right-click menu
    dialogs/           settings and help dialogs
    theme.rs           the shared theme, plus which color and name each file type gets
    mark.rs            the app's mark (the icon, drawn in code)
    tests.rs           UI tests
tests/                 scanner and session tests
examples/              command-line scanner for speed checks
assets/                app icons (icon.svg is the source; the PNG, ICNS and ICO are rendered from it)
```

The scan stays in one compact list in memory and every item is referred to by
a number (its id). The views draw only what is on screen: the list draws the
visible rows, and the treemap and sunburst layouts are limited by their size,
with items too small to see merged into one "small items" tile. File paths for
actions like Move to Trash always come from the scan itself.

## Measured on an Apple Silicon Mac

| Folder | Files | Scan | Memory | Treemap layout |
|---|---|---|---|---|
| Generated test folder | 1,000,000 | 3.0 s (`du`: 7.3 s) | 177 MB | 1.6 ms |
| /Applications | 16,028 | 0.13 s | 11 MB | 0.2 ms |

Totals matched `du -sk` exactly in every case.

## What's left to improve

- **Windows:** use the real allocated size (`GetCompressedFileSizeW`) and file
  IDs for hard links. It currently rounds the length up to 4 KB and doesn't
  detect hard links or other volumes (see `platform.rs`).
- **Memory:** about 180 bytes per item now. Storing names in one shared buffer
  and the children as ranges could roughly halve that.
- **Rescan with hard links:** rescanning one folder may count a hard link again
  if its other copy is outside that folder.
- **Rescanning many times** keeps the old copy of the rescanned folder in memory
  until the next full scan; a cleanup ("compaction") step would free it.
- **Huge folders sorted by name:** each page re-sorts the whole folder; caching
  the sorted order would make paging through 100,000+ items faster.
- **APFS clones and compression:** cloned files share disk space, but (like
  `du`) each copy is counted in full.
- **Live results while scanning**: show the biggest folders before the scan ends.
- **Filters and search**: find files by name, type or age; exclude folders.
- **Animation** when zooming into a folder.
- **Code signing and notarization**, so the app can be shared without warnings.
