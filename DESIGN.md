---
name: Dustpanda
description: The shared look of a family of native desktop cleaning apps (Rust + egui), Dustpanda Disk, Dustpanda Dev and Dustpanda Apps, in two themes, Daylight and Ember. Source of truth is crates/ui (`kit`).
colors:
  # Daylight: kit::theme::themes::DAYLIGHT
  daylight-ground: "#d3ecf5"
  daylight-panel: "#ffffff"
  daylight-sunk: "#e1f0f7"
  daylight-line: "#bedae7"
  daylight-edge: "#add0df"
  daylight-ink: "#05294d"
  daylight-muted: "#41617c"
  daylight-faint: "#506d86"
  daylight-selection: "#dadfe5"
  daylight-hover: "#f1f2f4"
  daylight-bar: "#05294d"
  daylight-bar-muted: "#b7d1e1"
  daylight-success: "#007545"
  daylight-danger: "#c0004f"
  daylight-caution: "#863f00"
  daylight-warning-bg: "#ffefcb"
  daylight-warning-border: "#f5ce82"
  daylight-size-1: "#bce3ed"
  daylight-size-2: "#f7c700"
  daylight-size-3: "#ffa100"
  daylight-size-4: "#fd7405"
  daylight-size-5: "#d83d06"
  daylight-size-6: "#ad1c08"
  daylight-age-1: "#fd751b"
  daylight-age-2: "#ffb632"
  daylight-age-3: "#fae381"
  daylight-age-4: "#b6e1ee"
  daylight-age-5: "#5db8da"
  daylight-age-6: "#006fab"
  # Ember (the default): kit::theme::themes::EMBER
  ember-ground: "#110b18"
  ember-panel: "#20152a"
  ember-raised: "#2d2236"
  ember-line: "#3b2947"
  ember-edge: "#65546e"
  ember-ink: "#f9eff9"
  ember-muted: "#bda7c2"
  ember-faint: "#a993af"
  ember-act: "#ffd439"
  ember-act-ink: "#1a2421"
  ember-selection: "#413649"
  ember-success: "#12ce92"
  ember-danger: "#ff7793"
  ember-danger-text: "#2f0410"
  ember-caution: "#ffc67f"
  ember-warning-bg: "#382219"
  ember-warning-border: "#714826"
  ember-ramp-1: "#371f5d"
  ember-ramp-2: "#6d1f7c"
  ember-ramp-3: "#af2571"
  ember-ramp-4: "#f45746"
  ember-ramp-5: "#ff8400"
  ember-ramp-6: "#ffd439"
  white: "#ffffff"
typography:
  display:
    fontFamily: "Onest"
    fontSize: "38px"
    fontWeight: 700
    lineHeight: 1
  headline:
    fontFamily: "Onest"
    fontSize: "36px"
    fontWeight: 700
    lineHeight: 1.2
  title:
    fontFamily: "Onest"
    fontSize: "19px"
    fontWeight: 700
    lineHeight: 1.25
  section:
    fontFamily: "Onest"
    fontSize: "17px"
    fontWeight: 700
    lineHeight: 1.25
  body:
    fontFamily: "Onest"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.4
  row:
    fontFamily: "Onest"
    fontSize: "14px"
    fontWeight: 500
    lineHeight: 1
  button:
    fontFamily: "Onest"
    fontSize: "14px"
    fontWeight: 600
    lineHeight: 1
  small:
    fontFamily: "Onest"
    fontSize: "12px"
    fontWeight: 400
    lineHeight: 1.35
rounded:
  tile: "0px"
  control: "6px"
  panel: "6px"
  dialog: "10px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "16px"
  lg: "24px"
components:
  button-normal:
    backgroundColor: "{colors.daylight-panel}"
    textColor: "{colors.daylight-ink}"
    typography: "{typography.button}"
    rounded: "{rounded.control}"
    padding: "0 16px"
    height: "36px"
  button-primary:
    backgroundColor: "{colors.daylight-ink}"
    textColor: "{colors.white}"
    typography: "{typography.button}"
    rounded: "{rounded.control}"
    padding: "0 16px"
    height: "36px"
  button-primary-ember:
    backgroundColor: "{colors.ember-act}"
    textColor: "{colors.ember-act-ink}"
    typography: "{typography.button}"
    rounded: "{rounded.control}"
    padding: "0 16px"
    height: "36px"
  button-danger:
    backgroundColor: "{colors.daylight-danger}"
    textColor: "{colors.white}"
    typography: "{typography.button}"
    rounded: "{rounded.control}"
    padding: "0 12px"
    height: "34px"
  folder-row-selected:
    backgroundColor: "{colors.daylight-selection}"
    textColor: "{colors.daylight-ink}"
    typography: "{typography.row}"
    rounded: "{rounded.control}"
    height: "28px"
  place-card:
    backgroundColor: "{colors.daylight-panel}"
    textColor: "{colors.daylight-ink}"
    rounded: "{rounded.panel}"
    height: "76px"
  cleanup-bar:
    backgroundColor: "{colors.daylight-bar}"
    textColor: "{colors.white}"
    height: "68px"
