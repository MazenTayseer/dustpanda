//! Text with names and paths set as code, marked `like this`.

use crate::theme::{self, Palette};
use egui::text::{LayoutJob, TextFormat};
use egui::{Align, Color32, FontId};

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
