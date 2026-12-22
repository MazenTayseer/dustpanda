# Tidybara

Rust + egui apps (Disk, Dev, Apps, and the Tidybara hub) sharing one look. Design rules: DESIGN.md.

- `app/`: the Rust workspace (`apps/`, `crates/`). Run every `cargo` command in there.
- `website/`: the Next.js site. Run every `pnpm` command in there.

## Shared UI lives in kit

- Core components (buttons, icon buttons, switches, banners, empty and waiting states, the screen layout, welcome screen, text styles) are in `kit` (`app/crates/ui`). Use them; don't hand-build them inside an app.
- Need something kit lacks, or that a second app would want? Add it to kit and use it from there. If it emits app actions or needs scan data, put it in `flows` (`app/crates/flows`) instead.
- Text uses `theme::text::*` roles, not `theme::bold(13.0)` and the like. Only text that scales with its container (map tiles) picks its own size.
- Kit widgets return a `Response`, a `bool` or an index; the app turns that into its own `Action`.
- Moving UI into kit should not change how it looks unless that's the point. Compare screenshots before and after (`DEVSWEEP_SCREENSHOTS`, `DISKSWEEP_SCREENSHOTS`, `LEFTOVERS_SCREENSHOTS`, `HUB_SCREENSHOTS`, each set to a folder, when running `cargo test`).