---

# Design System: Dustpanda

This file is the design system for every app in the Dustpanda family. It records what ships in the shared kit, `crates/ui` (package `cleaning-kits-ui`, imported by apps as `kit`), in the shared flows, `crates/flows` (`flows`), and in the three apps built on them, Dustpanda Disk, Dustpanda Dev and Dustpanda Apps. Tokens are Rust constants; the hex values above mirror `crates/ui/src/theme/themes.rs` and the code wins if they ever disagree. The apps use no CSS; the website (a repository of its own, `dustpanda-website`) copies the same colors into its own.

## Overview

The family ships two themes and nothing else. They share one layout and one set of components; they differ in color and nothing else: type, corners, spacing and layout are the same, so switching moves nothing (`Palette` holds only colors, and what the age ramp means).

**Daylight** is a clear morning: a pale sky-blue ground, white panels, navy ink and a navy Cleanup bar. Its charts read like a weather map. Size runs from cool to warm ("Hotter means bigger"); age runs the other way, from fresh orange to cold blue ("Colder means longer untouched").

**Ember** is a heat camera at night: a near-black violet ground, plum panels, one yellow for every action. Size and age share one ramp from deep violet to yellow ("Hotter means bigger", "Hotter means longer untouched").

Both are working tools: 28px folder rows, 36px controls, 16px between panels, what a scan found always on the left. The apps decide what goes to the Trash only when the user does, and no number promises space an action does not free.

