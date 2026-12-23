# Tidybara

See what takes up space on your Mac, and remove it safely. Free, native, and
written in Rust. No network use, no telemetry.

**Website:** [tidybara.pages.dev](https://tidybara.pages.dev)

![Tidybara after scanning a sample home folder: a sunburst chart of what uses space, and the AI helper suggesting three things to clear](docs/screenshot.png)

| App | What it does |
|---|---|
| [Tidybara](apps/hub) | All three below in one window |
| [Tidybara Disk](apps/disk-sweep) | Shows what uses space on a disk or folder |
| [Tidybara Dev](apps/dev-sweep) | Finds build folders and caches you can rebuild, like `node_modules` and `target/` |
| [Tidybara Apps](apps/leftovers) | Removes apps with everything they leave in your Library |

You review everything before it is removed. Files go to the Trash unless you
choose to delete them permanently; Docker items are cleared by Docker itself,
which can't be undone.

## Install

Download the `.dmg` from [Releases](https://github.com/MazenTayseer/tidybara/releases)
(macOS 11 or newer) and drag Tidybara to Applications. It isn't signed with an Apple
certificate, so macOS blocks it the first time: allow it in **System Settings ›
Privacy & Security › Open Anyway**.

## Build and run

You need macOS, the Xcode Command Line Tools and Rust 1.95 or newer.

```sh
cargo run --release -p hub    # or disksweep, devsweep, leftovers
cargo test --workspace
```

To make an app you can install:

```sh
cargo install cargo-bundle --locked    # once
cd apps/hub && cargo bundle --release  # lands in target/release/bundle/
```

[CONTRIBUTING.md](CONTRIBUTING.md#releasing) says how a release is made.

## AI helper

Optional, and off until you turn it on. It answers questions about a scan and
suggests what to clear, using your own [Claude Code](https://code.claude.com)
and account.

- **What it sends:** names, paths, sizes and dates of the biggest items in the
  scan and of anything you point it at, what is in Cleanup, and Tidybara's notes on
  items. Never what is inside your files.
- **What it can do:** only look. It can't move or delete anything; you add its
  suggestions to Cleanup yourself.

## Layout

```
apps/           the four apps
crates/ui       shared look and controls
crates/sweep    scanning, removal, protected places
crates/flows    shared screens: folder browser, Cleanup, review, settings
crates/ai       the AI helper
crates/testkit  helpers for tests
```

The design rules are in [DESIGN.md](DESIGN.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Report security problems privately, as
[SECURITY.md](SECURITY.md) describes.

## License

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at your option. The bundled
fonts are under the [SIL Open Font License](crates/ui/assets/fonts).
