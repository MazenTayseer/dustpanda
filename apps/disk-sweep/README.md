# Tidybara Disk

A fast disk usage analyzer: scan a folder or a whole disk and see what takes up
space, as a folder tree next to a map or a sunburst colored by size. On the first
page you pick a place, then press Scan, or ask the AI helper about it: the scan
runs first and the answer comes with the results. Gather what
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
cargo bundle --release                # macOS: "../../target/release/bundle/osx/Tidybara Disk.app"
                                      #   and "../../target/release/bundle/dmg/Tidybara Disk.dmg"
```

Drag `Tidybara Disk.app` into your Applications folder. Apps built on your own Mac
open normally. To give the app to other people without macOS warnings, it must
be signed and notarized with an Apple Developer account.

On Windows and Linux, `cargo build --release` makes `../../target/release/disksweep` (the workspace's `target/`)
(`.exe` on Windows); `cargo bundle` can also make `.deb` and `.msi` packages.

## Tests

```sh
cargo test                       # UI tests (the scanner, layouts, removal and session are tested in crates/sweep)
cargo test -- --ignored          # also the Move to Trash test (puts one test file in your Trash)
DISKSWEEP_SCREENSHOTS=/tmp/shots cargo test ui::tests   # also save a picture of each screen
cargo run --release -p cleaning-kits-sweep --example scan -- ~/Downloads   # scan from the command line: totals, speed, memory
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
nothing is removed: Tidybara Disk asks first whether to delete it permanently instead.

## Themes and colors

Tidybara Disk starts in Ember (dark). Settings (the gear at the top right, or
⌘,) switches to Daylight (light), or follows your Mac with Match System. The map
and the sunburst color files by size, in six steps named in the legend above the
map: warmer means bigger in Daylight, hotter in Ember. The look, fonts (Hanken Grotesk for Daylight and Onest for
Ember, both under the SIL Open Font License) and controls come from the shared
Tidybara UI kit in `crates/ui`.

## Keyboard

| Keys | Does |
|---|---|
| ⌘⌫ | Review the selected item for removal |
| ⌥⌘⌫ | Delete the selected item permanently (asks first) |
| ⌘, | Open Settings |
| ⌘O | Choose a folder to scan |
| ⌘R | Scan again |
| ⌘[ and ⌘] | Back and Forward |
| Space | Put the selected item in Cleanup, or take it out |
| Esc | Show the folder above in the map |
| ↑ ↓ ← → Return | Move through the folder list, open and close folders, show a folder in the map |

## Full Disk Access (macOS)

macOS hides some folders (Mail, Messages, Safari, other apps' data) unless an
app has Full Disk Access. For step-by-step help, press "How to Allow Access" in
Settings, or use the banner Tidybara Disk shows when a scan hits these folders. With `cargo run` the app runs from Terminal, so the
permission must be given to **Terminal** (or iTerm / VS Code, whichever you
use); the installed app needs its own permission for **Tidybara Disk**.

Tidybara Disk checks whether it has the permission (by trying to read macOS's own
privacy database). Once it does, the banner no longer appears: the few folders
still unreadable, mostly when scanning the whole disk, are locked by macOS for
every app, and no setting can open them. They are still listed under
"unreadable folders".

## Where things are

```
src/
  main.rs              starts the app
  ui/                  the egui interface
    app.rs             app state, screen layout, and what each action does
    screens/           welcome (also while scanning), results (summary header, selection bar)
    views/             what is shown (zoom, history, selection, size colors); folder list; maps/ (map, sunburst)
    panels/            toolbar (with its Scan menu), banners
    cleanup/           the right-click menu
    dialogs/           the unreadable-folders list
    theme.rs           the shared theme
    tests.rs           UI tests
assets/                app icons (icon.svg is the source, icon-small.svg for 32 and 48 px, icon-tiny.svg for 16 px; the PNG, ICNS and ICO are rendered from them)
```

Scanning, the scan result, removal, protected places, disks and the treemap and
sunburst layouts are shared by every Tidybara app and live in
`crates/sweep` (with their tests and the command-line scanner example); the
look comes from the shared UI kit in `crates/ui`, and the cleanup flow (the
Cleanup bar, the review, Settings and the Full Disk Access help) from
`crates/flows`.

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
- **Filters and search**: find files by name, type or age; exclude folders.
- **Animation** when zooming into a folder.
- **Code signing and notarization**, so the app can be shared without warnings.