**Key Characteristics:**
- The folder panel is always on the left once there is something to list in it (the scan's own folders, projects or apps), with a details strip under it; the map and its header take the right. Before a scan there is no left panel.
- One color ramp per chart, never categories: Dustpanda Disk colors by size, Dustpanda Dev by how long a project has been untouched, Dustpanda Apps by how long an app has gone unopened. A legend with six named steps sits in the header.
- Things in Cleanup carry a tick: a tick box in the folder panel, a tick badge and outline on the map.
- One action color per theme: navy in Daylight, yellow in Ember. Danger (rose) is permanent delete only.
- Display figures in the heaviest weight (700); everything else in four weights of the same face.

## Colors

All values live on `kit::theme::Palette`; read them through `theme::palette(ctx)` in the work area and `theme::palette_in(ui)` anywhere a widget may land on the Cleanup bar.

### Ground and panels
- **Ground** (`ground`, also `sidebar`): the window behind everything. Daylight sky (daylight-ground), Ember night (ember-ground). The top bar is drawn on it, not as a separate band.
- **Panel** (`bg`): the folder panel, place cards, dialogs. The map sits straight on the ground, not on a panel, in both themes (`map_bg()`). In the hub it sits on the card, so folder rings have to read on both.
- **Sunk** (`sunk`, `track`): segmented wells, usage bar tracks, dialog footers.
- **Lines** (`border`, `border_strong`): hairlines and button outlines. Panels have no outline; the ground around them is the edge.
- **Ink** (`text`), **Muted** (`text_muted`), **Faint** (`text_faint`). Daylight's ink is navy, not black.
- **Selection** (`selection`) and **Hover** (`hover`): full-row fills in the folder panel and menus.

### Action
- **Act** (`accent_fill` / `accent_fill_text`): Primary buttons, the chosen segment, and toasts that note or refuse something or show progress. Daylight navy under white; Ember yellow under near-black (ember-act-ink).
- **Got** (`got`): the outline and badge of things in Cleanup on the map. Navy in Daylight, white in Ember.

### Focus
- **Focus ring** (`accent` outside, `focus_edge` inside): two lines around whatever has the keyboard, so one of them stands out (3:1) on any fill, charts included. `kit::focus` draws it for every control at the end of the frame; no component draws its own.

### Success
- **Success** (`success` / `success_text`): the toast that says something was done ("Path copied", "Moved 3 items to the Trash"), and nothing else. Green in both themes, so it is never taken for a button: daylight-success under white, ember-success under near-black (ember-act-ink).

### Cleanup bar
`theme::shell(ui)` switches to the bar palette (`on_bar`): Daylight navy (daylight-bar) with white text and a white Primary button; Ember plum (ember-panel) keeping its yellow. Chips in the bar take the item's own chart color.

### Danger and caution
- **Danger** (`danger` fill / `danger_text`, `danger_ink` for text and outlines): permanent delete and nothing else ("Delete Permanently…", its confirmation, the Trash icon on it). Rose in both themes.
- **Caution** (`caution` on `warning_bg` / `warning_border`): banners and problems (private folders the scan skipped, failed moves). Only for what the person can act on: folders that need an administrator, or that macOS locks, are muted.

### The ramps
- **Size** (`size: [Color32; 6]`, legend `theme::SIZE_LEGEND`, "Hotter means bigger"): six steps from small to big. The steps are cut by `theme::size_steps(total)`, which picks round bounds (2, 5, 10, 20, 30 units) to fit the scan, up to terabytes, and names them ("Under 2 GB", "2 to 5", "Over 30 GB"). Each step is darker than the one before in Daylight (brighter in Ember), so the order reads without the hues.
- **Age** (`age: [Color32; 6]`, legend `age_legend`): six fixed steps, `theme::AGE_STEPS` ("This week" … "2 years+"), picked by `theme::age_step(seconds)`.
- **Folder rings** (`folder_ring`): the neutral fills of folders in the sunburst, by depth, so the files' size colors stand out.
- Text on any ramp color uses `palette.ink_on(fill)`: white or ink, whichever has more contrast.

### Named Rules
**The One Ramp Rule.** A chart has one meaning per color: size in Dustpanda Disk, age in Dustpanda Dev and Dustpanda Apps. No category colors (file types, ecosystems, top folders) and no "Color by" switch. The legend in the header names all six steps.

**The Danger Is Not Data Rule.** `danger` never appears in a chart, a legend or a ramp, and never as a generic error fill.

**The Every-Theme Contrast Rule.** New palette fields get a line in the `themes.rs` tests (text contrast, ramp labels through `ink_on`, map outlines) before they ship, in both themes and on the bar.

## Typography

Onest, in both themes: a variable font (OFL) bundled in `crates/ui/assets/fonts`, with Overpass Mono and egui's own fonts as the fallback for arrows and ⌘.

Weights come from the variable axis through named families: `theme::regular` 400, `medium` 500, `semibold` 600, `bold` 700, `heavy` 700. `mono` and `condensed` remain as aliases (medium and semibold) for older call sites; the face has no tabular figures, so columns of sizes are right-aligned instead.

### Hierarchy
Each role is a function in `theme::text` (`text::display()`, `text::body()`…); use those rather than a weight and size, so a restyle is one file. Only text that grows with what holds it (map tiles, sunburst labels) picks its own size.

- **Display** (heavy 38px): the one big total in a results header ("306 GB", "37.6 GB"), followed by its place in semibold 19 ("in sam", "to clear").
- **Headline** (heavy 40px): the first page's title, which counts while scanning.
- **Title** (bold 19px): dialog titles.
- **Section** (bold 17px, sentence case): "Just scan Home", "Recent". No capitals labels anywhere.
- **Body** (regular 14–15px): ledes, hints, meta lines in `text_muted`.
- **Row** (medium 14px, semibold for folders and projects): folder panel rows; sizes medium 13 right-aligned.
- **Button** (semibold 14px).
- **Small** (regular 11.5–13px): legend labels, tile captions, the line under a name.

## Layout

A fixed desktop frame: the top bar (56px, on the ground; on macOS the window buttons sit in it, content starts after them), the work area, and the Cleanup bar (68px, `CLEANUP_BAR_HEIGHT`) once there is a scan.

Once there are results, the work area is two columns separated and inset by `PANEL_GAP` 16px, built with `frame::side_panel`, `frame::details_strip`, `frame::main_panel` and `frame::main_header`:
- **Left, the folder panel** (default 330px, resizable from 280–290px): the scan's folders (Dustpanda Disk) or the projects (Dustpanda Dev), with the details strip under them. Dustpanda Apps has no first page: its left panel is always the app list (Installed / Already removed, a search field, "Choose all", installed apps oldest first, removed ones largest first), with the details strip under it.
- **Right:** the results header (78px) over the map.

Before that, Dustpanda Disk and Dustpanda Dev use the whole work area (`frame::whole_panel`) for the first page, which stays while a new scan runs (see The first page).

Spacing from `theme::style`: item spacing 8×6px, button padding 16×8px, `CONTROL_HEIGHT` 36px. Folder rows are 28px, indented 16px per level.

Edges come from `theme::space`, never a number picked on the spot:
- `INSET` 16: from a pane's edge to what is in it (titles, fields, buttons, a row's first icon and last figure), the ends of the Cleanup bar, and around banners.
- `ROW_INSET` 8, then `ROW_PADDING` 8: a row's highlight, then its contents, which land on `INSET`.
- `CHART_INSET` 8: around a chart that fills its pane.
- `DIALOG_INSET` 24 and `FLOAT_INSET` 24: inside dialogs, and around toasts.
- `ICON_BUTTON_SLACK` 10: a pane's last icon button moves this far out, so its icon and not its square lines up.

## Elevation & Depth

Flat, with tone doing the work: ground, panel, sunk. Only things floating over the app get shadows, set once in `theme::style`:
- **Popup shadow** (0 12px, blur 32, black α36): menus.
- **Window shadow** (0 24px, blur 64, black α56): dialogs.
- **Backdrop** (`theme::backdrop`): navy α90 in Daylight, black α150 in Ember.

## Motion

Little moves: button tints, the spinner, the scanning strip, and the question box answering that it was chosen (under The first page). macOS's Reduce Motion is followed as it changes (`kit::motion::reduced`): tints switch at once and the strip stands still, while counts and spinners keep saying that work goes on. Anything new that moves on its own asks `reduced` first.

