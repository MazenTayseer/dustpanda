# Tidybara apps

The Rust workspace behind Tidybara. Run every `cargo` command from this folder.

## Layout

```
apps/hub            Tidybara: all three in one window
apps/disk-sweep     Tidybara Disk
apps/dev-sweep      Tidybara Dev
apps/leftovers      Tidybara Apps
crates/ui       the shared UI kit (`kit`): theme, fonts, window frame, controls, formatting
crates/sweep    scanning, the scan result, removal, protected places, disks, treemap layout
crates/flows    shared between finding and removing: the folder browser, the Cleanup
                bar, the review, Settings and Full Disk Access dialogs, the scanning
                screen, the toast
crates/ai       the AI helper: runs your own Claude Code with Tidybara's read-only tools
crates/testkit  for the apps' window tests only: named temporary folders, settings
                kept in memory, screenshots
```

The look is described in [DESIGN.md](../DESIGN.md).

## Build

```sh
cargo run --release -p hub          # run Tidybara (all three in one window)
cargo run --release -p disksweep    # run Tidybara Disk
cargo run --release -p devsweep     # run Tidybara Dev
cargo run --release -p leftovers    # run Tidybara Apps
cargo test --workspace              # test every app and crate
```

Build output goes to `target/` in this folder.

To make the installable apps (macOS), run `cargo bundle --release` inside
`apps/hub`, `apps/disk-sweep`, `apps/dev-sweep` and `apps/leftovers` (install it once with
`cargo install cargo-bundle --locked`). The `.app` and `.dmg` land in
`target/release/bundle/`; drag the app into Applications.

Apps you build yourself open normally. One built on another Mac is not signed
or notarized, so macOS blocks it the first time: open **System Settings ›
Privacy & Security** and choose **Open Anyway**. Anyone handing out builds must
include the licenses of the libraries inside them
([cargo-about](https://github.com/EmbarkStudios/cargo-about) lists them).
