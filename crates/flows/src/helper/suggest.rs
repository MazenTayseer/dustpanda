//! Claude Code's suggestions: what it proposed with `propose_cleanup`, kept to items in
//! the scan, for the person to tick and add to Cleanup.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use sweep::scan::NodeId;

use crate::Picks;

/// One suggestion card.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Suggestion {
    pub items: Vec<Suggested>,
    /// The ticked items went to Cleanup.
    pub added: bool,
}

/// One item on the card.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Suggested {
    pub id: NodeId,
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub reason: String,
    pub ticked: bool,
}

impl Suggestion {
    /// The card for a `propose_cleanup` call: only items found in the scan, as the app
    /// offers them (`Marks::suggest_as`), not in Cleanup yet, each once, everything
    /// ticked. None when nothing is left.
    pub fn from_call(input: &serde_json::Value, picks: &Picks<'_>) -> Option<Suggestion> {
        let mut seen = HashSet::new();
        let mut items: Vec<Suggested> = input["items"]
            .as_array()?
            .iter()
            .filter_map(|item| {
                let asked = picks
                    .tree
                    .find(Path::new(item["path"].as_str()?.trim_end_matches('/')))?;
                let id = picks.marks.suggest_as(asked)?;
                if !seen.insert(id) || picks.collector.items().contains(&id) {
                    return None;
                }
                let path = picks.tree.path(id);
                Some(Suggested {
                    id,
                    name: picks.marks.name(id).unwrap_or_else(|| picks.tree.name(id)),
                    size: size(picks, id),
                    reason: item["reason"]
                        .as_str()
                        .unwrap_or_default()
                        .trim()
                        .to_owned(),
                    path,
                    ticked: true,
                })
            })
            .collect();
        let names = items.iter().map(|item| item.name.clone()).collect();
        let names = crate::names::tell_apart(names, |index| items[index].path.clone());
        for (item, name) in items.iter_mut().zip(names) {
            item.name = name;
        }
        (!items.is_empty()).then_some(Suggestion {
            items,
            added: false,
        })
    }

    /// How many items are ticked, and their size together.
    pub fn ticked(&self) -> (usize, u64) {
        self.items
            .iter()
            .filter(|item| item.ticked)
            .fold((0, 0), |(n, size), item| (n + 1, size + item.size))
    }

    /// Finds the items again after the scan changed; drops those that are gone.
    pub fn relink(&mut self, picks: &Picks<'_>) {
        self.items
            .retain_mut(|item| match picks.tree.find(&item.path) {
                Some(id) => {
                    item.id = id;
                    item.size = size(picks, id);
                    true
                }
                None => false,
            });
    }
}

/// An item's size as the app counts it (an app with everything it keeps).
fn size(picks: &Picks<'_>, id: NodeId) -> u64 {
    picks
        .marks
        .size(id)
        .unwrap_or_else(|| picks.tree.node(id).size)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Collector, Marks};
    use egui::Color32;
    use serde_json::json;
    use sweep::scan::Tree;
    use sweep::scan::scanner::ScannedEntry;

    struct NoMarks;
    impl Marks for NoMarks {
        fn color(&self, _: NodeId) -> Option<Color32> {
            None
        }
    }

    fn sample() -> Tree {
        Tree::from_scan(
            PathBuf::from("/x"),
            ScannedEntry::dir(
                "root",
                vec![
                    ScannedEntry::dir("downloads", vec![ScannedEntry::file("old.zip", 600)]),
                    ScannedEntry::file("movie.mov", 1000),
                ],
            ),
        )
    }

    #[test]
    fn keeps_items_in_the_scan_once_and_not_already_in_cleanup() {
        let tree = sample();
        let mut collector = Collector::default();
        collector.add(&tree, tree.find(Path::new("/x/movie.mov")).unwrap());
        let picks = Picks {
            tree: &tree,
            marks: &NoMarks,
            collector: &collector,
        };
        let input = json!({"items": [
            {"path": "/x/downloads/old.zip", "reason": "an old download"},
            {"path": "/x/downloads/old.zip", "reason": "twice"},
            {"path": "/x/movie.mov", "reason": "already in Cleanup"},
            {"path": "/etc/hosts", "reason": "not in the scan"},
            {"path": "/x/downloads/", "reason": "the folder"},
        ]});
        let mut card = Suggestion::from_call(&input, &picks).unwrap();
        let names: Vec<_> = card.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["old.zip", "downloads"]);
        assert_eq!(card.items[0].reason, "an old download");
        assert_eq!(card.ticked(), (2, 1200));
        card.items[1].ticked = false;
        assert_eq!(card.ticked(), (1, 600));

        assert!(Suggestion::from_call(&json!({"items": [{"path": "/etc"}]}), &picks).is_none());
        assert!(Suggestion::from_call(&json!({}), &picks).is_none());
    }

    #[test]
    fn items_with_the_same_name_say_which_folder_they_are_in() {
        let project = |name: &str| {
            let modules = vec![ScannedEntry::file("lib.js", 10)];
            ScannedEntry::dir(name, vec![ScannedEntry::dir("node_modules", modules)])
        };
        let tree = Tree::from_scan(
            PathBuf::from("/x"),
            ScannedEntry::dir("root", vec![project("weather"), project("notes")]),
        );
        let picks = Picks {
            tree: &tree,
            marks: &NoMarks,
            collector: &Collector::default(),
        };
        let input = json!({"items": [
            {"path": "/x/weather/node_modules", "reason": ""},
            {"path": "/x/notes/node_modules", "reason": ""},
        ]});
        let card = Suggestion::from_call(&input, &picks).unwrap();
        let names: Vec<_> = card.items.iter().map(|item| item.name.as_str()).collect();
        assert_eq!(names, ["weather/node_modules", "notes/node_modules"]);
    }

    #[test]
    fn relinks_after_a_new_scan() {
        let tree = sample();
        let collector = Collector::default();
        let picks = Picks {
            tree: &tree,
            marks: &NoMarks,
            collector: &collector,
        };
        let input = json!({"items": [
            {"path": "/x/movie.mov", "reason": ""},
            {"path": "/x/downloads/old.zip", "reason": ""},
        ]});
        let mut card = Suggestion::from_call(&input, &picks).unwrap();
        let fresh = Tree::from_scan(
            PathBuf::from("/x"),
            ScannedEntry::dir("root", vec![ScannedEntry::file("movie.mov", 2000)]),
        );
        card.relink(&Picks {
            tree: &fresh,
            marks: &NoMarks,
            collector: &collector,
        });
        assert_eq!(card.items.len(), 1);
        assert_eq!(card.items[0].size, 2000);
        assert_eq!(
            card.items[0].id,
            fresh.find(Path::new("/x/movie.mov")).unwrap()
        );
    }

    /// An app counts with everything it keeps, also once the card finds it again.
    #[test]
    fn an_items_size_stays_as_the_app_counts_it() {
        struct Apps;
        impl Marks for Apps {
            fn color(&self, _: NodeId) -> Option<Color32> {
                None
            }
            fn size(&self, _: NodeId) -> Option<u64> {
                Some(5000)
            }
        }
        let tree = sample();
        let collector = Collector::default();
        let picks = Picks {
            tree: &tree,
            marks: &Apps,
            collector: &collector,
        };
        let input = json!({"items": [{"path": "/x/movie.mov"}]});
        let mut card = Suggestion::from_call(&input, &picks).unwrap();
        card.relink(&picks);
        assert_eq!(card.ticked(), (1, 5000));
    }
}
