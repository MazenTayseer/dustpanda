//! Text with names and paths set as code, marked `like this`.

use crate::theme::{self, Palette};
use egui::text::{LayoutJob, TextFormat};
use egui::{Align, Color32, CursorIcon, FontId, Label, Rect, Sense, Stroke, Ui, WidgetInfo};

/// `text` as a label's job, what stands between backticks set as code (the backticks go).
/// The last one may not have its closing backtick yet, while the text is still arriving.
pub fn code_text(p: &Palette, text: &str, font: FontId, color: Color32) -> LayoutJob {
    let plain = TextFormat {
        valign: Align::Center,
        ..TextFormat::simple(font.clone(), color)
    };
    let code = TextFormat {
        background: theme::mix(p.bg, p.text, 0.10),
        ..TextFormat {
            valign: Align::Center,
            ..TextFormat::simple(theme::mono(font.size - 1.0), color)
        }
    };
    let mut job = LayoutJob::default();
    for (part, is_code) in parts(text) {
        job.append(
            part,
            0.0,
            if is_code { code.clone() } else { plain.clone() },
        );
    }
    job
}

/// Shows `text` as `code_text` does, wrapped, with the code that `is_link` names as links:
/// underlined, `tip` over them. Returns the one that was clicked.
pub fn code_text_with_links(
    ui: &mut Ui,
    text: &str,
    font: FontId,
    is_link: impl Fn(&str) -> bool,
    tip: &str,
) -> Option<String> {
    let p = theme::palette_in(ui);
    let mut job = code_text(p, text, font, p.text);
    job.wrap.max_width = ui.available_width();
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let label = ui.add(Label::new(galley.clone()));
    let mut clicked = None;
    let mut start = 0;
    for (part, is_code) in parts(text) {
        let end = start + part.chars().count();
        if is_code && is_link(part) {
            // A long path goes on in the next row: it is one link all the same.
            let rows: Vec<Rect> = rects(&galley, start, end)
                .into_iter()
                .map(|rect| rect.translate(label.rect.min.to_vec2()))
                .collect();
            let mut hovered = false;
            for (row, rect) in rows.iter().enumerate() {
                let id = label.id.with((start, row));
                let response = ui
                    .interact(*rect, id, Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(tip);
                if row == 0 {
                    response.widget_info(|| WidgetInfo::labeled(egui::Role::Link, true, part));
                }
                hovered |= response.hovered() || response.has_focus();
                if response.clicked() {
                    clicked = Some(part.to_owned());
                }
            }
            for rect in rows {
                let line = Stroke::new(if hovered { 1.5 } else { 1.0 }, p.text);
                ui.painter()
                    .hline(rect.x_range(), rect.bottom() - 0.5, line);
            }
        }
        start = end;
    }
    clicked
}

/// Where the characters from `start` up to `end` are in `galley`, a rectangle a row.
fn rects(galley: &egui::Galley, start: usize, end: usize) -> Vec<Rect> {
    let mut rects = Vec::new();
    let mut at = 0;
    for row in &galley.rows {
        let mut found: Option<Rect> = None;
        for glyph in &row.glyphs {
            if (start..end).contains(&at) {
                let rect = glyph.logical_rect().translate(row.pos.to_vec2());
                found = Some(found.map_or(rect, |found| found.union(rect)));
            }
            at += 1;
        }
        at += usize::from(row.ends_with_newline);
        rects.extend(found);
    }
    rects
}

/// What `text` has set as code.
pub fn code_in(text: &str) -> impl Iterator<Item = &str> {
    let parts = parts(text).into_iter();
    parts.filter_map(|(part, is_code)| is_code.then_some(part))
}

/// The text in pieces, and whether each is code. Code never goes past its line.
fn parts(text: &str) -> Vec<(&str, bool)> {
    let mut parts = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('`') {
        let after = &rest[start + 1..];
        let line = after.find('\n').unwrap_or(after.len());
        let (code, next) = match after[..line].find('`') {
            Some(end) => (&after[..end], &after[end + 1..]),
            None if line == after.len() => (after, ""),
            None => ("", ""),
        };
        if code.is_empty() {
            // Not a pair: the backtick is just a character.
            parts.push((&rest[..=start], false));
            rest = after;
            continue;
        }
        parts.push((&rest[..start], false));
        parts.push((code, true));
        rest = next;
    }
    parts.push((rest, false));
    parts.retain(|(part, _)| !part.is_empty());
    parts
}

#[cfg(test)]
mod tests {
    use super::parts;

    #[test]
    fn what_is_between_backticks_is_code() {
        assert_eq!(
            parts("Clear `~/Library/Caches` and `target`."),
            [
                ("Clear ", false),
                ("~/Library/Caches", true),
                (" and ", false),
                ("target", true),
                (".", false)
            ]
        );
        assert_eq!(parts("Nothing to mark"), [("Nothing to mark", false)]);
        assert_eq!(parts(""), []);
    }

    #[test]
    fn a_backtick_still_open_at_the_end_starts_code() {
        assert_eq!(parts("See `~/Mov"), [("See ", false), ("~/Mov", true)]);
        assert_eq!(parts("See `"), [("See `", false)]);
    }

    #[test]
    fn a_lone_backtick_on_an_earlier_line_stays() {
        assert_eq!(
            parts("A ` here\nand `b`"),
            [("A `", false), (" here\nand ", false), ("b", true)]
        );
    }
}
