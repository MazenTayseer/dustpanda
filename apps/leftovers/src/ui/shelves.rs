//! The map of every app: a shelf for each age step, from "This week" to "2 years+".
//! Each app is a block on its shelf, as tall as the space it takes (with a floor so a
//! small one stays readable), largest at the bottom, in its age color.

use super::screen::{Action, Selected, Shown};
use crate::inventory::Entry;
use eframe::egui::{self, Align2, Rect, Sense, Ui, pos2, vec2};
use kit::format;
use kit::theme::{self, AGE_STEPS};
use kit::widgets;

/// How tall a shelf's label is.
const LABEL_HEIGHT: f32 = 28.0;
/// The smallest block, so its name stays readable.
const MIN_BLOCK: f32 = 28.0;
const GAP: f32 = 6.0;

/// The shelves, filling the space they are given.
pub fn shelves(ui: &mut Ui, shown: &Shown, actions: &mut Vec<Action>) {
    let p = shown.palette;
    let area = ui.max_rect();
    ui.allocate_rect(area, Sense::hover());
    let bands = bands(area.width());
    let mut by_age: Vec<Vec<&Entry>> = vec![Vec::new(); bands.len()];
    for entry in shown.apps() {
        let step = shown.age_step(entry);
        let band = bands.iter().position(|(last, _)| step <= *last);
        by_age[band.unwrap_or(bands.len() - 1)].push(entry);
    }
    for shelf in &mut by_age {
        shelf.sort_by_key(|e| std::cmp::Reverse(shown.size(e)));
    }
    let sizes: Vec<Vec<u64>> = by_age
        .iter()
        .map(|shelf| shelf.iter().map(|e| shown.size(e)).collect())
        .collect();
    let blocks_height = area.height() - LABEL_HEIGHT - 4.0 - GAP;
    let stacks = stack(&sizes, blocks_height, MIN_BLOCK, GAP);
    let band_width = area.width() / bands.len() as f32;

    for (step, (shelf, stack)) in by_age.iter().zip(&stacks).enumerate() {
        let left = area.left() + step as f32 * band_width;
        let band = Rect::from_min_size(pos2(left, area.top()), vec2(band_width, area.height()));
        // Every other shelf on a slightly different shade, so each reads as one column
        // from its name down to its floor.
        if step % 2 == 0 {
            ui.painter()
                .rect_filled(band, theme::radius::CONTROL, band_color(p));
        }
        let column = Rect::from_min_max(
            pos2(band.left() + GAP, band.top()),
            pos2(band.right() - GAP, band.bottom() - GAP),
        );
        // The shelf's age and its total.
        let painter = ui.painter();
        let total: u64 = sizes[step].iter().sum();
        let total_text = if shelf.is_empty() {
            "None".to_string()
        } else {
            format::bytes(total)
        };
        let total = painter.text(
            pos2(column.right() - 2.0, column.top() + 12.0),
            Align2::RIGHT_CENTER,
            total_text,
            theme::text::caption(),
            p.text_muted,
        );
        let label = widgets::text_line(
            painter,
            bands[step].1,
            theme::text::small_strong(),
            p.text,
            total.left() - column.left() - 8.0,
        );
        painter.galley(
            pos2(
                column.left() + 2.0,
                column.top() + 12.0 - label.size().y / 2.0,
            ),
            label,
            p.text,
        );

        let floor = column.bottom();
        if shelf.is_empty() {
            painter.hline(
                column.x_range(),
                floor - 1.0,
                egui::Stroke::new(2.0, p.border),
            );
            continue;
        }
        // Largest at the bottom, stacked upward.
        let mut bottom = floor;
        for (i, &height) in stack.heights.iter().enumerate() {
            let rect = Rect::from_min_max(
                pos2(column.left(), bottom - height),
                pos2(column.right(), bottom),
            );
            bottom = rect.top() - GAP;
            match shelf.get(i).filter(|_| i < stack.shown) {
                Some(entry) => block(ui, shown, entry, rect, actions),
                None => more(ui, shown, &shelf[stack.shown..], rect, p.age[bands[step].0]),
            }
        }
    }
}

/// The narrowest a shelf gets before neighbors share one: room for its age, its total and
/// the start of an app's name.
const MIN_BAND: f32 = 88.0;

/// The shelves that fit in `width`, newest first: the last age step on each, and its name.
fn bands(width: f32) -> Vec<(usize, &'static str)> {
    if width >= 6.0 * MIN_BAND {
        (0..6).map(|step| (step, AGE_STEPS[step])).collect()
    } else if width >= 3.0 * MIN_BAND {
        vec![(1, "This month"), (3, "6 months"), (5, "A year+")]
    } else {
        vec![(3, "6 months"), (5, "A year+")]
    }
}