## Shapes

Corners are the same in both themes (`theme::radius`): `CONTROL` 6, `PANEL` 6, `DIALOG` 10, and square map tiles (`TILE`). Buttons draw a 1px outline. Icons are drawn line art on a 16px grid (`kit::widgets::icons::Icon`), never glyphs or emoji.

## Components

Where they live:
- `crates/ui/src/widgets/`: one file per component, all used as `kit::widgets::*`: `button`, `menu`, `search_input`, `segmented`, `checkbox`, `chip`, `rows`, `link`, `breadcrumbs`, `toast`, `nav_tile`, `total_tab`, `places`, `legend`, `meter`, `command_box`, `state` (empty and waiting), `pill`, `list`, `disclosure` and `icons`.
- `crates/ui/src/focus.rs`, `motion.rs`, `shortcuts.rs`, `a11y.rs`: the focus ring, Reduce Motion, the shortcuts with their macOS menus, and what a screen reader hears.
- `crates/ui/src/theme/`: colors, `text` roles and `space`.
- `crates/ui/src/frame.rs`: the top bar, the Cleanup bar, rounded panels, banners, and the edge that resizes a pane (`resize_edge`).
- `crates/flows`: what every app shares: the Cleanup bar's contents, the review and "Delete permanently?" dialogs, Settings, the Full Disk Access help, the first page and when toasts show. They report `flows::Event`s; apps describe items through `flows::Marks` (chart color, an optional note, an optional display name).

### Buttons
- **`Kind::Normal`:** outlined in `border_strong`, panel fill in Daylight, clear in Ember.
- **`Kind::Primary` / `Kind::Accent`:** solid act color. One per area: "Scan", "Add to Cleanup", "Review & Move to Trash…", "Move to Trash".
- **`Kind::AccentOutline`:** outlined, for the undo of a Primary ("Remove from Cleanup").
- **`Kind::DangerOutline` / `Kind::Danger`:** permanent delete only.
- **Split button:** outlined, with a divider before the chevron ("Scan Folder…" ▾).
- **Icon button:** 36px square, ink icon; its label is the tooltip and accessible name.
- **Hover (every button):** outlined and clear buttons, icon buttons and switch segments take a tint of the text color (10%, 16% held down) and a darker outline; solid buttons shift 14% toward their own text color (24% held down). One rule in `widgets::colors` and `widgets::hover_tint`.
- **Pointer:** everything that can be clicked shows the pointing hand and changes on hover; something disabled does neither. The kit's components do this themselves.
- **Text can be selected and copied** (⌘C) wherever it is a plain label: paths, details, the AI helper's answers. Buttons, rows, tiles and the map paint their own text and stay plain click targets.
- **Toasts:** bottom right, 24px in from the window's right edge and above the Cleanup bar, or the window's bottom edge while there is no bar (the first page), stacking upward: short messages (`ToastKind::Done` in `success` when something was done, `ToastKind::Note` for the rest), and a spinner while items move to the Trash or are deleted. With the AI helper open they float left of it, never over it.
- **⌘ click** (Ctrl elsewhere) on a list row or a chart's tile puts the item in Cleanup, or takes it back out, without selecting it (`widgets::command_clicked`). What the system or the person's account depends on is refused with a toast that says why.

### Keyboard, menus and screen readers
- **Lists** (`widgets::list`): a list is one Tab stop. ↑ ↓ Home and End move the selection, → ← open and fold a row (← on a folded one goes to its parent), Return shows it in the chart, Space puts it in Cleanup or takes it out. Every arrow that folds is a `widgets::disclosure`.
- **Shortcuts** (`kit::shortcuts`): ⌘, Settings, ⌘O choose, ⌘R scan again, ⌘F search, ⌘[ and ⌘] back and forward, ⌘1 to ⌘3 the hub's sections. On macOS each is also in the menu bar (`install_menus`), and the app does the same thing either way. None works behind a dialog or steals keys from a text field.
- **Charts** are named for screen readers with what they show and their largest items (`a11y::name_chart`). They are not Tab stops: the list beside a chart holds the same items.
- **Toasts and banners** are read out when they appear (`a11y::announce`).

### Appearance
Settings offers three cards: Daylight, Ember, and Match System, which follows macOS's light or dark (`theme::ThemeChoice`). Ember is the default.

Under them, a part each for the AI helper (while it is on), protected folders and, in Dustpanda itself, Updates: the version (`kit::frame::release`) and "Check for Updates". On macOS the button gets a newer version from GitHub (`flows::update`), only ever when pressed; the text above it says how far it is, and the button is off meanwhile. Once the version is ready the button turns Primary, "Update and Reopen": the app never closes by itself, as that would lose scans and the Cleanup list, and quitting installs the update too. Where the app can't replace itself, the button opens the releases page in the browser. The title and Close stay in place, and the parts scroll when the window is too low for them, 16px from its edges.

