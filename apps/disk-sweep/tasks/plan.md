# Plan: DiskScope in pure Rust + egui

Replace the Tauri + React app with one Rust crate at the repo root. The scan
engine (scanner, tree, treemap, sunburst, protection, volumes, platform,
file_types) stays; the interface is rewritten in egui under `src/ui/`, keeping
the approved minimal design.

- [x] 1. Restructure: crate at repo root, remove Tauri / React / npm, blank egui window. Existing tests pass.
- [x] 2. Scan session: background scan with progress, cancel, rescan a folder, summary, move to Trash (with protection). Tests first.
- [x] 3. UI shell: theme (Geist, light/dark tokens, file-type colors), sidebar, welcome screen, scanning screen.
- [x] 4. Results: summary header with type bar, folder tree (virtualized rows), selection bar.
- [x] 5. Maps: treemap and sunburst painters with hover, select, zoom; toolbar with back/up/breadcrumbs/view switch.
- [x] 6. Cleanup: collector (with tests for de-duplication), review dialog with protection, context menu, shortcuts.
- [x] 7. The rest: banners and dialogs (errors, Full Disk Access, unreadable), saved settings and recent scans, drag and drop, README; simplify pass.