/// The shade behind every other shelf: the panel's own color, a little toward the text's.
fn band_color(p: &theme::Palette) -> egui::Color32 {
    theme::mix(p.bg, p.text, if p.dark { 0.06 } else { 0.05 })
}

/// One app's block: its name and size, and how much of it is in the Library when there
/// is room. Selecting is a click, taking it apart a double-click.
fn block(ui: &mut Ui, shown: &Shown, entry: &Entry, rect: Rect, actions: &mut Vec<Action>) {
    let Some(anchor) = entry.anchor() else {
        return;
    };
    let p = shown.palette;
    let fill = shown.color(entry);
    let ink = p.ink_on(fill);
    let response = ui
        .interact(rect, ui.scope_id().with(("block", anchor)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!(
            "{} · {}. Double-click to see everything it keeps.",
            entry.name,
            format::bytes(shown.size(entry))
        ));
    let selected = shown.view.selected == Some(Selected::App(anchor));
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, selected, &entry.name)
    });
    let painter = ui.painter();
    let radius = theme::radius::TILE;
    painter.rect_filled(rect, radius, fill);
    if response.hovered() {
        painter.rect_filled(rect, radius, ink.gamma_multiply(0.08));
    }
    if selected {
        painter.rect_stroke(
            rect,
            radius,
            egui::Stroke::new(2.5, p.text),
            egui::StrokeKind::Inside,
        );
        painter.rect_stroke(
            rect.shrink(2.5),
            radius,
            egui::Stroke::new(1.5, p.bg),
            egui::StrokeKind::Inside,
        );
    }
    let inner = rect.shrink2(vec2(9.0, 7.0));
    let size = format::bytes(shown.size(entry));
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    if rect.height() >= 74.0 && rect.width() >= 90.0 {
        let name = widgets::text_line(
            &painter,
            &entry.name,
            theme::text::small_strong(),
            ink,
            inner.width(),
        );
        let name_height = name.size().y;
        painter.galley(inner.left_top(), name, ink);
        let big = painter.text(
            pos2(inner.left(), inner.top() + name_height + 1.0),
            Align2::LEFT_TOP,
            size,
            theme::bold(18.0),
            ink,
        );
        let library = entry.library_size(&shown.inventory.tree);
        let line = if shown.is_removed(entry) {
            format::plural(entry.pieces.len() as u64, "place")
        } else {
            format!("{} in Library", format::bytes(library))
        };
        if rect.height() >= 96.0 {
            let line =
                widgets::text_line(&painter, &line, theme::text::caption(), ink, inner.width());
            painter.galley(pos2(inner.left(), big.bottom() + 3.0), line, ink);
        }
    } else {
        let text = format!("{} · {size}", entry.name);
        let line = widgets::text_line(
            &painter,
            &text,
            theme::text::caption_strong(),
            ink,
            inner.width() - 20.0,
        );
        let height = line.size().y;
        painter.galley(
            pos2(
                inner.left(),
                rect.top() + (rect.height().min(30.0) - height) / 2.0,
            ),
            line,
            ink,
        );
    }
    if shown.collected.contains(&anchor) {
        let badge = Rect::from_min_size(rect.right_bottom() - vec2(22.0, 22.0), vec2(16.0, 16.0));
        widgets::paint_tick_badge(ui.painter(), badge, p);
    }
    if widgets::command_clicked(&response) {
        actions.push(Action::ToggleCleanup(anchor));
    } else if response.double_clicked() {
        actions.push(Action::Open(Some(anchor)));
    } else if response.clicked() {
        actions.push(Action::Select(Selected::App(anchor)));
    }
}

/// The apps a crowded shelf has no room for, as one block; hovering it names them.
fn more(ui: &mut Ui, shown: &Shown, rest: &[&Entry], rect: Rect, fill: egui::Color32) {
    let p = shown.palette;
    let total: u64 = rest.iter().map(|e| shown.size(e)).sum();
    let text = format!("{} more · {}", rest.len(), format::bytes(total));
    let names: Vec<&str> = rest.iter().map(|e| e.name.as_str()).collect();
    ui.interact(
        rect,
        ui.scope_id().with(("more", rect.left() as i32)),
        Sense::hover(),
    )
    .on_hover_text(format!(
        "{}\n\nSearch the list to find one of them.",
        names.join(", ")
    ));
    let painter = ui.painter();
    painter.rect_filled(rect, theme::radius::TILE, fill.gamma_multiply(0.45));
    let ink = p.text;
    let line = widgets::text_line(
        painter,
        &text,
        theme::text::caption_strong(),
        ink,
        rect.width() - 18.0,
    );
    let height = line.size().y;
    painter.galley(
        pos2(
            rect.left() + 9.0,
            rect.top() + (rect.height().min(30.0) - height) / 2.0,
        ),
        line,
        ink,
    );
}

