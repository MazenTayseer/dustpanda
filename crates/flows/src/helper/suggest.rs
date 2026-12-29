//! Claude Code's suggestions: what it proposed with `propose_cleanup`, kept to what can go
//! (`ai::offer`), for the person to tick and add to Cleanup.

use ai::snapshot::{Snapshot, outermost};
use std::path::{Path, PathBuf};
use sweep::scan::NodeId;

use crate::Picks;

/// One suggestion card.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Suggestion {
    pub items: Vec<Suggested>,
    /// How much space the person asked to free, when they named an amount.
    pub goal: Option<u64>,
    pub stage: Stage,
}

/// How far adding a card's ticked items is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Stage {
    Open,
    /// The app was asked to put them in Cleanup.
    Asked,
    /// This many of the ones asked for are in Cleanup.
    Added {
        added: usize,
        asked: usize,
        /// The size of those added: it stays once they are gone from the scan.
        size: u64,
    },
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
    /// What to check or know before clearing it.
    pub caution: Option<String>,
}

/// How far a card gets towards the space the person wants.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Progress {
    pub goal: u64,
    /// What is ticked, or was added.
    pub done: u64,
    /// Everything on the card, while it can still be ticked.
    pub all: Option<u64>,
}

impl Progress {
    /// What is still missing.
    pub fn left(&self) -> u64 {
        self.goal.saturating_sub(self.done)
    }
}