### Menus
`menu::dropdown` under a button, `menu::context` on a right-click (232px). A 1px line around it (`border` in Ember, `border_strong` in Daylight). 6px around the items; an item is 32px (44 with a second line), 10px inside, with an icon before its name; one choice of several has no icon, so its name starts level with the heading, and a tick at the right end when chosen; and an optional figure or shortcut at the right. `heading` (medium 11, faint) and `separator` divide groups. The hovered or focused item takes `hover`; the only `danger` item is deleting permanently. `submenu` is an item that opens a menu of its own beside this one, with what is chosen there and an arrow at its right end; its last row is level with the item.

### Search fields
`search_input`: 32px, `sunk`, a magnifier, one line of text centered in the field, × once something is typed, an accent ring while typing.

### Segmented controls
A `sunk` well (Ember: `hover`) with the chosen option filled in the act color: "Map / Sunburst", "Oldest / Biggest".

### Folder panel rows
28px rows, 8px inset, `radius::CONTROL` corners; `selection` fill when selected, `hover` on hover. Anatomy: chevron, then a tick box (things that can go to Cleanup) or an icon (folders) or a size swatch (files), the name, and the size right-aligned. Dustpanda Dev projects add how long untouched ("11 mo") and an age swatch before the size. The tick box is checked when the item is in Cleanup, dashed when part of a project is. Dustpanda Apps' "Choose all" (`widgets::tick_box_with_text`) stands over the apps' tick boxes, with the number of apps at the right: it is about the apps listed now (the tab and the search), dashed when only some are in Cleanup, when a click adds the rest. It leaves out the app that is running it and the apps macOS protects (Safari). Dustpanda Dev's Tool caches tab groups its tools under section rows (`caption_strong`, muted, with the section's size; click to fold): "Download and build caches", "Containers and simulators", "AI models". A row a tool clears with its own command shows a terminal icon before its size; a kept row shows a lock where the tick box would be, muted text and "kept", and can't be ticked.

### Details strip
Under the folder panel's list: the selected name and size (bold 16), one or two muted lines (why it is blocked, how it comes back, where it is), Reveal and Copy Path, then a full-width "Add to Cleanup" (Primary) or "Remove from Cleanup" (outline). With nothing selected it describes the scan itself. Dustpanda Dev says an AI model's "Comes back only by downloading it again (4.1 GB)" in `caution` semibold, and under a command item puts "Cleared with Docker’s command" (`caption_strong`, muted) over a 28px `sunk` box with a terminal icon and the command in mono 12. Tool items have no folder, so they show no Reveal or Copy Path; kept items have no Add button.

### Results header
The display total and its place, a meta line (files · free space, or folders in projects · share of the scan) with the hidden space of a whole disk (or else the locked folders) as an underlined link, and the ramp legend on the right when there is room (`LEGEND_HEIGHT` 44).

### App icons in Dustpanda Apps
Apps show their own icon, read from the bundle beside the window. Until it is read, or when there is none, a letter tile stands in; a removed app keeps an outlined letter tile, since the app itself is gone.

### Hidden and locked

Scanning a whole disk ends the folder list with **Hidden space**: what macOS says is in use, minus what the folders add up to. It has no size color. It is hatched (`widgets::paint_hatch`, and `paint_hatch_swatch` at icon size), counts in the total, can't go to Cleanup, and its details offer only "See What's in It".

A folder that could not be opened has a lock, a muted name, no size, and a badge that says who could open it: "Needs access" (caution), "May need access", "Administrator only", "Locked by macOS" or "Could not be read" (all muted). The banner counts only the first kind.

### Charts
- **Map (both apps):** squarified tiles in their ramp color with name, size (heavy 20 on big tiles) and a caption. Dustpanda Disk frames folders two levels deep with a header line (name and size) and fills files and deeper folders. Dustpanda Dev shows projects, or with one open, its build folders; on its Tool caches tab, one tile per tool ("Gradle", "2 caches · 2 years ago"), or with one open, its caches. With no tool open, the Tool caches map is cut into one band per section, each under a 22px label (section name, size, "+ 1.2 GB kept"), sized by what it holds but never under 30px. What a tool keeps is a tile of its own beside the tool's: `sunk` fill with 4px diagonal `tm_stripe` hatching every 12px, a `border_strong` outline, a lock before its name and muted text ("Docker volumes", "Kept: holds your data").
- **Dustpanda Dev header tabs:** two side-by-side cards replace the single total: "37.6 GB / in projects" and "32.1 GB / in tool caches" (size heavy 28, label semibold 13), 58px tall, 10px apart. The shown tab has the panel fill and a 2px ring (ink in Daylight, accent in Ember); the other a lighter fill, a 1px `border_strong` outline that darkens on hover, muted text and a › after its label, so it reads as pressable. A facts line sits under them. Both tabs feed the one Cleanup bar; cache chips read "Gradle caches".
- **Shelves (Dustpanda Apps):** six columns, one per age step, each headed by its name and total. Under 88px a column, neighbors share one: three shelves ("This month", "6 months", "A year+"), then two. Every other column stands on a band a little toward the text color (5% in Daylight, 6% in Ember), from its heading to its floor, so neighbors are easy to tell apart. Each app is a block in its age color, as tall as the space it takes, stacked largest at the bottom; one scale serves every shelf, with a 28px floor so a small app stays readable. A shelf with no room folds its smallest apps into one "N more" block. Tall blocks show name, size (bold 18) and "X in Library"; short ones "Name · size".
- **Ring (Dustpanda Apps, one app opened):** a donut of the app's pieces in its age color, sized by space, the app itself first from the top; pieces left out are drawn in `track`, with slices of 3% or more labeled outside. The middle holds the app's icon, total and name. Beside it, "What goes with X": every piece with a tick box (the app itself always goes), its folder, its size and a "Password" tag for items in /Library. While the app runs, a caution banner ("X is open … Quit it first") with a Quit button sits under both.
- **Sunburst (Dustpanda Disk):** folders in `folder_ring` neutrals, files in size colors, names turned along their arcs, the total in the hole.
- **In Cleanup:** a `got` outline and a 16px tick badge in the corner.
- **Selected:** a 3px ink ring with a hairline inside it.
- Clicking a folder in the folder panel opens it in the map; Back and Forward walk that history; the breadcrumbs in the top bar name where the map is.

