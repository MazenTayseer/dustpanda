---
name: Cleaning Kits
description: The shared look of a family of native desktop cleaning apps (Rust + egui), first shipped in Disk Sweep. Source of truth is crates/ui (`kit`).
colors:
  # Light (the default): kit::theme::themes::LIGHT
  light-shell: "#22302b"
  light-shell-raised: "#33443d"
  light-shell-border: "#4b5e56"
  light-shell-text: "#ffffff"
  light-shell-muted: "#9fb0a9"
  light-bg: "#f8f8f5"
  light-sidebar: "#ecebe6"
  light-sunk: "#e3e2dc"
  light-border: "#d5d4cd"
  light-border-strong: "#bdbcb4"
  light-text: "#1c2421"
  light-text-muted: "#5d6763"
  light-text-faint: "#67716d"
  light-accent: "#2563d4"
  light-accent-fill: "#2563d4"
  light-selection: "#dfe8f8"
  light-danger: "#c8431d"
  light-caution: "#9a4a0c"
  light-warning-bg: "#fdf1dc"
  light-warning-border: "#eed3a4"
  light-tm-group: "#d3d2ca"
  light-other: "#b7b6ae"
  # Dark: kit::theme::themes::DARK
  dark-shell: "#0b100e"
  dark-shell-raised: "#1d2623"
  dark-shell-border: "#34413c"
  dark-shell-text: "#e8edea"
  dark-shell-muted: "#8f9d97"
  dark-bg: "#19201e"
  dark-sidebar: "#121816"
  dark-sunk: "#212a27"
  dark-border: "#2c3733"
  dark-border-strong: "#3d4a45"
  dark-text: "#e8edea"
  dark-text-muted: "#a1ada8"
  dark-text-faint: "#88958f"
  dark-accent: "#6f9cf0"
  dark-accent-fill: "#2a6fd8"
  dark-selection: "#1f2f4d"
  dark-danger: "#c8431d"
  dark-caution: "#f0a46b"
  dark-warning-bg: "#2c2414"
  dark-warning-border: "#4d3d1c"
  dark-tm-group: "#2e3935"
  dark-other: "#8f9a96"
  # Accent as seen on the slate shell (both themes): on_shell()
  shell-accent: "#6f9cf0"
  # The eight bins (Palette::data), BINS; Dark lifts 01 and 04 (DARK_BINS)
  bin-01-navy: "#1d4f91"
  bin-01-navy-dark: "#2668c0"
  bin-02-green: "#2a7f46"
  bin-03-yellow: "#f2c12e"
  bin-04-brown: "#8a5a2b"
  bin-04-brown-dark: "#925f2d"
  bin-05-purple: "#7b5ea7"
  bin-06-teal: "#17808a"
  bin-07-magenta: "#b83b70"
  bin-08-gray: "#66706e"
  white: "#ffffff"
typography:
  display:
    fontFamily: "Barlow Bold"
    fontSize: "46px"
    fontWeight: 700
    lineHeight: 1
  headline:
    fontFamily: "Barlow Bold"
    fontSize: "26px"
    fontWeight: 700
    lineHeight: 1.2
  title:
    fontFamily: "Barlow Bold"
    fontSize: "20px"
    fontWeight: 700
    lineHeight: 1.25
  body:
    fontFamily: "Barlow"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.35
  body-small:
    fontFamily: "Barlow"
    fontSize: "12px"
    fontWeight: 400
    lineHeight: 1.35
  button:
    fontFamily: "Barlow SemiBold"
    fontSize: "14px"
    fontWeight: 600
    lineHeight: 1
  label:
    fontFamily: "Barlow Condensed Bold"
    fontSize: "12px"
    fontWeight: 700
    lineHeight: 1
  figures:
    fontFamily: "Overpass Mono"
    fontSize: "12px"
    fontWeight: 400
    lineHeight: 1.3
rounded:
  plate: "3px"
  control: "4px"
  panel: "6px"
  dialog: "8px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "16px"
  lg: "24px"
