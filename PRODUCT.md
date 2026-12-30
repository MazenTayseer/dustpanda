# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

(A family of native desktop apps in pure Rust with egui interfaces. macOS is the primary target; Windows and Linux builds are secondary. "web" is the closest schema value: the interfaces are drawn, not native widgets.)

## Users

Two groups, served by the same apps: everyday Mac users whose disk is filling up and who want space back without fear, and developers who want precise numbers and to clear rebuildable junk (`node_modules`, `target/`, caches). The surface must feel approachable; the detail underneath must hold up to a technical eye. Sessions are occasional and goal-driven: open, scan, find the big offenders, clean up, close.

## Product Purpose

Dustpanda is a family of small, focused cleaning apps that share one scanner, one set of safety rules and one look. Dustpanda Disk (shipped) shows what takes up space on a disk or folder as a tree beside a treemap or sunburst. Planned: a dev junk cleaner, a duplicate finder, an app uninstaller, a caches and logs cleaner. Success is a user finding the large, forgotten items within a minute and freeing space without deleting anything they needed.

## Positioning

Free, open source and written from scratch. Fast native scanning with sizes that match `du` exactly. Safety is visible: things are gathered, reviewed, then moved to the Trash; permanent delete is always a second, confirmed choice; system and home folders are protected. No scare tactics, no upsell, no network.

## Operating Context

- Launched from Applications or the Dock; each app picks a disk, the home folder or any folder.
- Scans take from a second to a few minutes, with live counters and cancel.
- After a scan the user browses, compares sizes, reveals items in Finder, and moves items to the Trash.
- macOS Full Disk Access gates some folders; the apps explain how to grant it.
- Scans can hold millions of entries, so lists stay virtualized.

## Capabilities and Constraints

- Each app is one Rust program drawn with egui: custom painting is cheap, web effects (blur, CSS) do not exist. Fonts must be bundled.
- Shared actions: Reveal in Finder, Copy Path, Rescan, Add to Cleanup, Move to Trash, Delete Permanently (confirmed).
- No accounts, no telemetry, and Dustpanda goes online itself only to get an update from GitHub, when the person presses Check for Updates. Apart from that there is only the optional AI helper, off until turned on: it runs the person's own Claude Code, which sends names, paths, sizes and dates (never file contents) to Anthropic.

## Brand Commitments

- Family name: Dustpanda. First app: Dustpanda Disk.
- Nothing visual is fixed: colors, type, icon and light/dark handling are all open (decided 2026-12-11).
- Voice: plain, friendly, exact. Finder vocabulary ("Move to Trash", "on disk").

## Evidence on Hand

No testimonials, benchmarks or user counts exist; do not invent any.

## Product Principles

1. Truthful numbers first: every size is the size on disk; missing data is labeled, never hidden.
2. Safe by default: nothing is removed without review; the Trash is the default.
3. Find the big thing fast: the biggest items are obvious without reading.
4. One family: an app learned once teaches the rest.

## Accessibility & Inclusion

Keyboard navigation of lists; categories never told apart by colour alone; readable contrast; respect reduced motion.