### Cleanup bar
"Cleanup" (bold 16), then either the app's hint or the chips (each filled with its item's chart color: name, size, ×), then the count and total (heavy 26) and "Review & Move to Trash…" (Primary, 40px). No "free after" figure: moving to the Trash frees nothing until the Trash is emptied. When Cleanup holds an item a tool clears itself, Dustpanda Dev's button reads "Review & Clear…" and the review's "Clear" (or "Clear & Move to Trash" when files go too), and the review's heading says whose command runs and that it can't be undone. Items that share a name start with the folder they are in ("weather-app/node_modules"), further back while still the same; so do the rows of the review and of the AI helper's suggestions (`flows::names`).

### The first page
The same in Dustpanda Disk and Dustpanda Dev (`flows::first_page`); each app gives it its words and figures. One centered column, 800px at most and at least 16px from the edges, that stays while the scan runs. Top to bottom: title, lede, places, the Scan row, the question box, Recent. 8 to 16px inside a part, 32px after the lede, 48px before Recent. It starts 76px down, or 40px in a small window.
- **Title:** what is known of the chosen place: "Macintosh HD is 78% full", "Home takes up 306 GB", or "What’s filling Projects?" before its first scan. In Dev, what the last scan found: "Home has 69.7 GB to clear", "Projects has nothing to clear", or "What can you clear in Home?". Home's figure counts the tool caches in it; a projects folder's doesn't. One line, cut with "…".
- **Places (`place_picker`):** 60px buttons 8px apart, equally wide, four to a line and at least 190px each: icon, name (bold 15) and one figure ("214 GB free", "306 GB, today", "Not scanned yet"). The disks, Home, a folder the person chose or dropped, then a dashed "Another folder…". The chosen one has the panel fill and a 2px ring (ink in Daylight, accent in Ember). Dev has Home, `~/Developer` when it exists ("37.6 GB to clear, today") and the same last two. The first one is chosen at first: the startup disk, or Home in Dev. Choosing never scans.
- **Scan row:** 44px, on open ground so it never reads as a field: "Just scan Macintosh HD" (bold 17), "No AI" (14, muted), and a 96px "Scan" at the column's right edge. It is Primary until a question is typed; then it is outlined, says "Without your question", and the box's button leads.
- **Question box (`ask_box`):** the only boxed part. The sparkle, the field (regular 18, "Or ask Claude about it"), × once typed, and "Scan & Ask" (at least 96px; "Ask" while a scan already runs), flat and muted until there is a question, when it eases into the main button (180ms). It is where the eye should land: a fill nearer than a panel (`Palette::field`), an edge a step stronger than other boxes', and the sparkle in the accent; no shadow. The edge brightens under the pointer. When it is chosen, a 2px accent line starts at the sparkle and runs both ways around the box until its ends meet in the far corner (320ms, settling); leaving, it fades in 100ms. With Reduce Motion all of it changes at once. A question that waits is flat: a panel fill. Return asks. Once the helper is on, the field grows with the text and a line under it has the model menu and "Scans first, then answers. Never sends what’s in your files." Under the box, "Try" and three ready-made questions as links, which only fill it in.
- **The first question:** one line, and the button says "Turn On and Ask". Under it, `helper::terms` takes the examples' place in the same space, so typing moves nothing. Nothing is turned on by typing, only by that button.
- **Signed out** (`helper::signed_out`, known only once the helper is on): the box's place says so, with "Copy Command" and "Check Again".
- **Without Claude Code** there is no box, and the row just says "Scan Macintosh HD". Under Recent: "Have Claude Code? It can answer questions about a scan. Set It Up". Whether it is installed is only looked up, never run, before the helper is on.
- **Recent:** folders scanned before that have no button of their own; the whole part is left out when there are none. Help with protected folders is not on this page; it is in Settings and in the notice after a scan that couldn't read some.
- **After "Scan & Ask":** the question waits in the box and is sent once the results are shown, with the helper's panel open. Cancelling puts it back; turning the helper off in Settings meanwhile drops it.

