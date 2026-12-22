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
| [Tidybara](app/apps/hub) | All three in one window, with one Cleanup basket for everything you pick | new |
| [Tidybara Disk](app/apps/disk-sweep) | See what uses space on a disk or folder, as a tree, treemap and sunburst | ready |
| [Tidybara Dev](app/apps/dev-sweep) | Find `node_modules`, `target/`, `.venv` and other rebuildable folders | ready |
| [Tidybara Apps](app/apps/leftovers) | Remove apps with everything they keep in your Library, and what removed apps left behind | new |

## Layout

```
app/       the apps, a Rust workspace (see app/README.md)
website/   the website, Next.js (see website/README.md)
DESIGN.md  the shared look (Daylight and Ember): colors, type, components, rules
```

## Build

```sh
cd app
cargo run --release -p hub    # run Tidybara (all three in one window)
```

[app/README.md](app/README.md) has the single apps, the tests and the
installable builds; [website/README.md](website/README.md) has the website.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Report security problems privately, as
described in [SECURITY.md](SECURITY.md).

## License

Tidybara is licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option. The bundled fonts (Hanken Grotesk, Onest, Overpass Mono) are
under the SIL Open Font License; their licenses are in
[app/crates/ui/assets/fonts](app/crates/ui/assets/fonts).
