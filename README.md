# Tidybara

A family of small, native apps that find what takes up space on your computer
and help you remove it safely. For macOS, written in Rust with egui. They don't
use the network or collect telemetry.

**AI helper (optional, off until you turn it on).** Each app has an AI helper
that answers questions about the scan and suggests what to clear. It runs on
your own [Claude Code](https://code.claude.com), signed in with your account;
Tidybara holds no key and makes no network calls itself. When you ask something,
Claude Code is sent the names, paths, sizes and dates of the biggest items in
the scan, what is in Cleanup, and Tidybara's own notes on items (such as how a
build folder comes back), never what is inside your files. You can point a
question at an item, or at a file or folder outside the scan: then its name,
size and date, and those of the biggest items in it, are sent too. It runs
with no built-in tools, none of your own Claude Code settings (rules your
organization manages still apply), and only Tidybara's own read-only tools. It
can't move or delete anything: its suggestions reach Cleanup only when you
click to add them, and the usual review still comes before anything is removed.

| App | What it does | Status |
|---|---|---|
| [Tidybara](apps/hub) | All three in one window, with one Cleanup basket for everything you pick | new |
| [Tidybara Disk](apps/disk-sweep) | See what uses space on a disk or folder, as a tree, treemap and sunburst | ready |
| [Tidybara Dev](apps/dev-sweep) | Find `node_modules`, `target/`, `.venv` and other rebuildable folders | ready |
| [Tidybara Apps](apps/leftovers) | Remove apps with everything they keep in your Library, and what removed apps left behind | new |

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

The shared look (Daylight and Ember) is described in [DESIGN.md](DESIGN.md).

## Build

```sh
cargo run --release -p hub          # run Tidybara (all three in one window)
cargo run --release -p disksweep    # run Tidybara Disk
cargo run --release -p devsweep     # run Tidybara Dev
cargo run --release -p leftovers    # run Tidybara Apps
cargo test --workspace              # test every app and crate
```

Build output goes to `target/` at the top of this repository.

To make the installable apps (macOS), run `cargo bundle --release` inside
`apps/hub`, `apps/disk-sweep`, `apps/dev-sweep` and `apps/leftovers` (install it once with
`cargo install cargo-bundle --locked`). The `.app` and `.dmg` land in
`target/release/bundle/`; drag the app into Applications.

Apps you build yourself open normally. One built on another Mac is not signed
or notarized, so macOS blocks it the first time: open **System Settings ›
Privacy & Security** and choose **Open Anyway**. Anyone handing out builds must
include the licenses of the libraries inside them
([cargo-about](https://github.com/EmbarkStudios/cargo-about) lists them).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Report security problems privately, as
described in [SECURITY.md](SECURITY.md).

## License

Tidybara is licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option. The bundled fonts (Hanken Grotesk, Onest, Overpass Mono) are
under the SIL Open Font License; their licenses are in
[crates/ui/assets/fonts](crates/ui/assets/fonts).
