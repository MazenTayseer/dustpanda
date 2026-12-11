# Dev Sweep

Clears the folders your build tools rebuild on their own: `node_modules`,
Rust's `target`, Python virtual environments and caches, Gradle and Xcode
build data, and web build caches. Dev Sweep groups them by project, shows
when you last worked on each project, and moves the ones you choose to the
Trash. Everything it finds comes back the next time you install or build.

Written in pure Rust with [egui](https://github.com/emilk/egui), on the
Cleaning Kits shared code: scanning and removal from `crates/sweep`, the
cleanup flow (the Trash bin bar, the review, Settings) from `crates/flows`,
and the look from the UI kit in `crates/ui`.

## Run it

You need Rust and (on macOS) the Xcode Command Line Tools.

```sh
cargo run --release -p devsweep                  # from the workspace root
cargo run --release -p devsweep -- ~/Projects    # and scan a folder right away
```

## Build an installable app

```sh
cargo install cargo-bundle --locked   # once
cargo bundle --release                # in apps/dev-sweep: "../../target/release/bundle/osx/Dev Sweep.app"
```

## What it finds

A folder counts only when the file that makes it rebuildable sits beside it,
so a folder that merely has the same name is left alone. Junk is never looked
into for more junk (a `node_modules` inside a `node_modules` counts once).

| Folder | Only when beside it | Kind | Comes back with |
|---|---|---|---|
| `node_modules` | `package.json` | 01 Node | `npm install` (or pnpm, yarn) |
| `target` | `Cargo.toml` | 02 Rust | `cargo build` |
| `.venv`, `venv` | `pyproject.toml`, `requirements.txt`, `setup.py` | 03 Python | creating the environment again |
| `.gradle`, `build` | `build.gradle(.kts)` | 04 Java/Gradle | `gradle build` |
| `Pods` | `Podfile` | 05 Apple | `pod install` |
| each folder in `~/Library/Developer/Xcode/DerivedData` | | 05 Apple | the next Xcode build |
| `.next`, `.nuxt`, `.turbo`, `.parcel-cache` | `package.json` | 06 Web build | the next build |
| `__pycache__`, `.pytest_cache`, `.mypy_cache` | | 07 Python caches | made again automatically |

A project is the nearest git repository around the junk; outside one, the
nearest folder with a project file; failing that, the folder the junk sits
in. "Last touched" is the newest file in the project outside its junk and
`.git`.

## Using it

- Tick a folder, or a whole project, to add it to Cleanup. **Add in Bulk**
  adds every project untouched for 1, 3, 6 or 12 months, or everything of one
  kind.
- **Color by** Ecosystem (kind of junk) or Project; sort by biggest or oldest.
- **Review & Move to Trash** lists what goes and how each comes back. Items go
  to the Trash, so they can be put back; deleting for good is a separate,
  confirmed choice.

## Layout

```
src/
  rules.rs           what counts as junk, and the walk that finds it
  report.rs          junk grouped into projects, with sizes and last-touched dates
  ui/
    app.rs           the app state, the screen layout, and what each action does
    welcome.rs       places to look, recent scans, Choose a Folder
    results.rs       the header: junk total, its bar and legend, Color by
    list.rs          the projects list, Add in Bulk, the selection strip
    map.rs           the treemap of projects and their junk
    places_menu.rs   the menu under "Scan Folder…"
    mark.rs          the app's mark (the icon, drawn in code)
examples/find.rs     times a scan and the junk search on a folder
assets/icons/        app icons (icon.svg is the source; the PNG, ICNS and ICO are rendered from it)
```
