//! The spaces every screen shares. Use these for the edges of things, so what is inside
//! one pane lines up with what is inside the next.

/// From a pane's edge to what is in it: titles, fields, buttons, a row's first icon and
/// its last figure. Also the ends of the Cleanup bar, and around a banner.
pub const INSET: f32 = 16.0;
/// From a pane's edge to the highlight behind a row, which then has `ROW_PADDING` inside.
pub const ROW_INSET: f32 = 8.0;
/// From a row's highlight to what is in the row: with `ROW_INSET`, it adds up to `INSET`.
pub const ROW_PADDING: f32 = INSET - ROW_INSET;
/// Around a chart that fills its pane.
pub const CHART_INSET: f32 = 8.0;
/// From a dialog's edge to what is in it.
pub const DIALOG_INSET: f32 = 24.0;
/// Around what floats over the window (toasts).
pub const FLOAT_INSET: f32 = 24.0;
/// How much of an icon button is empty around its icon: a pane's last icon button moves
/// this much past `INSET`, so the icon and not its button lines up with the rest.
pub const ICON_BUTTON_SLACK: f32 = 10.0;