### Scanning
A new scan runs on the first page, and nothing moves: every part keeps its place and size.
- **Title and lede** become "184 GB found in Macintosh HD" (in Dev "184 GB checked in Home", as what can go is only known at the end) and the files, folders, time and what couldn't be read (15px, figures bold).
- **The Scan row** becomes the strip (`scan_strip`, 28px tall), with an outlined "Cancel" where Scan was.
- **The other places and Recent** step back to 65% and can't be used. The folder of a recent scan, which has no button, takes "Another folder…"'s place until it is done.
- **The question box** still takes a question: "Ask something while it scans", "Answers after the scan". One that waits shows with × to take it back, and "Claude answers this when the scan is done".

### App icons
One drawing for every app: an 824px square with 185px corners on a 1024px canvas, flat, with no gradients or shadows. A white dustpan is the panda's face, seen from the front: its handle leaves at the top, between the ears, and its edge is three stripes. A few specks of dust lie under it. The colors are the Ember ramp: ground `#ffd439`, the same yellow as the buttons; ears, handle, eyes, nose and mouth `#34205a`; inside the ears `#a1326f`; stripes `#f58b33`, `#a1326f` and `#642578`. Dustpanda has the panda alone. The others add a dark badge (`#1e1529`) at the lower right that says which app it is: the sunburst for Dustpanda Disk, a `>_` prompt for Dustpanda Dev, four app tiles for Dustpanda Apps. `apps/*/assets/icons/icon.svg` is the source; PNG, ICNS and ICO are rendered from it. At 32 and 48 px (`32x32.png`, and those entries of the ICNS and ICO) they use `icon-small.svg` instead: one stripe, no mouth, no dust, and a simpler badge. At 16 px they use `icon-tiny.svg`: the same with a bigger badge. The apps no longer draw the mark in code. In pictures the name is set in lowercase Rubik Black, `dustpanda`; in text it is Dustpanda.

### AI helper
A pane on the right, 360px until its left edge is dragged (320 to 640px, always leaving 600 for the screen; remembered), in the window's panel gap (Panels) or flush (Card). The top bar's "AI Helper" button (sparkle icon: three filled four-pointed stars) toggles it, filled accent while open; it shows once there are results. Settings has "Turn Off AI Helper" while it is on. Header (48px): sparkle, "AI helper" (bold 15), then on the right New Chat (`small_icon_button`, 28px, a pencil on a sheet; only once the chat has something in it) and Close, over a hairline. No chat history: a chat is about one scan, and nothing is saved. Before it is turned on: "Ask about this scan" (heavy 24), a lede, three fact rows on sunk, then "Turn On AI Helper" (Primary) and "Not Now". Setup states are one notice each (icon, bold line, muted line, Check Again): looking for Claude Code (spinner), not installed (names Claude Code, with a "Get Claude Code" link), not signed in (lock, the `claude` command with Copy), didn't answer. The chat: the person's questions in sunk bubbles on the right (at most 85% wide), their lines starting at the left, answers as plain text (regular 14) with paths, names and commands set as code (`widgets::code_text`: medium 13 on a 10% ink tint; Claude is told to put them in backticks; the full path of something in the scan is a link, `widgets::code_text_with_links`: underlined, thicker on hover, "Open in the map", which shows a folder, a file selected in its folder, or the project or app it belongs to), the same without links in a suggestion's reasons, what it looked at in a row folded into one muted line (`widgets::steps`: a magnifying glass, "Looked at 4 things", an arrow; a click opens a sunk box listing each step with a check; while it works a spinner and the latest step; a single step is only its line), problems in caution 13, "Thinking…" with a spinner. While it waits, that line says why when it knows: "Claude is busy. Trying again…", "Can’t reach Claude…", "Still thinking. You can stop it and ask again." after 30 seconds, "Stopping…". A suggestion is a bordered card: "Suggested to clear" (bold 13) with an "Untick All" or "Tick All" link (12) at the right, a row per item (checkbox, name medium 13, size right, reason muted 12, then "Check first" or a warning in caution 12), then a full-width Primary "Add N to Cleanup · size". Only what Claude calls safe, and can be undone, starts ticked; at most 20 items; what is inside another ticked item counts once. When the person named an amount of space ("Free 20 GB"), the card has a goal under its title: "Goal: 20 GB · 14.2 GB ticked · 5.8 GB to go" (small 13), or "goal reached", over a 4px accent meter that follows the ticks; in caution, "Everything here adds up to…, less than your goal." when it does; the safe items come first, the biggest first among each; and over the button "What goes to the Trash takes up space until you empty it." (muted 12), then what is left again, "5.8 GB to go" or "Goal reached" (label), in sight when the top of a long card isn't. Once used, the button gives way to "Added to Cleanup", or "Added 1 of 2 to Cleanup" when some were refused; if all were, the card stays open. The question box: a 1px strong-border field, 12px inside and between its rows, holding, top to bottom, the chips it points at, the question (one row, growing), then "Add a file or folder" (`small_icon_button`, 32px, the @ icon) at the left and the 32px accent Send square (arrow up; sunk when empty) at the right; while an answer is written its place is taken by Stop (a filled square), which keeps the chat. Enter sends and Shift+Enter breaks the line; chips it was pointed at with alone can be sent. The first chip is what the person has open (a folder, a project, an app), unless that is all of the scan: it follows what they open, its tooltip starts "You have this open.", and its × keeps it off until something else is open. It is always seen before it is sent, never sent alone, and goes with one question. Under it "Never sends what’s in your files." (faint 12) at the left, and at the right the model and effort (`menu_button`: "Opus" medium 13, "Medium" muted, an arrow; the tooltip has the version). The model Claude Code picks by itself goes by its own name, never "Default": Claude Code is asked for its list once, after the sign-in check; until it says, the name is "Claude". The text ends where the box does. In a panel too narrow for both, the line about what is sent goes below. The menu opens upward: "Model" with Haiku, Sonnet, Opus and Fable, each with its version, then the `submenu` Effort with Low, Medium (at first), High, Extra high and Max. Both are remembered and count from the next question on, in the same chat. If Claude Code refuses one, the chat says why and the choice goes back.