impl Suggestion {
    /// The card for a `propose_cleanup` call: what `ai::offer` shows of it, with only what
    /// is safe ticked. None when nothing is left.
    pub fn from_call(
        input: &serde_json::Value,
        picks: &Picks<'_>,
        snapshot: &Snapshot,
    ) -> Option<Suggestion> {
        let offered = ai::offer::offered(snapshot, input);
        let goal = offered.goal;
        let mut items: Vec<Suggested> = offered
            .items
            .into_iter()
            .filter_map(|offer| {
                let id = picks.tree.find(Path::new(&offer.item.path))?;
                let known = (picks.marks.for_good(id)).or_else(|| picks.marks.caution(id));
                let caution = match (offer.safe, known) {
                    (true, known) => known,
                    (false, None) => Some(CHECK_FIRST.into()),
                    (false, Some(known)) => Some(format!("{CHECK_FIRST}. {known}")),
                };
                Some(Suggested {
                    id,
                    path: picks.tree.path(id),
                    name: picks.marks.name(id).unwrap_or_else(|| picks.tree.name(id)),
                    size: size(picks, id),
                    reason: offer.reason,
                    ticked: offer.safe,
                    caution,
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
            goal,
            stage: Stage::Open,
        })
    }

    /// The ticked items that aren't inside another ticked one: what goes to Cleanup.
    fn chosen(&self) -> impl Iterator<Item = &Suggested> {
        self.outer(|item| item.ticked)
    }

    /// The items that count, without those inside another that does.
    fn outer(&self, counts: impl Fn(&Suggested) -> bool) -> impl Iterator<Item = &Suggested> {
        let counted: Vec<_> = self.items.iter().filter(|item| counts(item)).collect();
        let outer = outermost(counted.iter().map(|item| item.path.as_path()));
        let kept: Vec<_> = counted.into_iter().zip(outer).collect();
        kept.into_iter()
            .filter(|(_, outer)| *outer)
            .map(|(item, _)| item)
    }

    /// How far the card gets towards its goal, if it has one.
    pub fn progress(&self) -> Option<Progress> {
        let done = match self.stage {
            Stage::Added { size, .. } => size,
            _ => self.ticked().1,
        };
        let all: u64 = self.outer(|_| true).map(|item| item.size).sum();
        self.goal.map(|goal| Progress {
            goal,
            done,
            all: self.is_open().then_some(all),
        })
    }

    /// How many items go to Cleanup, and their size together.
    pub fn ticked(&self) -> (usize, u64) {
        self.chosen()
            .fold((0, 0), |(n, size), item| (n + 1, size + item.size))
    }

    /// Whether items can still be ticked and added.
    pub fn is_open(&self) -> bool {
        self.stage == Stage::Open
    }

    /// Ticks every item, or none.
    pub fn tick_all(&mut self, ticked: bool) {
        for item in &mut self.items {
            item.ticked = ticked;
        }
    }

    /// The items to ask the app to add; `settle` then tells how that went.
    pub fn add(&mut self) -> Vec<NodeId> {
        let ids: Vec<NodeId> = self.chosen().map(|item| item.id).collect();
        if !ids.is_empty() {
            self.stage = Stage::Asked;
        }
        ids
    }

    /// Looks which of the items asked for are in Cleanup. When none is, the card stays open
    /// (the app has said why).
    pub fn settle(&mut self, picks: &Picks<'_>) {
        if self.stage != Stage::Asked {
            return;
        }
        let gathered = picks.collector.ids();
        let is_in = |item: &Suggested| {
            picks.tree.contains(item.id)
                && picks
                    .tree
                    .ancestors(item.id)
                    .iter()
                    .any(|id| gathered.contains(id))
        };
        let asked = self.chosen().count();
        let added = self.chosen().filter(|item| is_in(item)).count();
        for item in &mut self.items {
            item.ticked &= is_in(item);
        }
        self.stage = match added {
            0 => Stage::Open,
            _ => Stage::Added {
                added,
                asked,
                size: self.ticked().1,
            },
        };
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

/// What an item that doesn't start ticked says.
const CHECK_FIRST: &str = "Check first";

/// An item's size as the app counts it (an app with everything it keeps).
fn size(picks: &Picks<'_>, id: NodeId) -> u64 {
    picks
        .marks
        .size(id)
        .unwrap_or_else(|| picks.tree.node(id).size)
}

#[cfg(test)]
mod tests {
    use super::super::scan;
    use super::*;
    use crate::{Collector, Marks};
    use egui::Color32;
    use serde_json::json;
    use sweep::scan::Tree;
    use sweep::scan::scanner::ScannedEntry;

    /// The card for `input`, with the snapshot Claude Code would have.
    fn card_for(input: &serde_json::Value, picks: &Picks<'_>) -> Option<Suggestion> {
        let known = scan::Known::default();
        let snapshot = scan::snapshot("", "", picks, &known, 100);
        Suggestion::from_call(input, picks, &snapshot)
    }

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
            open: None,
        };
        let input = json!({"items": [
            {"path": "/x/downloads/old.zip", "reason": "an old download", "safety": "safe"},
            {"path": "/x/downloads/old.zip", "reason": "twice", "safety": "safe"},
            {"path": "/x/movie.mov", "reason": "already in Cleanup"},
            {"path": "/etc/hosts", "reason": "not in the scan"},
            {"path": "/x/downloads/", "reason": "the folder"},
        ]});
        let mut card = card_for(&input, &picks).unwrap();
        let names: Vec<_> = card.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["old.zip", "downloads"]);
        assert_eq!(card.items[0].reason, "an old download");
        // Only what is called safe starts ticked; the other says to check it.
        assert_eq!(card.ticked(), (1, 600));
        assert_eq!(card.items[0].caution, None);
        assert_eq!(card.items[1].caution.as_deref(), Some("Check first"));
        // The zip goes with its folder, and counts once.
        card.tick_all(true);
        assert_eq!(card.ticked(), (1, 600));
        card.tick_all(false);
        assert_eq!(card.ticked(), (0, 0));

        assert!(card_for(&json!({"items": [{"path": "/etc"}]}), &picks).is_none());
        assert!(card_for(&json!({}), &picks).is_none());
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
            open: None,
        };
        let input = json!({"items": [
            {"path": "/x/weather/node_modules", "reason": ""},
            {"path": "/x/notes/node_modules", "reason": ""},
        ]});
        let card = card_for(&input, &picks).unwrap();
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
            open: None,
        };
        let input = json!({"items": [
            {"path": "/x/movie.mov", "reason": ""},
            {"path": "/x/downloads/old.zip", "reason": ""},
        ]});
        let mut card = card_for(&input, &picks).unwrap();
        let fresh = Tree::from_scan(
            PathBuf::from("/x"),
            ScannedEntry::dir("root", vec![ScannedEntry::file("movie.mov", 2000)]),
        );
        card.relink(&Picks {
            tree: &fresh,
            marks: &NoMarks,
            collector: &collector,
            open: None,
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
            open: None,
        };
        let input = json!({"items": [{"path": "/x/movie.mov", "safety": "safe"}]});
        let mut card = card_for(&input, &picks).unwrap();
        card.relink(&picks);
        assert_eq!(card.ticked(), (1, 5000));
    }

