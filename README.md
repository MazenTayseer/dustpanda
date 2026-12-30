# Dustpanda

See what takes up space on your Mac, and remove it safely. Free, native, and
written in Rust. No telemetry, and nothing about your files leaves your Mac unless
you turn on the optional [AI helper](#ai-helper).

**Website:** [dustpanda.pages.dev](https://dustpanda.pages.dev)

![Mac full? Just ask. The AI helper suggesting three things to clear, with a reason for each](docs/just-ask.png)

<p>
  <img src="docs/first-page.png" width="49%" alt="Ask before you scan: pick a place and type a question, or just press Scan with no AI">
  <img src="docs/last-word.png" width="49%" alt="You get the last word: the list you review before anything is removed">
  <img src="docs/disk-map.png" width="49%" alt="See where the space went: a sunburst chart of a disk">
  <img src="docs/build-folders.png" width="49%" alt="Clear what you can rebuild: build folders by size and age">
</p>

| App | What it does |
|---|---|
| [Dustpanda](apps/hub) | All three below in one window |
| [Dustpanda Disk](apps/disk-sweep) | Shows what uses space on a disk or folder |
| [Dustpanda Dev](apps/dev-sweep) | Finds build folders and caches you can rebuild, like `node_modules` and `target/` |
| [Dustpanda Apps](apps/leftovers) | Removes apps with everything they leave in your Library |

You review everything before it is removed. Files go to the Trash unless you
choose to delete them permanently; Docker items are cleared by Docker itself,
which can't be undone.

## Install

Download the `.dmg` from [Releases](https://github.com/MazenTayseer/dustpanda/releases)
(macOS 11 or newer) and drag Dustpanda to Applications. It isn't signed with an Apple
certificate, so macOS blocks it the first time: allow it in **System Settings ›
Privacy & Security › Open Anyway**.

To update, press **Settings › Check for Updates**. Dustpanda downloads the newest
release from GitHub, checks it, and installs it when you reopen or quit the app. It
goes online only when you press the button. After an update, macOS may ask for Full
Disk Access again.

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
and account. You can type a question on the first page of Explore Disk or Dev
Cleanup, before or during a scan, or open the helper next to the results.

- **What it sends:** your questions; names, full paths (they include your account
  name), sizes, types and dates of the biggest items in the scan and of anything you
  point it at; what is in Cleanup; Dustpanda's notes and warnings on items; when apps
  were last opened; how many folders couldn't be read; and the disk's free space.
  Never what is inside your files.
- **What it can do:** only look. It can't move or delete anything; you add its
  suggestions to Cleanup yourself.

## Layout

```
apps/           the four apps
crates/ui       shared look and controls
crates/sweep    scanning, removal, protected places
crates/flows    shared screens: Cleanup, review, settings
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
