//! Which of the items Claude Code suggests with `propose_cleanup` the person is shown.
//! The app draws this and the tool answers with it, so Claude Code hears what the person
//! sees.

use crate::snapshot::{Item, Snapshot, outermost};
use serde_json::Value;
use std::cmp::Reverse;
use std::path::Path;

/// The most items one suggestion shows.
pub const MOST: usize = 20;
/// How `propose_cleanup` marks an item that can go without a second look.
pub const SAFE: &str = "safe";
/// How it marks one the person should look at first.
pub const CHECK_FIRST: &str = "check_first";

/// A suggestion, as the person gets it.
#[derive(Debug, Default, PartialEq)]
pub struct Offered<'a> {
    /// In the order they were suggested; with a goal the safe ones first, the biggest
    /// first among each.
    pub items: Vec<Offer<'a>>,
    /// How much space the person asked to free, in bytes, when they named an amount.
    pub goal: Option<u64>,
    /// What isn't shown (its path as suggested), and why.
    pub left_out: Vec<(String, String)>,
}

#[derive(Debug, PartialEq)]
pub struct Offer<'a> {
    pub item: &'a Item,
    pub reason: String,
    /// It starts ticked: called safe, and clearing it can be undone.
    pub safe: bool,
}

impl Offered<'_> {
    /// The size of everything shown, counting what is inside another item once.
    pub fn size(&self) -> u64 {
        self.size_of(|_| true)
    }

    /// The size of what starts ticked, counted the same way.
    pub fn ticked_size(&self) -> u64 {
        self.size_of(|offer| offer.safe)
    }

    fn size_of(&self, counts: impl Fn(&Offer<'_>) -> bool) -> u64 {
        let counted = || self.items.iter().filter(|offer| counts(offer));
        counted()
            .zip(outermost(
                counted().map(|offer| Path::new(&offer.item.path)),
            ))
            .filter(|(_, outer)| *outer)
            .map(|(offer, _)| offer.item.cleared_size())
            .sum()
    }
}

/// What a `propose_cleanup` call with `input` shows of `snapshot`.
pub fn offered<'a>(snapshot: &'a Snapshot, input: &Value) -> Offered<'a> {
    let goal = input["goal_bytes"].as_f64().filter(|goal| *goal >= 1.0);
    let mut offered = Offered {
        goal: goal.map(|goal| goal as u64),
        ..Offered::default()
    };
    for asked in input["items"].as_array().into_iter().flatten() {
        let Some(path) = asked["path"].as_str() else {
            continue;
        };
        // Anything not called safe is one to check.
        let safe = asked["safety"] == SAFE;
        match offer(snapshot, path) {
            Err(why) => offered.left_out.push((path.to_owned(), why)),
            Ok(item) => {
                if let Some(known) = offered.items.iter_mut().find(|o| o.item.path == item.path) {
                    known.safe &= safe;
                } else {
                    offered.items.push(Offer {
                        item,
                        reason: asked["reason"].as_str().unwrap_or_default().trim().into(),
                        safe: safe && !item.for_good,
                    });
                }
            }
        }
    }
    if goal.is_some() {
        offered
            .items
            .sort_by_key(|offer| (!offer.safe, Reverse(offer.item.cleared_size())));
    }
    for offer in offered.items.split_off(MOST.min(offered.items.len())) {
        let why = format!("only {MOST} items are shown at a time");
        offered.left_out.push((offer.item.path.clone(), why));
    }
    offered
}

