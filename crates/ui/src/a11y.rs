//! What a screen reader hears where the pixels say it all: charts, and messages that
//! come up on their own.

use egui::{Response, Role, WidgetInfo};

/// Names a chart, and says what it shows in a sentence. A chart is a picture to a screen
/// reader, and the list beside it holds the same items one by one.
pub fn name_chart(response: &Response, summary: impl Into<String>) {
    let summary = summary.into();
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, &summary));
}

/// Has a message read out when it shows up or changes, without waiting to be found.
pub fn announce(response: &Response) {
    response.ctx.accesskit_node_builder(response.id, |node| {
        node.set_live(egui::accesskit::Live::Polite);
    });
}

/// "Movies 1.2 GB, Music 300 MB, Downloads 90 MB, and 4 more": a chart's largest items in
/// words. `items` come largest first; `count` is how many there are.
pub fn largest(items: impl Iterator<Item = (String, u64)>, count: usize) -> String {
    const SAID: usize = 5;
    let mut said: Vec<String> = items
        .take(SAID)
        .map(|(name, size)| format!("{name} {}", crate::format::bytes(size)))
        .collect();
    if count > SAID {
        said.push(format!(
            "and {} more",
            crate::format::count((count - SAID) as u64)
        ));
    }
    said.join(", ")
}

#[cfg(test)]
mod tests {
    use super::largest;

    #[test]
    fn a_chart_names_its_largest_items_and_counts_the_rest() {
        let items = |n: u64| (0..n).map(|i| (format!("f{i}"), 2_000 - i));
        assert_eq!(largest(items(2), 2), "f0 2.0 KB, f1 2.0 KB");
        assert!(largest(items(7), 7).ends_with("f4 2.0 KB, and 2 more"));
    }
}
