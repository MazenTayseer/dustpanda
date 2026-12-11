# Cleaning Kits

A family of small, native apps that find what takes up space on your computer
and help you remove it safely. Written in Rust with egui. They don't use the
network or collect telemetry.

| App | What it does | Status |
|---|---|---|
| [Disk Sweep](apps/disk-sweep) | See what uses space on a disk or folder, as a tree, treemap and sunburst | working |
| [Dev Sweep](apps/dev-sweep) | Find `node_modules`, `target/`, `.venv` and other rebuildable folders | in progress: [tasks/dev-junk-plan.md](tasks/dev-junk-plan.md) |

## Layout

```
apps/      one crate per app
crates/ui     the shared UI kit (`kit`): theme, fonts, window frame, controls, formatting
crates/sweep  scanning, the scan result, removal, protected places, disks, treemap layout
crates/flows  shared between finding and removing: the Trash bin bar, the review,
              Settings and Full Disk Access dialogs, the toast
website/   the project website
DESIGN.md  the shared look: colors, type, components, rules
```

## Build

```sh
cargo run --release -p disksweep    # run Disk Sweep
cargo run --release -p devsweep     # run Dev Sweep (early: the window only)
cargo test                          # test every app and crate
```

Build output goes to `target/` at the workspace root.
