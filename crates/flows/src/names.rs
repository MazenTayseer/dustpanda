//! Names for a list of items, told apart by the folder they are in when several share one.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use sweep::scan::{NodeId, Tree};

use crate::Marks;

/// The names of items shown together, as the apps want them shown. Those that share a name
/// start with the folder they are in ("weather-app/node_modules").
pub(crate) fn names_of(items: &[(&dyn Marks, &Tree, NodeId)]) -> Vec<String> {
    let names = items
        .iter()
        .map(|&(marks, tree, id)| crate::name_of(marks, tree, id))
        .collect();
    tell_apart(names, |index| {
        let (_, tree, id) = items[index];
        tree.path(id)
    })
}

/// Puts the folder it is in before each name that isn't the only one, going further back
/// while two are still the same. A name that isn't the end of its path (an app's, say)
/// stays as it is.
pub(crate) fn tell_apart(mut names: Vec<String>, path: impl Fn(usize) -> PathBuf) -> Vec<String> {
    let mut paths: HashMap<usize, PathBuf> = HashMap::new();
    loop {
        let mut same: HashMap<&str, Vec<usize>> = HashMap::new();
        for (index, name) in names.iter().enumerate() {
            same.entry(name).or_default().push(index);
        }
        let mut longer = Vec::new();
        for group in same.into_values().filter(|group| group.len() > 1) {
            for &index in &group {
                paths.entry(index).or_insert_with(|| path(index));
            }
            // The same item twice has nothing to tell apart.
            if group.iter().all(|index| paths[index] == paths[&group[0]]) {
                continue;
            }
            for index in group {
                if let Some(name) = one_folder_back(&names[index], &paths[&index]) {
                    longer.push((index, name));
                }
            }
        }
        if longer.is_empty() {
            return names;
        }
        for (index, name) in longer {
            names[index] = name;
        }
    }
}

/// `name`, the end of `path`, with the folder before it. None when there is none.
fn one_folder_back(name: &str, path: &Path) -> Option<String> {
    if !path.ends_with(name) {
        return None;
    }
    let before = path.ancestors().nth(Path::new(name).components().count())?;
    let folder = before.file_name()?.to_string_lossy();
    Some(format!("{folder}/{name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told_apart(items: &[(&str, &str)]) -> Vec<String> {
        let names = items.iter().map(|(name, _)| name.to_string()).collect();
        tell_apart(names, |index| PathBuf::from(items[index].1))
    }

    #[test]
    fn items_with_the_same_name_start_with_their_folder() {
        assert_eq!(
            told_apart(&[
                ("node_modules", "/code/weather/node_modules"),
                ("old.zip", "/code/old.zip"),
                ("node_modules", "/code/notes/node_modules"),
            ]),
            ["weather/node_modules", "old.zip", "notes/node_modules"]
        );
    }

    #[test]
    fn it_goes_further_back_only_for_those_still_the_same() {
        assert_eq!(
            told_apart(&[
                ("target", "/a/app/target"),
                ("target", "/b/app/target"),
                ("target", "/b/tool/target"),
            ]),
            ["a/app/target", "b/app/target", "tool/target"]
        );
        // One at the top of the disk has no folder before it.
        assert_eq!(
            told_apart(&[("tmp", "/tmp"), ("tmp", "/private/tmp")]),
            ["tmp", "private/tmp"]
        );
    }

    #[test]
    fn a_name_that_already_has_its_folder_gets_the_next_one() {
        assert_eq!(
            told_apart(&[
                ("app/target", "/a/app/target"),
                ("app/target", "/b/app/target")
            ]),
            ["a/app/target", "b/app/target"]
        );
    }

    #[test]
    fn apps_names_and_the_same_item_twice_stay() {
        let apps = [
            ("Xcode", "/Applications/Xcode.app"),
            ("Xcode", "/Beta/Xcode.app"),
        ];
        assert_eq!(told_apart(&apps), ["Xcode", "Xcode"]);
        let twice = [("big.mov", "/x/big.mov"), ("big.mov", "/x/big.mov")];
        assert_eq!(told_apart(&twice), ["big.mov", "big.mov"]);
    }
}
