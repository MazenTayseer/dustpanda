---
version: 1
slug: "src-ui"
primary_target: "src/ui"
related_targets: []
---

## Scope

The shared look of every Cleaning Kits app (Operate mode), first applied to Disk Sweep's results screen, then welcome, scanning, review and settings. Implemented in egui through the shared theme (later `crates/kit-ui`).

## Audience and job

Everyday Mac users and developers. Scan, find the biggest items, gather them for cleanup, review, move to the Trash. Constraints: egui painting only, bundled fonts, Light and Dark, millions of rows virtualized, no colour-only meaning.

## Direction contract

THESIS: The disk is a sorting yard: everything is sorted into labeled, numbered, colour-coded bins and the user decides what goes out. Refuses the category default of a neutral grey utility with one blue accent.

OWN-WORLD: Slate shell (#22302b) over a concrete work ground (#ecebe6, panels #f8f8f5). Eight bin colours carry file kinds (blue #2a6fdb, green #2f8f4e, yellow #f2c12e, brown #8a5a2b, purple #7b5ea7, teal #1f9aa0, magenta #c2457a, grey #6f7a78); hazard orange #e4572e is reserved for permanent delete and never a data colour. Barlow for text, Barlow Condensed caps for plates and labels, tabular figures. Numbered square label plates (01–08), 4–6px radii, 36px controls, 40px rows, 2px borders.

STORY: The user sees the whole disk sorted into a few named bins, spots the biggest bin at once, drills in, drops items into the blue Trash bin, and sees exactly what will be freed before anything moves.

FIRST VIEWPORT: Slate top bar (back/up, location, Treemap/Sunburst, rescan, Scan Folder). Header: folder name, disk-capacity gauge with free space, 48px total readout right. Left: list with bin plates, size and share meter, detail strip with Reveal and Add to Cleanup. Right: treemap in bin colours with condensed plate labels; selection outlined in ink. Bottom slate tray: blue Trash bin (count, items), dashed orange Delete-permanently bin, total and "free after", Review & Move to Trash.

FORM: Sorting Center, impeccable's pick, position 1 of 7 on the ordered list. seed:d0add3c826669547

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