    /// The card says "added" only of what Cleanup holds.
    #[test]
    fn added_is_what_reached_cleanup() {
        let tree = sample();
        let at = |path: &str| tree.find(Path::new(path)).unwrap();
        let mut collector = Collector::default();
        let input = json!({"items": [
            {"path": "/x/movie.mov", "safety": "safe"},
            {"path": "/x/downloads/old.zip", "safety": "safe"},
        ]});
        fn picks<'a>(tree: &'a Tree, collector: &'a Collector) -> Picks<'a> {
            Picks {
                tree,
                marks: &NoMarks,
                collector,
                open: None,
            }
        }
        let mut card = card_for(&input, &picks(&tree, &collector)).unwrap();
        card.settle(&picks(&tree, &collector));
        assert!(card.is_open(), "nothing was asked for yet");
        assert_eq!(card.add().len(), 2);
        assert_eq!(card.stage, Stage::Asked);

        // The app refused both: they can be added again.
        let mut refused = card.clone();
        refused.settle(&picks(&tree, &collector));
        assert_eq!((refused.stage, refused.ticked().0), (Stage::Open, 0));

        // It took one, by its folder.
        collector.add(&tree, at("/x/downloads"));
        card.settle(&picks(&tree, &collector));
        let added = Stage::Added {
            added: 1,
            asked: 2,
            size: 600,
        };
        assert_eq!(card.stage, added);
        assert!(!card.items[0].ticked && card.items[1].ticked);
    }

    #[test]
    fn a_goal_is_followed_as_items_are_ticked_and_added() {
        let tree = sample();
        let collector = Collector::default();
        let input = json!({"goal_bytes": 1200, "items": [
            {"path": "/x/movie.mov", "safety": "check_first"},
            {"path": "/x/downloads", "safety": "check_first"},
            {"path": "/x/downloads/old.zip", "safety": "safe"},
        ]});
        let picks = Picks {
            tree: &tree,
            marks: &NoMarks,
            collector: &collector,
            open: None,
        };
        let mut card = card_for(&input, &picks).unwrap();
        let progress = |card: &Suggestion| {
            let progress = card.progress().unwrap();
            assert_eq!(progress.goal, 1200);
            (progress.done, progress.all)
        };
        assert_eq!(card.items[0].name, "old.zip", "the safe one first");
        // The zip in its folder counts once.
        assert_eq!(progress(&card), (600, Some(1600)));
        card.items[1].ticked = true;
        assert_eq!(progress(&card), (1600, Some(1600)));
        card.items[1].ticked = false;
        card.add();
        let mut added = Collector::default();
        added.add(&tree, tree.find(Path::new("/x/downloads/old.zip")).unwrap());
        card.settle(&Picks {
            collector: &added,
            ..picks
        });
        assert_eq!(progress(&card), (600, None));
        // Moved to the Trash since: what was reached stays.
        card.items.retain(|item| item.name != "old.zip");
        assert_eq!(progress(&card), (600, None));

        let input = json!({"items": [{"path": "/x/movie.mov"}]});
        let collector = Collector::default();
        let picks = Picks {
            collector: &collector,
            ..picks
        };
        assert_eq!(card_for(&input, &picks).unwrap().progress(), None);
    }

    #[test]
    fn nothing_ticked_asks_for_nothing() {
        let tree = sample();
        let collector = Collector::default();
        let picks = Picks {
            tree: &tree,
            marks: &NoMarks,
            collector: &collector,
            open: None,
        };
        let input = json!({"items": [{"path": "/x/movie.mov"}]});
        let mut card = card_for(&input, &picks).unwrap();
        assert!(card.add().is_empty() && card.is_open());
    }

    /// What skips the Trash never starts ticked, and says so.
    #[test]
    fn what_cant_be_undone_starts_unticked() {
        struct ForGood;
        impl Marks for ForGood {
            fn color(&self, _: NodeId) -> Option<Color32> {
                None
            }
            fn for_good(&self, _: NodeId) -> Option<String> {
                Some("This can’t be undone.".into())
            }
        }
        let tree = sample();
        let picks = Picks {
            tree: &tree,
            marks: &ForGood,
            collector: &Collector::default(),
            open: None,
        };
        let input = json!({"items": [{"path": "/x/movie.mov", "safety": "safe"}]});
        let card = card_for(&input, &picks).unwrap();
        assert!(!card.items[0].ticked);
        assert_eq!(
            card.items[0].caution.as_deref(),
            Some("Check first. This can’t be undone.")
        );
    }
}