**Pointing at items.** A chip (`kit::widgets::chip`, 26px, sunk, radius 6): a folder or file icon (muted 14), the name (semibold 13, cut at 150px), the size (12 muted; while measuring a spinner, then the size counted so far beside it; "1.2 GB+" when measuring stopped at its limit; or "Can't read"), and an ×. Its tooltip is the path with home as ~; outside the scan it starts "Not in this scan: Dustpanda measured it apart." Send waits while anything is measured. A sent question shows its chips, without ×, right-aligned over its bubble. Ways in: "Ask AI Helper About This" in every item's right-click menu (Dustpanda Disk's list and map, Dustpanda Dev's and Dustpanda Apps' rows; `flows::helper::ask_menu` gives rows without a menu one that holds only it), which opens the panel; and the picker above "Add a file or folder": a search field ("Search this scan"), "Biggest in this scan" or "In this scan" with up to 8 two-line rows (`menu::Item` with a detail: icon, name medium 13, size right, the folder it is in faint 12), then "Anywhere on this Mac" with Choose a File… and Choose a Folder… (the Finder panel). Something outside the scan is measured apart (`sweep` scanner), one at a time and for at most 20 seconds, after which it settles for "at least" what it counted, and only its name, size, date and biggest contents reach Claude Code; it can be talked about, never suggested. Suggested items are marked until added or the chat is cleared: a dashed accent outline (2px, 6 on 4 off) on Dustpanda Disk's map and sunburst, and the sparkle in the accent color beside the size swatch on Dustpanda Dev's and Dustpanda Apps' rows.

## Do's and Don'ts

### Do:
- **Do** build every new family app on `kit` and `flows`: `theme::install(ctx)` at startup, `theme::palette_in(ui)` for colors, `widgets::*` for controls, `Icon` for icons, `kit::format` for sizes, counts and times.
- **Do** call `theme::shell(ui)` first inside the Cleanup bar so its contents take the bar palette.
- **Do** color a chart by one ramp and show its legend; describe items to the shared flows with `flows::Marks`.
- **Do** keep the folder panel on the left and the details strip under it, and leave the panel out while there is nothing to list.
- **Do** read corners from `theme::radius` (`CONTROL`, `PANEL`, `DIALOG`, `TILE`).
- **Do** add a contrast test in `themes.rs` for any new palette field.

### Don't:
- **Don't** add category colors, numbered plates or a "Color by" switch; they were removed on purpose.
- **Don't** restyle locally: no app-specific palettes, fonts, radii or button drawing. Extend `kit` instead.
- **Don't** pick a margin by eye: use `theme::space`.
- **Don't** use `danger` for anything but permanent delete.
- **Don't** show a figure promising space an action does not free.
- **Don't** toast what the Cleanup bar already shows (an item going in or out).
- **Don't** end an error at what went wrong: say what to do next, and keep the system's own words last, in brackets.
- **Don't** write "Dustpanda Disk", "Dev" or "Apps" inside a screen: the hub shows the same screens, so they say "Dustpanda". Where macOS lists the app by name (Full Disk Access), use `frame::app_name`.
- **Don't** read the disk, `ps` or a bundle while drawing: use `flows::Watch` or a thread.
- **Don't** put shadows on panels, rows, buttons or tiles.
- **Don't** use capitals labels or decorative eyebrows; section labels are bold sentence case.
- **Don't** use glyph or emoji icons; add a drawn icon to `Icon`.