/// How the blocks of one shelf stack.
#[derive(Debug, PartialEq)]
pub struct Stack {
    /// How many of the shelf's apps (largest first) get a block of their own.
    pub shown: usize,
    /// The blocks' heights, largest app first; one more at the end when the rest are
    /// folded into a single "more" block.
    pub heights: Vec<f32>,
}

/// Stacks each shelf's apps (sizes largest first) into `height`, with at least `min` per
/// block and `gap` between blocks. One scale serves every shelf, so equal sizes look equal.
pub fn stack(shelves: &[Vec<u64>], height: f32, min: f32, gap: f32) -> Vec<Stack> {
    // As many blocks as fit at their smallest; a crowded shelf folds the rest into one.
    let room = ((height + gap) / (min + gap)).floor().max(1.0) as usize;
    let folded: Vec<(usize, Vec<u64>)> = shelves
        .iter()
        .map(|sizes| {
            if sizes.len() <= room {
                return (sizes.len(), sizes.clone());
            }
            let shown = room - 1;
            let mut blocks = sizes[..shown].to_vec();
            blocks.push(sizes[shown..].iter().sum());
            (shown, blocks)
        })
        .collect();
    let heights = |scale: f32, blocks: &[u64]| -> Vec<f32> {
        blocks
            .iter()
            .map(|&b| (b as f32 * scale).max(min))
            .collect()
    };
    let fits = |scale: f32| {
        folded.iter().all(|(_, blocks)| {
            let gaps = gap * blocks.len().saturating_sub(1) as f32;
            heights(scale, blocks).iter().sum::<f32>() + gaps <= height + 0.01
        })
    };
    // The largest scale at which every shelf fits (heights only grow with the scale).
    let biggest = folded
        .iter()
        .flat_map(|(_, b)| b)
        .copied()
        .max()
        .unwrap_or(1)
        .max(1);
    let (mut low, mut high) = (0.0f32, height / biggest as f32 * 2.0);
    for _ in 0..60 {
        let middle = (low + high) / 2.0;
        if fits(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    folded
        .into_iter()
        .map(|(shown, blocks)| Stack {
            shown,
            heights: heights(low, &blocks),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn total(stack: &Stack, gap: f32) -> f32 {
        stack.heights.iter().sum::<f32>() + gap * (stack.heights.len().saturating_sub(1)) as f32
    }

    #[test]
    fn a_narrow_map_has_fewer_shelves_with_room_for_every_age() {
        for (width, count) in [(700.0, 6), (400.0, 3), (200.0, 2)] {
            let bands = bands(width);
            assert_eq!(bands.len(), count);
            assert_eq!(bands.last().unwrap().0, AGE_STEPS.len() - 1);
            assert!(width / count as f32 >= MIN_BAND);
        }
    }

    #[test]
    fn blocks_are_as_tall_as_the_space_their_app_takes() {
        let stacks = stack(&[vec![400, 200], vec![100]], 500.0, 10.0, 0.0);
        let s = &stacks[0];
        assert_eq!(s.shown, 2);
        assert!(
            (s.heights[0] - 2.0 * s.heights[1]).abs() < 0.5,
            "{:?}",
            s.heights
        );
        assert!((stacks[1].heights[0] * 2.0 - s.heights[1]).abs() < 0.5);
    }

    #[test]
    fn the_fullest_shelf_fills_the_height() {
        let stacks = stack(&[vec![400, 200], vec![100]], 500.0, 10.0, 6.0);
        assert!(
            (total(&stacks[0], 6.0) - 500.0).abs() < 1.0,
            "{}",
            total(&stacks[0], 6.0)
        );
        assert!(total(&stacks[1], 6.0) < 500.0);
    }

    #[test]
    fn a_small_app_still_gets_a_readable_block() {
        let stacks = stack(&[vec![1_000_000, 10]], 400.0, 28.0, 6.0);
        assert_eq!(stacks[0].heights[1], 28.0);
        assert!(total(&stacks[0], 6.0) <= 400.5);
    }

    #[test]
    fn a_crowded_shelf_folds_its_smallest_apps_into_one_block() {
        let shelf: Vec<u64> = (0..30).map(|i| 1000 - i).collect();
        let stacks = stack(&[shelf], 200.0, 28.0, 6.0);
        let s = &stacks[0];
        // 6 blocks of 28 with 5 gaps of 6 take 198 of the 200: 5 apps and the "more" block.
        assert_eq!(s.shown, 5);
        assert_eq!(s.heights.len(), 6);
        assert!(total(s, 6.0) <= 200.5);
    }

    #[test]
    fn an_empty_shelf_has_no_blocks() {
        let stacks = stack(&[vec![], vec![50]], 300.0, 28.0, 6.0);
        assert_eq!(
            stacks[0],
            Stack {
                shown: 0,
                heights: vec![]
            }
        );
    }
}