components:
  button-normal:
    backgroundColor: "{colors.light-bg}"
    textColor: "{colors.light-text}"
    typography: "{typography.button}"
    rounded: "{rounded.control}"
    padding: "0 16px"
    height: "36px"
  button-primary:
    backgroundColor: "{colors.light-text}"
    textColor: "{colors.light-bg}"
    typography: "{typography.button}"
    rounded: "{rounded.control}"
    padding: "0 16px"
    height: "36px"
  button-accent:
    backgroundColor: "{colors.light-accent-fill}"
    textColor: "{colors.white}"
    typography: "{typography.button}"
    rounded: "{rounded.control}"
    padding: "0 16px"
    height: "36px"
  button-danger:
    backgroundColor: "{colors.light-danger}"
    textColor: "{colors.white}"
    typography: "{typography.button}"
    rounded: "{rounded.control}"
    padding: "0 12px"
    height: "34px"
  segmented-active:
    backgroundColor: "{colors.light-text}"
    textColor: "{colors.light-bg}"
    typography: "{typography.button}"
    rounded: "{rounded.plate}"
    height: "30px"
  list-row-selected:
    backgroundColor: "{colors.light-selection}"
    textColor: "{colors.light-text}"
    typography: "{typography.body}"
    rounded: "{rounded.control}"
    height: "32px"
  bin-plate:
    backgroundColor: "{colors.bin-01-navy}"
    textColor: "{colors.white}"
    typography: "{typography.label}"
    rounded: "{rounded.plate}"
    size: "20px"
  trash-bin:
    backgroundColor: "{colors.light-accent-fill}"
    textColor: "{colors.white}"
    typography: "{typography.label}"
    rounded: "{rounded.panel}"
    height: "48px"
  shell-bar:
    backgroundColor: "{colors.light-shell}"
    textColor: "{colors.light-shell-text}"
    height: "56px"
---

# Design System: Cleaning Kits

This file is the design system for every app in the Cleaning Kits family. It records what ships in the shared kit, `crates/ui` (package `cleaning-kits-ui`, imported by apps as `kit`), in the shared cleanup flow, `crates/flows` (`flows`), and in the two apps built on them, Disk Sweep and Dev Sweep. Tokens are Rust constants; the hex values above mirror `crates/ui/src/theme/themes.rs` and the code wins if they ever disagree. There is no CSS anywhere in this project.

## Overview

**Creative North Star: "The Sorting Center"**

The disk is a sorting yard. Everything the app finds is sorted into a few labeled, numbered, color-coded bins, and the user decides what goes out. A dark slate shell frames a concrete-gray work ground; inside it, panels hold lists and charts in eight bin colors, each bin carrying a stenciled number plate (01 to 08) so no category depends on color alone. Things headed for cleanup gather in one blue Trash bin at the bottom of the window, and nothing moves until the user reviews it.

The feel is industrial and exact rather than friendly-generic: condensed capitals like yard signage, monospaced figures that line up in columns, a reversed (ink-filled) state for whatever is chosen, square-ish corners (4 to 8px), and 2px button outlines. Density is that of a working tool: 32px list rows, 36px controls, 8px gaps between panels. Light is the default; Dark is the same yard at night, with the same bins.

The system refuses the category default of a neutral gray utility with one blue accent. Blue is present, but it means one thing ("toward cleanup"), and the chart colors are a deliberate set of eight recycling-bin hues, not a generic categorical palette.

**Key Characteristics:**
- Slate shell (top bar 56px, cleanup bar 64px) over a concrete ground, in both themes.
- Eight numbered bins (`Palette::data`, plates 01–08), never color alone.
- Barlow for words, Barlow Condensed Bold capitals for plates and labels, Overpass Mono for figures and paths.
- Blue = toward cleanup (Trash, Add to Cleanup). Hazard orange = permanent delete only.
- Chosen things are set in reverse: ink plate, background-colored text.
- Truthful numbers: never promise space the action does not free.

## Colors

A concrete-and-slate neutral ground carries eight saturated bin colors, one working blue, and one hazard orange held in reserve. All values live on `kit::theme::Palette`; read them through `theme::palette(ctx)` in the work area and `theme::palette_in(ui)` anywhere a widget may land on the shell.

### Primary
- **Sorting Blue** (`accent` / `accent_fill`, light-accent): the one working accent. `accent` is the line-and-text form (links, selection outlines, the "Cleanup" badge, hover outlines on chart segments); Dark lifts it to light-blue (dark-accent) so it reads on dark panels. `accent_fill` is the filled-shape form (Accent buttons such as "Add to Cleanup", the Trash bin): a saturated blue under white `accent_fill_text` in both themes. On the shell, `on_shell()` swaps `accent` to shell-accent.

