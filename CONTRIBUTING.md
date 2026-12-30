# Contributing to Dustpanda

Thanks for helping. Dustpanda removes files from people's computers, so the bar
for changes that touch scanning or removal is high: every such change comes
with a test.

## Getting started

You need macOS, the Xcode Command Line Tools (`xcode-select --install`) and
Rust 1.95 or newer.

```sh
cargo run --release -p hub     # run Dustpanda
cargo test --workspace         # run every test
```

The apps and crates are described in the [README](README.md#layout). The look
(colors, type, components) is described in [DESIGN.md](DESIGN.md); follow it
for any change you can see.

## Before you open a pull request

Run these checks:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
```

- Keep a pull request to one change. Refactors and new behavior go in
  separate pull requests.
- Add or update tests for what you change. The window tests use
  `egui_kittest`; see any app's `src/ui/tests.rs` for the pattern.
- Anything that decides what may be removed (protected places, Dustpanda Dev's
  rules, Dustpanda Apps' leftovers) needs a test for what must *not* match, not
  only for what should.
- Dustpanda collects nothing, and goes online for one thing only: "Check for
  Updates", when the person presses it (`crates/flows/src/update.rs`). Pull
  requests that add any other request won't be accepted. The AI helper, off until turned on, hands names,
  paths, sizes and dates to the person's own Claude Code; never file contents,
  and nothing new without the README saying so.
- Tests that aren't `#[ignore]` never touch the real Trash or anything outside
  temporary folders.
- Tests marked `#[ignore]` touch the real machine (your Trash, your installed
  apps). Run them only if you understand what they do:
  `cargo test --workspace -- --ignored`.

## Releasing

Pushes to `main` are tested on Linux, which leaves out the macOS-only code.
Releases are made by hand, on a Mac:

1. Set the version in `apps/hub/Cargo.toml`, run `cargo check` to update
   `Cargo.lock`, and push both to `main`.
2. Run the checks [above](#before-you-open-a-pull-request) on that commit.
3. Run `scripts/package-mac.sh`, and try the `.dmg` it puts in `target/dist/`.
   It needs these once:

   ```sh
   cargo install cargo-bundle --locked
   cargo install cargo-about --locked --features cli
   rustup target add aarch64-apple-darwin x86_64-apple-darwin
   ```

4. Tag the commit and make the release:

   ```sh
   git tag v0.2.0 && git push origin v0.2.0
   scripts/release-notes.sh v0.2.0 > target/dist/notes.md   # then write what is new
   gh release create v0.2.0 --verify-tag --title "Dustpanda 0.2.0" \
       --notes-file target/dist/notes.md target/dist/Dustpanda-0.2.0.dmg*
   ```

Installed copies update themselves from the latest release, so its tag must be
`v<version>` and its files must keep the names the script gives them.

## Reporting bugs and ideas

Open an issue with the template that fits. For security problems, don't open
an issue: see [SECURITY.md](SECURITY.md).

## License

By contributing, you agree that your contributions are licensed under the
same terms as the project: MIT or Apache-2.0, at the user's choice, without
any additional terms or conditions.
