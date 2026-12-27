//! A scrolling list of rows that the arrow keys move through, as in Finder: Up and Down
//! select, Right and Left open and close, Return shows, Space ticks.

use egui::{self, Key, Modifiers, Ui};

/// What a key asks of the list; the app carries it out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ListKey {
    /// Select this row.
    Select(usize),
    /// Right: open the selected row, or go into it.
    Open,
    /// Left: close the selected row, or go to the one that holds it.
    Close,
    /// Return: show the selected row.
    Show,
    /// Space: tick or untick the selected row.
    Tick,
}

/// A list of `count` rows, each `row_height` tall.
pub struct List {
    /// Tells it apart from other lists.
    pub id: &'static str,
    pub row_height: f32,
    pub count: usize,
    pub selected: Option<usize>,
    /// Scroll to the selected row this frame, when it was selected somewhere else.
    pub reveal: bool,
}

impl List {
    /// Draws the rows in view with `row` and returns what a key asked for. `can_select`
    /// says which rows the arrows stop at.
    pub fn show(
        self,
        ui: &mut Ui,
        can_select: impl Fn(usize) -> bool,
        mut row: impl FnMut(&mut Ui, usize),
    ) -> Option<ListKey> {
        let List {
            id,
            row_height,
            count,
            selected,
            reveal,
        } = self;
        let offset_key = ui.scope_id().with((id, "offset"));
        let reveal_key = ui.scope_id().with((id, "reveal"));
        let moved = ui
            .data_mut(|d| d.remove_temp::<bool>(reveal_key))
            .unwrap_or(false);

        let mut scroll = egui::ScrollArea::vertical().id_salt(id).auto_shrink(false);
        if (reveal || moved)
            && let Some(index) = selected
        {
            let height = ui.available_height();
            let top = index as f32 * row_height;
            let current = ui.data(|d| d.get_temp::<f32>(offset_key)).unwrap_or(0.0);
            // A key moves the list just enough; a jump from elsewhere leaves rows around it.
            let to = if top < current {
                Some(if moved { top } else { top - height / 3.0 })
            } else if top + row_height > current + height - 8.0 {
                Some(if moved {
                    top + row_height - height + 8.0
                } else {
                    top - height / 3.0
                })
            } else {
                None
            };
            if let Some(to) = to {
                scroll = scroll.vertical_scroll_offset(to.max(0.0));
            }
        }
        let output = scroll.show_rows(ui, row_height, count, |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for index in range {
                row(ui, index);
            }
        });
        ui.data_mut(|d| d.insert_temp(offset_key, output.state.clamped_offset().y));

        let key = key(ui, selected, count, can_select);
        // Whatever the key does to the selection, it stays in view.
        if key.is_some() {
            ui.data_mut(|d| d.insert_temp(reveal_key, true));
        }
        key
    }
}

/// The list key pressed this frame. The list has the keys while nothing else does: no
/// control or text field has focus, and no menu or dialog is open.
fn key(
    ui: &Ui,
    selected: Option<usize>,
    count: usize,
    can_select: impl Fn(usize) -> bool,
) -> Option<ListKey> {
    let ctx = ui.ctx();
    let taken = ctx.memory(|m| m.focused().is_some() || m.top_modal_layer().is_some())
        || egui::Popup::is_any_open(ctx);
    if taken {
        return None;
    }
    let pressed = |key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));
    if pressed(Key::ArrowDown) {
        let from = selected.map_or(0, |i| i + 1);
        return (from..count).find(|&i| can_select(i)).map(ListKey::Select);
    }
    if pressed(Key::ArrowUp) {
        let to = selected.unwrap_or(count);
        return (0..to).rfind(|&i| can_select(i)).map(ListKey::Select);
    }
    selected?;
    [
        (Key::ArrowRight, ListKey::Open),
        (Key::ArrowLeft, ListKey::Close),
        (Key::Enter, ListKey::Show),
        (Key::Space, ListKey::Tick),
    ]
    .into_iter()
    .find_map(|(key, asked)| pressed(key).then_some(asked))
}
