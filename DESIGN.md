---
name: Cleaning Kits
description: One quiet, exact look shared by a family of native cleaning apps, starting from Disk Sweep.
status: proposal
source: apps/disk-sweep/src/ui/theme (the values below are Disk Sweep's, unchanged unless marked "proposed")
colors:
  # Light
  light-bg: "#ffffff"
  light-sidebar: "#f7f7f8"
  light-sunk: "#f2f2f4"
  light-border: "#e7e7ea"
  light-border-strong: "#d6d6db"
  light-text: "#111113"
  light-text-muted: "#5f5f68"
  light-text-faint: "#74747d"
  light-accent: "#3e5bff"
  light-accent-text: "#ffffff"
  light-selection: "#eef1ff"
  light-danger: "#d4372a"
  light-caution: "#a8480f"
  light-warning-bg: "#fff5e3"
  light-warning-border: "#f2d9a6"
  light-track: "#ececef"
  # Dark (the default)
  dark-bg: "#0f0f11"
  dark-sidebar: "#151518"
  dark-sunk: "#1c1c20"
  dark-border: "#26262b"
  dark-border-strong: "#34343a"
  dark-text: "#ededf0"
  dark-text-muted: "#a3a3ad"
  dark-text-faint: "#8a8a94"
  dark-accent: "#7d90ff"
  dark-accent-text: "#0f0f11"
  dark-selection: "#1e2442"
  dark-danger: "#d4372a"
  dark-caution: "#f0a46b"
  dark-warning-bg: "#2c2414"
  dark-warning-border: "#4d3d1c"
  dark-track: "#2a2a30"
  # Data hues: the same in both themes. Order = file-type order.
  data-coral: "#ff8a70"    # video
  data-green: "#5ed39a"    # code
  data-violet: "#b49cff"   # archives
  data-teal: "#5ad1db"     # apps
  data-amber: "#ffc24d"    # images
  data-pink: "#f49ad0"     # audio
  data-blue: "#7fa6ff"     # documents
  data-olive: "#c8cc6e"    # data
  data-ink: "#111113"      # text on any data hue
typography:
  caption:
    fontFamily: "Geist"
    fontSize: "11px"
    fontWeight: 400
  meta:
    fontFamily: "Geist"
    fontSize: "12px"
    fontWeight: 400
  body:
    fontFamily: "Geist"
    fontSize: "13px"
    fontWeight: 400
  label:
    fontFamily: "Geist"
    fontSize: "13px"
    fontWeight: 500
  title:
    fontFamily: "Geist"
    fontSize: "18px"
    fontWeight: 600
  heading:
    fontFamily: "Geist"
    fontSize: "20px"
    fontWeight: 600
  hero:
    fontFamily: "Geist"
    fontSize: "32px"
    fontWeight: 600
  readout:
    fontFamily: "Geist"
    fontSize: "40px"
    fontWeight: 500
  number:
    fontFamily: "Geist Mono"
    fontSize: "12px"
    fontWeight: 400
rounded:
  control: "7px"
  control-lg: "8px"
  menu: "10px"
  panel: "10px"
  window: "16px"
  pill: "999px"
spacing:
  xs: "4px"
  sm: "6px"
  md: "8px"
  lg: "12px"
  xl: "16px"
  xxl: "24px"
components:
  button-normal:
    backgroundColor: "transparent"
    textColor: "{colors.light-text}"
    rounded: "{rounded.control}"
    padding: "6px 12px"
    height: "30px"
  button-primary:
    backgroundColor: "{colors.light-text}"
    textColor: "{colors.light-bg}"
    rounded: "{rounded.control}"
    height: "30px"
  button-accent:
    backgroundColor: "{colors.light-accent}"
    textColor: "{colors.light-accent-text}"
    rounded: "{rounded.control}"
    height: "30px"
  button-danger:
    backgroundColor: "{colors.light-danger}"
    textColor: "#ffffff"
    rounded: "{rounded.control-lg}"
    height: "34px"
  dialog:
    backgroundColor: "{colors.light-bg}"
    rounded: "{rounded.window}"
  cleanup-chip:
    backgroundColor: "{colors.light-sunk}"
    rounded: "{rounded.pill}"
    typography: "{typography.meta}"
---

# Cleaning Kits design system

> **Status: proposal.** This takes what Disk Sweep already does, turns it into rules,
> and adds the few extra rules that more than one app needs. Values marked
> *proposed* are new. Everything else is already in
> `apps/disk-sweep/src/ui/theme/`. Once a second app exists, the shared parts go
> into `crates/kit-ui`.

## Overview

**Feel: a calm instrument.** These apps measure things and then delete them.
Users are a little nervous when they open them. The interface should feel like
a good measuring tool: quiet graphite or white chrome, exact numbers in a
monospaced face, and color used only where it means something. There are no
mascots, no confetti and no "your Mac is 87% junk!" scare tactics.

Three rules carry the identity across every app:

1. **Color is data or intent, never decoration.** The chrome is neutral. Hue
   appears in exactly three roles: data (charts, file types), the cleanup flow
   (accent) and danger (red).
2. **Numbers are the hero.** The biggest type on any screen is a size. Sizes,
   counts, percents and paths are set in Geist Mono so columns line up and read
   as measured.
3. **Every destructive step is visible and reversible by default.** Items are
   gathered, reviewed, then moved to the Trash. Permanent delete is always
   second, always outlined and always asks again.

Disk Sweep is dark by default. Every app ships Light and Dark and nothing else.
Extra themes multiply the contrast tests and add nothing to the job.

## Colors

The palette is fully neutral (a hint of cool gray, never warm). On top of that
neutral base there are three color roles:

| Role | Light | Dark | Used for |
|---|---|---|---|
| **Accent**: the cleanup flow | `#3e5bff` | `#7d90ff` | Add to Cleanup, Review & Move to Trash, selection, links, focus |
| **Danger** | `#d4372a` | `#d4372a` (outline text lightened) | Delete Permanently, failed removals |
| **Caution** | `#a8480f` on `#fff5e3` | `#f0a46b` on `#2c2414` | Warnings such as `~/Library`, hidden settings folders and protected places |

**Data hues.** There are eight pastels plus a neutral "other". They are shared
by every app so that a color means the same thing everywhere: green is always
code, coral is always video. All of them pass 3:1 contrast against `data-ink`
(#111113), so tile labels are always set in dark ink, even in Dark mode.
`themes.rs` already tests this. Keep that test in `kit-ui`.

**Per-app signature hue (proposed).** Each app takes one data hue as its own,
and uses it **only in the app icon and on its website**, never in the app's
chrome. Users of one app then recognize the whole family without the
buttons changing meaning from app to app.

| App | Signature hue | Why |
|---|---|---|
| Disk Sweep | coral `#ff8a70` + full wheel | the first app, and its icon already uses all the hues |
| Dev junk cleaner | green `#5ed39a` | green is already the "code" hue |
| Duplicate finder | violet `#b49cff` | |
| App uninstaller | teal `#5ad1db` | teal is already the "apps" hue |
| Caches & logs | amber `#ffc24d` | |

## Typography

Every app uses **Geist** (Regular, Medium, SemiBold) and **Geist Mono**. They
are bundled (OFL licensed, `assets/fonts/OFL.txt`), so the apps look the same
on every OS. egui's own fonts are the fallback for symbols.

| Token | Spec | Use |
|---|---|---|
| caption | 11 / 400 | column headers, kind badges ("Internal", "Folder") |
| meta | 12 / 400 | secondary lines, help text in dialogs |
| body | 13 / 400 | default text, tree rows |
| label | 13 / 500 | buttons, segmented controls |
| title | 18 / 600 | dialog titles ("Clean up 2 items?") |
| heading | 20 / 600 | the current folder's name |
| hero | 32 / 600 | welcome headline |
| readout | 40 / 500 + unit at 18 muted | the total size of the current view |
| number | Geist Mono 12 (11 in chips) | **every** size, count, percent and path |

**Proposed cleanup:** Disk Sweep currently uses 14 different text sizes,
including one-off 15, 22, 26 and 28. When the theme moves to `kit-ui`, replace
those with the tokens above, and expose them as functions (`type_::title()`)
instead of raw `semibold(18.0)` calls. The scan-progress number at 88 can stay
as the one exception.

## Layout

- **App shell:** a top bar 52px tall holds the native window buttons (moved
  into the bar on macOS), back/up, the location, the view switch, rescan, the
  main split button and the settings gear. There is no sidebar.
- **Bottom bar** (Cleanup tray): always present once results exist, with
  chips on the left and the total plus the accent button on the right.
- **Spacing rhythm:** 4 / 6 / 8 / 12 / 16 / 24. Controls are 30px tall (34–36px
  for a dialog's or screen's main buttons). Item spacing is 8×6.
- **Content panels** sit 8px from the window edge, with 1px `border` lines,
  `panel` radius and no shadow.
- Long lists are always virtualized. Scans can hold millions of entries.

## Elevation & Depth

The interface is flat. Depth appears only when something floats:

- **Panels:** border only.
- **Menus and popups:** shadow at y12, blur 32, black at 14%.
- **Dialogs:** shadow at y24, blur 64, black at 22%, over a backdrop (black at 59% in Dark and 39% in Light) that reads as "the app is paused".

## Shapes

Radii grow with the size of the object: 7 (controls), 8 (large buttons), 10
(menus, panels and cards), 16 (dialogs), and pill shapes for chips and the
small segmented control. Icons are 1.4px line icons on a 16×16 grid
(`widgets/icons.rs`). Every app draws its icons with the same painter, and
nobody mixes in an icon font.

## Components

These are the parts `kit-ui` should own. Each one is already in Disk Sweep.

| Component | Disk Sweep source | Notes for sharing |
|---|---|---|
| `Button` with `Kind` | `widgets/mod.rs` | see the button rules below |
| `SplitButton` | `widgets/mod.rs` | main action + menu of related choices |
| `IconButton`, `Segmented`, `SegmentedSmall` | `widgets/mod.rs` | |
| `Meter` | `widgets::paint_meter` | share bars and disk-usage bars |
| `Readout` | results header | big number + muted unit. *Proposed:* make it a component |
| `Legend` / `Swatch` | results header | a dot plus label plus mono size |
| `PlaceCard` | `screens/welcome.rs` | a disk or folder with free space and Scan |
| `ItemRow` | `cleanup/review.rs` | check, swatch, name, mono path (middle-truncated), size, remove |
| **`CleanupTray`** | `cleanup/tray.rs` | shared by every app: gather → total → review |
| **`ReviewDialog`** | `cleanup/review.rs` | shared by every app: Cancel · Delete Permanently… · Move to Trash |
| `Banner` (caution / danger) | `panels/banners.rs` | |
| `FullDiskAccessDialog` | `dialogs/full_disk_access.rs` | macOS only |
| `SettingsDialog` | `dialogs/settings.rs` | the theme is the shared part. Apps add their own rows |
| `WindowButtons` | `window_buttons.rs` | |
| `format::*` | `format.rs` | bytes, counts, percents, "3 days ago", plurals |

**Button rules.** Disk Sweep already follows these. Here they are written down:

| Kind | Look | Meaning |
|---|---|---|
| `Primary` | solid in the text color | start or confirm: Choose a Folder, Scan, **Move to Trash** in the review |
| `Accent` | solid blue | send something *toward* cleanup: Add to Cleanup, Review & Move to Trash |
| `Normal` | outlined | everything else |
| `DangerOutline` | red outline | the riskier second choice next to a safe one (Delete Permanently…) |
| `Danger` | solid red | only inside the final "are you sure?" for a permanent delete |

Use at most one solid button per area. Blue always means "toward
cleanup", and the user learns that in the first app they use.

## Do's and Don'ts

**Do**
- Show the size of everything, in Geist Mono, using the size on disk.
- Label missing data ("unreadable folder", "other volume") instead of hiding it.
- Keep wording plain and Finder-like: "Move to Trash", "Reveal in Finder", "on disk".
- Back every color with text or a pattern (the type legend, "Cleanup" badges, striped "small items").
- Respect reduced motion. Motion only shows that something changed, such as a scan's progress or a dialog appearing.

**Don't**
- Don't use colored chrome (tinted toolbars, gradient headers or brand-colored sidebars). Each app's signature hue belongs only to its icon.
- Don't count "junk" in a way designed to alarm the user, or pre-select items for deletion without saying why each one is safe.
- Don't use solid red except in the final permanent-delete confirmation.
- Don't add a third theme, a second typeface or an icon font.
- Don't show sizes without units or with false precision (use `format::bytes`).
