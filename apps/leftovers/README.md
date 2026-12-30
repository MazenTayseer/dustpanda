# Dustpanda Apps

Removes apps together with everything they keep outside their bundle: their
containers, data in Application Support, caches, settings, logs, saved
windows, and what starts at login. It also finds what apps you already
removed left behind in your Library. Apps are shown by how long since you
last opened them, so the ones you no longer use stand out.

Written in pure Rust with [egui](https://github.com/emilk/egui), on the
Dustpanda shared code: removal and protected places from `crates/sweep`,
the cleanup flow (the Cleanup bar, the review, Settings) from `crates/flows`,
and the look from the UI kit in `crates/ui`.

## Run it

You need Rust and (on macOS) the Xcode Command Line Tools.

```sh
cargo run --release -p leftovers                               # from the workspace root
cargo run --release -p leftovers -- /Applications/Some.app     # and show one app right away
```

## Build an installable app

```sh
cargo install cargo-bundle --locked   # once
cargo bundle --release                # in apps/leftovers: "../../target/release/bundle/osx/Dustpanda Apps.app"
```

## What it finds

Apps in `/Applications` (and one folder down, like `Utilities`) and
`~/Applications`. For each, the items in these Library folders that belong to
it:

| Where | In `~/Library` | In `/Library` |
|---|---|---|
| Containers, Group Containers | ✓ | |
| Application Support, Caches, Preferences, Logs | ✓ | ✓ |
| Saved Application State, HTTPStorages, WebKit, Cookies, Application Scripts | ✓ | |
| LaunchAgents | ✓ | ✓ |
| LaunchDaemons, PrivilegedHelperTools | | ✓ |

An item belongs to an app when it is named after the app's bundle id
(`com.docker.docker`, `com.docker.docker.plist`, `group.com.docker`), or,
only in Application Support, Caches and Logs, after the app's own name
(`Docker`). Launch items, helper tools and group containers named for the
vendor (`com.docker.vmnetd`) count when no other installed app comes from
that vendor. Names shorter than four letters or too common ("Helper",
"Updater") never match by name. When two apps claim the same item, the surer
match wins; a tie goes to neither.

**Already removed** lists items in your Library named after a bundle id no
app on this Mac has, grouped by that id. An app Spotlight knows of anywhere
on the disk counts as still there, and Apple's and Sparkle's own items are
never listed.

"Last opened" comes from Spotlight. Sizes count each file once, as the disk
does.

## Using it

- Pick an app to see what it keeps; double-click it (or its block on the
  shelves) to take it apart into a ring of its pieces.
- Untick a piece to leave it when the app goes. The app itself always goes.
- Tick apps to add them to Cleanup, or **Choose all** for every app in the list
  (with a search, only the matches; never this app itself or apps macOS
  protects, like Safari), then **Review & Move to Trash**. A running
  app is never removed: quit it first (the banner offers to). Items in
  `/Library`, and apps installed by another user, ask for your password once
  for the whole batch. In the Trash they still belong to the system, so emptying
  it may ask for your password again.
- Items go to the Trash, so they can be put back; deleting for good is a
  separate, confirmed choice.

## Layout

```
src/
  find.rs            installed apps, which Library items belong to each, and leftovers of removed apps
  inventory.rs       the apps with their pieces measured, and what removing them takes
  gather.rs          the whole search, on its own thread
  system.rs          Spotlight, running apps, quitting, and removing with the password
  ui/
    app.rs           the app state, the screen layout, and what each action does
    app/removing.rs  removing apps: what goes, the password batch, what really went
    header.rs        the figure over the shelves or the ring, "Nothing left behind"
    list.rs          the app panel: tabs, search, apps and their pieces, the details strip
    shelves.rs       every app on six shelves by when it was last opened
    opened.rs        one app taken apart: the ring, its pieces, the "is open" banner
    tests.rs         the app run headless (LEFTOVERS_SCREENSHOTS=<dir> saves pictures)
examples/find_apps.rs  prints what it finds on this Mac and how long it took
assets/icons/        app icons (icon.svg is the source, icon-small.svg for 32 and 48 px, icon-tiny.svg for 16 px; the PNG, ICNS and ICO are rendered from them)
```