/// The item that `path` offers, or why it offers none.
fn offer<'a>(snapshot: &'a Snapshot, path: &str) -> Result<&'a Item, String> {
    let find = |path: &str| {
        snapshot
            .scanned_item(path)
            .ok_or("it isn't in the scan, or is too small to be listed")
    };
    let mut item = find(path)?;
    if let Some(instead) = &item.goes_as {
        item = find(instead)?;
    }
    if let Some(why) = &item.blocked {
        return Err(why.clone());
    }
    if snapshot
        .in_cleanup
        .iter()
        .any(|gathered| Snapshot::is_under(&item.path, gathered))
    {
        return Err("it is already in Cleanup".into());
    }
    Ok(item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(path: &str, size: u64) -> Item {
        Item {
            path: path.into(),
            size,
            ..Default::default()
        }
    }

    fn sample() -> Snapshot {
        Snapshot {
            root: "/x".into(),
            items: vec![
                item("/x/Movies", 60),
                item("/x/Movies/old.mov", 50),
                item("/x/cache", 30),
                item("/x/gone", 20),
                item("/x/gone/part", 10),
                Item {
                    blocked: Some("This is one of your standard folders.".into()),
                    ..item("/x/Downloads", 40)
                },
                Item {
                    for_good: true,
                    ..item("/x/docker", 5)
                },
                Item {
                    size_with_all: Some(500),
                    ..item("/x/Docker.app", 100)
                },
                Item {
                    goes_as: Some("/x/Docker.app".into()),
                    ..item("/x/Library/docker", 400)
                },
            ],
            in_cleanup: vec!["/x/gone".into()],
            ..Default::default()
        }
    }

    fn propose(items: &[(&str, &str)]) -> Value {
        let items: Vec<_> = items
            .iter()
            .map(|(path, safety)| json!({"path": path, "reason": "why", "safety": safety}))
            .collect();
        json!({ "items": items })
    }

    fn shown(offered: &Offered<'_>) -> Vec<(String, bool)> {
        let one = |offer: &Offer<'_>| (offer.item.path.clone(), offer.safe);
        offered.items.iter().map(one).collect()
    }

    #[test]
    fn only_what_is_called_safe_and_can_be_undone_starts_ticked() {
        let snapshot = sample();
        let mut input = propose(&[
            ("/x/cache", SAFE),
            ("/x/Movies", CHECK_FIRST),
            ("/x/docker", SAFE),
        ]);
        let unmarked = json!({"path": "/x/Movies/old.mov"});
        input["items"].as_array_mut().unwrap().push(unmarked);
        assert_eq!(
            shown(&offered(&snapshot, &input)),
            [
                ("/x/cache".into(), true),
                ("/x/Movies".into(), false),
                ("/x/docker".into(), false),
                ("/x/Movies/old.mov".into(), false),
            ]
        );
    }

    #[test]
    fn what_cant_go_is_left_out_with_the_reason() {
        let snapshot = sample();
        let input = propose(&[
            ("/x/Downloads/", SAFE),
            ("/etc", SAFE),
            ("/x/gone", SAFE),
            ("/x/gone/part", SAFE),
        ]);
        let offered = offered(&snapshot, &input);
        assert!(offered.items.is_empty());
        let why: Vec<_> = offered.left_out.iter().map(|(_, why)| &why[..]).collect();
        assert_eq!(
            why,
            [
                "This is one of your standard folders.",
                "it isn't in the scan, or is too small to be listed",
                "it is already in Cleanup",
                "it is already in Cleanup",
            ]
        );
    }

    #[test]
    fn what_is_inside_another_counts_once() {
        let snapshot = sample();
        let input = propose(&[("/x/Movies/old.mov", SAFE), ("/x/Movies", CHECK_FIRST)]);
        let offered = offered(&snapshot, &input);
        assert_eq!(offered.items.len(), 2);
        assert_eq!(offered.size(), 60);
    }

    #[test]
    fn what_stands_for_an_app_offers_the_app_once_with_everything_it_keeps() {
        let snapshot = sample();
        let input = propose(&[("/x/Library/docker", SAFE), ("/x/Docker.app", CHECK_FIRST)]);
        let offered = offered(&snapshot, &input);
        assert_eq!(shown(&offered), [("/x/Docker.app".into(), false)]);
        assert_eq!(offered.size(), 500);
    }

    #[test]
    fn a_long_list_is_cut_and_says_so() {
        let paths: Vec<String> = (0..MOST + 3).map(|n| format!("/x/{n}")).collect();
        let snapshot = Snapshot {
            items: paths.iter().map(|path| item(path, 1)).collect(),
            ..Default::default()
        };
        let all: Vec<_> = paths.iter().map(|path| (&path[..], SAFE)).collect();
        let offered = offered(&snapshot, &propose(&all));
        assert_eq!((offered.items.len(), offered.left_out.len()), (MOST, 3));
    }

    /// With a goal the safe items come first, also when the list is too long for all.
    #[test]
    fn a_goal_puts_the_safest_first_and_counts_what_is_ticked() {
        let snapshot = sample();
        let mut input = propose(&[
            ("/x/Movies", CHECK_FIRST),
            ("/x/docker", SAFE),
            ("/x/Movies/old.mov", SAFE),
            ("/x/Docker.app", SAFE),
            ("/x/cache", SAFE),
        ]);
        let first = |input: &Value| offered(&snapshot, input).items[0].item.path.clone();
        assert_eq!(first(&input), "/x/Movies", "as suggested without a goal");
        input["goal_bytes"] = json!(1000);
        let offered = offered(&snapshot, &input);
        assert_eq!(offered.goal, Some(1000));
        assert_eq!(
            shown(&offered),
            [
                ("/x/Docker.app".into(), true),
                ("/x/Movies/old.mov".into(), true),
                ("/x/cache".into(), true),
                ("/x/Movies".into(), false),
                // Called safe, but it can't be undone.
                ("/x/docker".into(), false),
            ]
        );
        assert_eq!((offered.ticked_size(), offered.size()), (580, 595));

        let paths: Vec<String> = (0..=MOST).map(|n| format!("/x/{n}")).collect();
        let many = Snapshot {
            items: paths.iter().map(|path| item(path, 1)).collect(),
            ..Default::default()
        };
        let mut all: Vec<_> = paths.iter().map(|path| (&path[..], CHECK_FIRST)).collect();
        all[MOST].1 = SAFE;
        let mut input = propose(&all);
        input["goal_bytes"] = json!(5);
        let offered = super::offered(&many, &input);
        assert_eq!(shown(&offered)[0], (paths[MOST].clone(), true));
        assert_eq!(offered.items.len(), MOST);
    }

    #[test]
    fn a_goal_that_is_no_amount_is_none() {
        for goal in [json!(null), json!(0), json!(-5), json!("20 GB")] {
            let input = json!({"items": [], "goal_bytes": goal});
            assert_eq!(offered(&sample(), &input).goal, None);
        }
        let input = json!({"items": [], "goal_bytes": 2e10});
        assert_eq!(offered(&sample(), &input).goal, Some(20_000_000_000));
    }

    #[test]
    fn a_call_without_items_shows_nothing() {
        assert_eq!(offered(&sample(), &json!({})), Offered::default());
        assert_eq!(
            offered(&sample(), &json!({"items": [3]})),
            Offered::default()
        );
    }
}