### Secondary
- **Hazard Orange** (`danger`, light-danger, identical in Dark): permanent delete and nothing else. Used as the `Kind::DangerOutline` button ("Delete Permanently…") inside the review dialog, the solid `Kind::Danger` confirm button, and the trash icon on the permanent-delete confirmation. White text on it holds 4.5:1 (tested).
- **Caution Amber** (`caution` on `warning_bg` / `warning_border`): warnings and banners (unreadable folders, failed moves). Text, not a fill; 4.5:1 on `warning_bg` is tested.

### Tertiary: the eight bins
`Palette::data: [Color32; 8]`, built from `BINS` (Light) and `DARK_BINS` (Dark lifts 01 navy and 04 brown for 3:1 on dark panels). Order and plate numbers are fixed by the kit; which category takes which bin is the app's call (Disk Sweep, `apps/disk-sweep/src/ui/theme.rs` `TYPE_ORDER`: video, code, archives, apps, images, audio, documents, data; or top-level folders when coloring by folder).
- **01 Navy** (bin-01-navy), **02 Green** (bin-02-green), **03 Recycling Yellow** (bin-03-yellow), **04 Brown** (bin-04-brown), **05 Purple** (bin-05-purple), **06 Teal** (bin-06-teal), **07 Magenta** (bin-07-magenta), **08 Gray** (bin-08-gray).
- **Unsorted Gray** (`other`): anything past the eighth bin or with no category (`data_color(i)` falls back to it). It gets no plate.
- Labels on any bin use `palette.ink_on(fill)`: white or `tm_ink`, whichever has more contrast (4.5:1 tested on every bin, `other` and `tm_group`).
- Light's yellow 03 is the one bin under 3:1 against `bg`; the test exempts it explicitly because every bin also carries its plate number and name. Do not add a second exemption.

### Neutral
- **Slate Shell** (`shell`, `shell_raised`, `shell_border`, `shell_text`, `shell_muted`): the top bar and cleanup bar. Darker than the work area in both themes. Controls on it use `shell_raised` fills.
- **Concrete Ground** (`sidebar`): the ground the results panels sit on.
- **Panel White** (`bg`): panels, dialogs, lists, the welcome screen.
- **Sunk Concrete** (`sunk`, `track`): segmented-control wells, gauge tracks, hovered Normal buttons, code-ish path boxes.
- **Hairlines** (`border`, `border_strong`): 1px panel outlines and 2px button outlines; `border_strong` for hovered egui widgets.
- **Ink** (`text`, 7:1 on `bg`), **Muted** (`text_muted`, 4.5:1 on `bg` and `sidebar`), **Faint** (`text_faint`, 3:1; column headers and disclosure chevrons only).
- **Selection Tint** (`selection`) and **Hover** (`hover`, 5% ink or white): full-row fills.
- Treemap/sunburst support colors: `tm_folder` (folder frame), `tm_group` + `tm_stripe` ("small items" tiles and hatch), `tm_ink`, `tm_hover`.

### Named Rules
**The Blue Means Cleanup Rule.** `accent_fill` marks the way toward cleanup: the Trash bin, "Add to Cleanup". It is never a bin color in the chart and never decoration.

**The Hazard Is Not Data Rule.** `danger` is reserved for permanent delete. It is never a bin, never a chart color, never a generic "error" fill. There is one bin for cleanup (blue Trash); permanent delete is a confirmed choice inside the review dialog, not a second bin in the bar.

