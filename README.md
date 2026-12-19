# Cleaning Kits

A family of small, native apps that find what takes up space on your computer
and help you remove it safely. Written in Rust with egui. They don't use the
network or collect telemetry.

| App | What it does | Status |
|---|---|---|
| [Disk Sweep](apps/disk-sweep) | See what uses space on a disk or folder, as a tree, treemap and sunburst | ready |
| [Dev Sweep](apps/dev-sweep) | Find `node_modules`, `target/`, `.venv` and other rebuildable folders | ready |
| [Leftovers](apps/leftovers) | Remove apps with everything they keep in your Library, and what removed apps left behind | new |

## Layout

```
apps/      one crate per app
crates/ui     the shared UI kit (`kit`): theme, fonts, window frame, controls, formatting
crates/sweep  scanning, the scan result, removal, protected places, disks, treemap layout
crates/flows  shared between finding and removing: the folder browser, the Cleanup
              bar, the review, Settings and Full Disk Access dialogs, the scanning
              screen, the toast
crates/testkit  for the apps' window tests only: named temporary folders, settings
              kept in memory, screenshots
website/   the project website
DESIGN.md  the shared look (Daylight and Ember): colors, type, components, rules
```

## Build

```sh
cargo run --release -p disksweep    # run Disk Sweep
cargo run --release -p devsweep     # run Dev Sweep
cargo run --release -p leftovers    # run Leftovers
cargo test                          # test every app and crate
```

Build output goes to `target/` at the workspace root.

To make the installable apps (macOS), run `cargo bundle --release` inside
`apps/disk-sweep`, `apps/dev-sweep` and `apps/leftovers` (install it once with
`cargo install cargo-bundle --locked`). The `.app` and `.dmg` land in
`target/release/bundle/`; drag the app into Applications.