**The Plate Rule.** Color is never the only cue. Every place a bin color identifies something (list rows, treemap top tiles, the sunburst's first ring, Trash chips, review rows) it carries its numbered plate. Plates identify the bin; they are not ranks.

**The Every-Theme Contrast Rule.** New palette fields get a line in `every_theme_keeps_text_readable` or `labels_on_every_bin_stay_readable` (`themes.rs` tests) before they ship.

## Typography

**Body Font:** Barlow Regular / Medium / SemiBold / Bold (`theme::regular`, `medium`, `semibold`, `bold`)
**Label Font:** Barlow Condensed Bold (`theme::condensed`), always passed in capitals
**Figures Font:** Overpass Mono Regular (`theme::mono`, egui's `Monospace` family)

All fonts are bundled (OFL) in `crates/ui/assets/fonts` and installed by `theme::install`. Every family falls back to Overpass Mono, then egui's own fonts, for arrows and ⌘.

**Character:** Barlow is a slightly rounded grotesk with highway-signage roots; its condensed cut stencils plates and labels like yard signs. Overpass Mono keeps sizes, counts, percents and paths in columns, because Barlow's digits are proportional and egui cannot switch on tabular figures.

### Hierarchy
- **Display** (Barlow Bold 46px): the one big total on a results header ("4.0 MB", unit set smaller and muted). Large display totals stay in Barlow Bold, not mono.
- **Headline** (Barlow Bold 26–30px): the folder name on the results header, the cleanup bar's total.
- **Title** (Barlow Bold 20px, egui `Heading`): dialog titles, the bin sign's size in a treemap tile.
- **Body** (Barlow 14px, egui `Body`; list names at 14px; place names SemiBold 16px).
- **Small** (Barlow 12px, egui `Small`): gauge captions, secondary lines, toasts (Medium 12px).
- **Button** (Barlow SemiBold 14px, egui `Button`); small segmented options use Medium 13px.
- **Label** (Barlow Condensed Bold 12–15px, capitals): column headers (NAME, SIZE, SHARE), the CLEANUP mark, group headings ("PLACES TO SCAN"), place kinds ("INTERNAL DISK"), plate numbers, treemap tile names, "TRASH BIN · CAN BE RESTORED".
- **Figures** (Overpass Mono 10–12px, egui `Monospace` 12px): every size, count, percent and path in lists, legends, chips, review rows and tiles.

### Named Rules
**The Figures Are Mono Rule.** Any number that sits in a column or beside a name (size, count, percent) and any path is set in `theme::mono`. The exception is the single display total of a screen, which stays Barlow Bold.

**The Signage Rule.** `theme::condensed` text is short, in capitals, and labels the thing it sits on or the list it heads. It never runs as a sentence and never sits as a decorative kicker above a headline.

## Layout

A fixed desktop frame: slate top bar (`TOOLBAR_HEIGHT` 56px; on macOS the window buttons are centered in it by `kit::window_buttons`, content starts 84px in), the work area, and a slate cleanup bar (64px) once there is a scan. The results work area sits on `sidebar` and holds two outlined panels (list left, default 460px, resizable 320px to width−360px; map right) separated and inset by `PANEL_GAP` 8px. The welcome screen is a single centered column (max 760px) on `bg`, with 76px place cards.

Spacing rhythm from `theme::style`: item spacing 8×6px, button padding 16×8px, interact height `CONTROL_HEIGHT` 36px. Dialog insets are 24px; banners and toasts 16×8px; list panel inner margin 2×4px; map panel 14px. List rows are 32px (`ROW_HEIGHT`), indented 16px per depth level.

Responsive behavior is by window size, not breakpoints in the web sense: below 700px window height (`COMPACT_HEIGHT`) the results screen compacts the legend to one line and the selection strip to one line so the list keeps several rows; below 440px list width the share column shows the percent only, without its meter; the detail strip's buttons shorten ("Reveal") on narrow panels.

## Elevation & Depth

Flat by default, with tonal layering doing the work: slate shell, concrete ground, white panels, sunk wells. Panels have a 1px `border` outline and no shadow. Only things floating over the app get shadows, set once in `theme::style`:
- **Popup shadow** (offset 0 12px, blur 32, black α36/255): menus and popovers.
- **Window shadow** (offset 0 24px, blur 64, black α56/255): dialogs.
- **Backdrop** (`theme::backdrop`: black α100 in Light, α150 in Dark): the shade behind a modal, "the app is paused".

### Named Rules
**The Float-Only Shadow Rule.** A shadow means "this is above the app". Panels, cards, buttons and tiles never cast one.

## Shapes

Square-ish industrial corners in four steps: plates and inner segments 3px, controls and rows `RADIUS_CONTROL` 4px, panels, menus and the Trash bin `RADIUS_PANEL` 6px, dialogs `RADIUS_DIALOG` 8px. Buttons draw a 2px inside outline (`StrokeKind::Inside`); panels a 1px hairline. Plates are squares (20px in list rows, 14px on Trash chips and treemap tiles, 18px on bin signs). The capacity gauge is a flat 3px-radius bar with ink for used space and a 6px diagonal hatch (`tm_stripe`) for free space. Meters (`paint_meter`) are fully rounded thin bars. Icons are drawn 1.4px line art on a 16px grid (`kit::widgets::icons::Icon`), never glyphs or emoji.

## Components

Shared components take colors from `theme::palette_in(ui)`, so the same call renders correctly on the work area and on the shell. Where they live:

- `crates/ui/src/widgets/mod.rs`: buttons, segmented controls, plates, meters, gauges, links, `text_line`.
- `crates/ui/src/widgets/places.rs`: the welcome screens' place rows and condensed section labels.
- `crates/ui/src/widgets/menu.rs`: popup menu headings and icon rows.
- `crates/ui/src/frame.rs`: the window frame (slate top bar, cleanup bar, rounded panels, `REVEAL_LABEL`).
- `crates/flows`: the cleanup flow every app shares: the Trash bin bar, the review and "Delete permanently?" dialogs, Settings, the Full Disk Access help, the scanning screen and the toast. These report `flows::Event`s; each app marks items through `flows::Marks` (bin plate, and an optional note under the path in the review).

### Buttons
Character: flat, outlined, decisive. `widgets::button(ui, text, Kind, enabled)` at `CONTROL_HEIGHT` 36px, or `button_sized` (34px in dialogs, 40px for the cleanup bar's main action; padding 16px at ≥34px, else 12px).
- **Shape:** 4px corners, 2px inside outline.
- **`Kind::Normal`:** `bg` fill, `border` outline, `text` ink; hover fills `sunk`.
- **`Kind::Primary`:** solid `text` (ink) with `bg` text: the main action of a screen ("Choose a Folder…", "Move to Trash", "Review & Move to Trash…"). On the shell this renders white with dark text.
- **`Kind::Accent`:** solid `accent_fill`, `accent_fill_text`: actions that move things toward cleanup ("Add to Cleanup").
- **`Kind::AccentOutline`:** `accent` outline and text, `selection` fill on hover.
- **`Kind::DangerOutline` / `Kind::Danger`:** permanent delete only (outline in the review dialog, solid on its confirmation).
- **Hover / Press:** filled kinds darken (gamma 0.9 hover, 0.85 press); disabled fades to 45%. Enabled buttons show the pointing-hand cursor.
- **Split button** (`split_button`): Primary main part plus a 30px chevron arrow opening related choices ("Scan Folder…" ▾), divided by a 1px hairline in its own ink.
- **Icon button** (`icon_button`): 36px square, 16px drawn icon in `text_muted` (ink on hover), optional outline; its label is the tooltip and accessible name.

### Segmented controls
`segmented` (36px, SemiBold 14) and `segmented_small` (28px, Medium 13): a `sunk` well with 3px-inset options. The chosen option is set in reverse, a `text`-filled plate with `bg` text, like a lit sign; others are `text_muted`, `hover` fill on hover. Used for Treemap/Sunburst on the shell and "Color by File type / Folder".

### Bin plate (signature)
`paint_plate(painter, rect, bin, fill, p)`: a 3px-radius square in the bin's color with its number `01`–`08` in Barlow Condensed at 62% of its height, ink from `ink_on`. On treemap tiles the plate is reversed (ink square, number in the tile color). Plates appear on list rows, treemap top tiles, the sunburst's first ring, Trash chips and review rows.

### Lists / rows
32px rows inset 6px, 4px corners. Selected rows take a full `selection` tint; hovered rows a `hover` tint. Row anatomy: disclosure chevron (`text_faint`), plate or drawn icon, name (Body), badges ("Cleanup" in `accent` outline), size (mono, right-aligned), share meter and percent (mono). Column headers are condensed capitals in `text_faint`, the active sort column in `text` with a drawn sort arrow.

### Panels and dialogs
- **Panels:** `bg` fill, 1px `border`, 6px corners, no shadow.
- **Dialogs:** `bg`, 8px corners, window shadow over the backdrop, 24px insets; the review dialog's footer sits on `sidebar` with the total on the left and actions right (Cancel, Delete Permanently…, Move to Trash). Paths in dialogs sit in a `sunk` 6px box in mono.
- **Toasts:** reversed (`text` fill, `bg` text, Medium 12px), 4px corners, bottom-center above the cleanup bar, always one line (`flows::toast`).

### Capacity gauge
`paint_gauge`: ink fill for used, hatch for free, used caption (Small, muted) under the left end and free figure (SemiBold 12) under the right end.

### Cleanup bar and Trash bin (signature)
The 64px slate cleanup bar (`flows::bar`): Trash icon and "CLEANUP" label, then either the app's muted hint (each app words its own: Disk Sweep "files and folders", Dev Sweep "build folders") or the blue Trash bin, then the total (Barlow Bold 26) with an item count and "Review & Move to Trash…" (Primary, 40px). The Trash bin is a 48px `accent_fill` slab with 6px corners: a count in a lid (18% ink), "TRASH BIN · CAN BE RESTORED" in condensed capitals, and a row of chips (plate, name, mono size, ×). No "free after" figure appears: moving to the Trash frees nothing until the Trash is emptied.

### Charts
Treemap and sunburst both color by bin. Treemap top-level tiles lead with a reversed plate; big ones become a "sign" with the name in condensed 15px and the size in Barlow Bold 20px; folder frames use `tm_folder`, small-item groups `tm_group` with `tm_stripe` hatch; selection is outlined in ink. The sunburst's first ring carries plates; its hole shows the total. Sunburst is Disk Sweep's default first view (`MapView::default()`). Dev Sweep's treemap draws projects as `tm_folder` blocks with a name strip and their junk folders inside as bin tiles.

### Gathered stripes
Anything already in Cleanup is struck with diagonal stripes in its own ink (`ink_on` of the fill, about 45% strength): treemap tiles in Dev Sweep, and the striped block on both app icons. Stripes mean "gathered", never "free space" (the gauge's hatch) or "small items" (`tm_stripe` groups).

### Tick boxes
Dev Sweep's list rows start with a 16px tick box (app-local, `apps/dev-sweep/src/ui/list.rs`): a 1.5px `border_strong` outline when empty; `accent_fill` with an `accent_fill_text` check when gathered; a dash when part of a project is gathered. Ticking adds to Cleanup directly; clicking the row selects. The blue follows The Blue Means Cleanup Rule.

### Navigation
Shell top bar (`kit::frame::top_bar`): back and up icon buttons, the current location (SemiBold 15), the view switch (segmented on `shell_raised`), rescan icon button, the Scan Folder split button, settings. An app shows only what it needs: Dev Sweep has no back, up or view switch. All shell children are drawn after `theme::shell(ui)` so they pick the shell palette.

### App icons
Every family icon sits on the same tile: a 824px slate (`#22302b`) square with 185px corners inside a 1024px canvas (100px margin), a 2px white hairline at 8%, and the subject in the Dark bins (01 `#2668c0`, 02 `#2a7f46`, 03 `#f2c12e`, 04 `#925f2d`/`#8a5a2b`, 05 `#7b5ea7`, 06 `#17808a`) with light ink `#e8edea`. Each shows its own app's idea, not a generic glyph: Disk Sweep a sunburst disk with a sweep hand; Dev Sweep git branches as sorting-yard tracks carrying build output, the top train striped. `apps/*/assets/icons/icon.svg` is the source; PNG, ICNS and ICO are rendered from it, and the same mark is drawn in code (`ui/mark.rs`) beside the welcome heading.

## Do's and Don'ts

### Do:
- **Do** build every new family app on `kit`: call `theme::install(ctx)` at startup, use `theme::palette_in(ui)` for colors, `widgets::*` for controls, `widgets::icons::Icon` for icons and `kit::format` for sizes, counts, percents and times.
- **Do** call `theme::shell(ui)` first thing inside any slate bar so text and widgets take the shell palette.
- **Do** map your app's categories onto `Palette::data` in a small app-local table (as Disk Sweep's `TYPE_ORDER`), keep the plate numbers, and send anything past eight to `other`.
- **Do** show a numbered plate wherever a bin color identifies something; set label ink with `palette.ink_on(fill)`.
- **Do** set sizes, counts, percents and paths in `theme::mono`; keep the one display total in `theme::bold`.
- **Do** mark selection with a full `selection` tint and chosen segments in reverse (ink fill).
- **Do** use `accent` for lines and text, `accent_fill` for filled shapes under white text.
- **Do** compact secondary strips (legend, selection) below 700px window height before shrinking the main list.
- **Do** add a contrast assertion in `themes.rs` tests for any new palette field, in both themes and on the shell.
- **Do** move shared code into `kit` only when a second app needs it; scanner and safety code stay in the app until then.

### Don't:
- **Don't** restyle locally: no app-specific palettes, fonts, radii or button drawing. Extend `kit` instead.
- **Don't** use `danger` (hazard orange) for anything but permanent delete, and never as a chart or bin color.
- **Don't** add a second cleanup bin; permanent delete stays a confirmed choice inside the review dialog.
- **Don't** show a "free after" or any figure promising space an action does not actually free.
- **Don't** use color as the only cue for a category; no bin color without its plate number or name.
- **Don't** mark selected rows with a side stripe or colored left border.
- **Don't** put shadows on panels, rows, buttons or tiles; shadows belong to popups and dialogs.
- **Don't** set columns of numbers in Barlow; its proportional digits will not line up.
- **Don't** use condensed capitals as a decorative eyebrow above a heading; they label things and head lists.
- **Don't** use glyph or emoji icons; add a drawn icon to `Icon` instead.
