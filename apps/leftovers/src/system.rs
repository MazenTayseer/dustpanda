//! What Leftovers asks macOS: when apps were last opened (Spotlight), which apps exist
//! anywhere on the disk (Spotlight), which are running (`ps`), quitting one, and removing
//! files in /Library, which asks for your password.
//!
//! Every call runs a system tool with its arguments passed as separate values, never
//! through a shell, so no file name can be read as a command.

use crate::find;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use sweep::system::removal::Removal;

/// When each app was last opened, as Spotlight recorded it (None when it never was, or
/// Spotlight doesn't know).
pub fn last_opened(apps: &[PathBuf]) -> Vec<Option<u64>> {
    if apps.is_empty() {
        return Vec::new();
    }
    let output = Command::new("mdls")
        .args(["-raw", "-name", "kMDItemLastUsedDate"])
        .args(apps)
        .output();
    match output {
        Ok(out) if out.status.success() => {
            let mut dates = parse_mdls(&String::from_utf8_lossy(&out.stdout));
            dates.resize(apps.len(), None);
            dates
        }
        _ => vec![None; apps.len()],
    }
}

/// `mdls -raw` output for several files: one value each, separated by NUL characters.
pub fn parse_mdls(text: &str) -> Vec<Option<u64>> {
    text.split('\0')
        .map(|v| find::parse_mdls_date(v.trim()))
        .collect()
}

/// The bundle id of every app Spotlight knows of, wherever it is.
pub fn known_bundle_ids() -> HashSet<String> {
    let output = Command::new("mdfind")
        .args([
            "-attr",
            "kMDItemCFBundleIdentifier",
            "kMDItemContentType == 'com.apple.application-bundle'",
        ])
        .output();
    match output {
        Ok(out) if out.status.success() => parse_mdfind_ids(&String::from_utf8_lossy(&out.stdout)),
        _ => HashSet::new(),
    }
}

/// `mdfind -attr kMDItemCFBundleIdentifier` output: "path   kMDItemCFBundleIdentifier = id".
pub fn parse_mdfind_ids(text: &str) -> HashSet<String> {
    text.lines()
        .filter_map(|line| line.rsplit_once("kMDItemCFBundleIdentifier = "))
        .map(|(_, id)| id.trim().trim_matches('"').to_string())
        .filter(|id| !id.is_empty() && id != "(null)")
        .collect()
}

/// The programs running now, by the path of their executable.
pub fn running_programs() -> Vec<PathBuf> {
    match Command::new("ps").args(["-axww", "-o", "comm="]).output() {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|l| PathBuf::from(l.trim()))
            .collect(),
        _ => Vec::new(),
    }
}

/// Whether a program inside `bundle` is running.
pub fn is_running(bundle: &Path, programs: &[PathBuf]) -> bool {
    programs.iter().any(|p| p.starts_with(bundle))
}

/// Asks an app to quit, as quitting it from the Dock does (it may ask to save first).
pub fn quit(bundle_id: &str) -> Result<(), String> {
    let status = Command::new("osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "tell application id (item 1 of argv) to quit",
            "-e",
            "end run",
        ])
        .arg(bundle_id)
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("The app didn't quit.".into())
    }
}

/// The AppleScript that removes `count` paths, given after it as arguments (each path,
/// then where in the Trash it goes), with an administrator's password.
pub fn admin_script(count: usize, how: Removal) -> String {
    let mut steps = Vec::new();
    for i in 0..count {
        let path = format!("quoted form of item {} of argv", 2 * i + 1);
        steps.push(match how {
            Removal::Trash => {
                format!(
                    "\"/bin/mv -n \" & {path} & \" \" & quoted form of item {} of argv",
                    2 * i + 2
                )
            }
            Removal::Delete => format!("\"/bin/rm -rf \" & {path}"),
        });
    }
    let command = steps.join(" & \" && \" & ");
    format!("on run argv\ndo shell script ({command}) with administrator privileges\nend run")
}

/// Where in the Trash `path` goes: its own name, or with a number added when the Trash
/// (or `taken`, the places given out already) holds one with that name.
fn trash_spot(trash: &Path, path: &Path, taken: &HashSet<PathBuf>) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut spot = trash.join(&name);
    let mut n = 2;
    while spot.symlink_metadata().is_ok() || taken.contains(&spot) {
        let (stem, ext) = match name.rsplit_once('.') {
            Some((stem, ext)) if !stem.is_empty() => (stem.to_string(), format!(".{ext}")),
            _ => (name.clone(), String::new()),
        };
        spot = trash.join(format!("{stem} {n}{ext}"));
        n += 1;
    }
    spot
}

/// The first of `paths` that is not a leftover or an app bundle. Nothing else is ever
/// handed to the administrator's script.
pub fn refused<'a>(paths: &'a [PathBuf], places: &find::Places) -> Option<&'a PathBuf> {
    paths.iter().find(|path| !places.may_remove(path))
}

/// Where in the Trash each of `paths` goes, each to a place of its own.
pub fn trash_spots(trash: &Path, paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut taken = HashSet::new();
    paths
        .iter()
        .map(|path| {
            let spot = trash_spot(trash, path, &taken);
            taken.insert(spot.clone());
            spot
        })
        .collect()
}

/// Removes paths only an administrator may change, asking for the password once.
pub fn remove_as_admin(
    paths: &[PathBuf],
    how: Removal,
    places: &find::Places,
) -> Result<(), String> {
    if paths.is_empty() {
        return Ok(());
    }
    if let Some(path) = refused(paths, places) {
        return Err(format!(
            "Leftovers won't remove {}: it isn't an app or a file an app keeps.",
            path.display()
        ));
    }
    // For the Trash, each path is followed by where it goes.
    let args: Vec<PathBuf> = match how {
        Removal::Trash => {
            let spots = trash_spots(&places.home.join(".Trash"), paths);
            paths
                .iter()
                .cloned()
                .zip(spots)
                .flat_map(|(p, s)| [p, s])
                .collect()
        }
        Removal::Delete => paths.to_vec(),
    };
    let script = admin_script(paths.len(), how);
    let out = Command::new("osascript")
        .arg("-e")
        .arg(script)
        .args(&args)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    let message = String::from_utf8_lossy(&out.stderr);
    if message.contains("-128") {
        Err("Removing them needs your password, and it was cancelled.".into())
    } else {
        Err(format!("Could not remove them: {}", message.trim()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_password_script_is_never_given_anything_but_leftovers_and_apps() {
        let places = find::Places {
            home: "/Users/sam".into(),
            root: "/".into(),
        };
        let fine = [
            PathBuf::from("/Library/LaunchDaemons/com.docker.vmnetd.plist"),
            PathBuf::from("/Applications/Docker.app"),
        ];
        assert_eq!(refused(&fine, &places), None);
        let mixed = [
            fine[0].clone(),
            PathBuf::from("/Library"),
            PathBuf::from("/"),
        ];
        assert_eq!(refused(&mixed, &places), Some(&PathBuf::from("/Library")));
    }

    #[test]
    fn items_with_the_same_name_each_get_their_own_place_in_the_trash() {
        let trash = tempfile::tempdir().unwrap();
        std::fs::write(trash.path().join("com.x.plist"), "").unwrap();
        let paths = [
            PathBuf::from("/Library/Preferences/com.x.plist"),
            PathBuf::from("/Library/LaunchDaemons/com.x.plist"),
            PathBuf::from("/Library/Caches/other"),
        ];
        assert_eq!(
            trash_spots(trash.path(), &paths),
            [
                trash.path().join("com.x 2.plist"),
                trash.path().join("com.x 3.plist"),
                trash.path().join("other"),
            ]
        );
    }

    #[test]
    fn spotlight_dates_are_read_for_several_apps() {
        let text = "2025-03-01 10:22:11 +0000\0(null)\x002024-01-01 00:00:00 +0000";
        assert_eq!(
            parse_mdls(text),
            [Some(1_740_824_531), None, Some(1_704_067_200)]
        );
    }

    #[test]
    fn spotlight_bundle_ids_are_read() {
        let text = "/Applications/Docker.app   kMDItemCFBundleIdentifier = \"com.docker.docker\"\n\
                    /Applications/Odd.app   kMDItemCFBundleIdentifier = (null)\n\
                    /System/Applications/Notes.app   kMDItemCFBundleIdentifier = com.apple.Notes\n";
        let ids = parse_mdfind_ids(text);
        let expected: HashSet<String> =
            ["com.docker.docker".into(), "com.apple.Notes".into()].into();
        assert_eq!(ids, expected);
    }

    #[test]
    fn an_app_runs_when_a_program_inside_its_bundle_does() {
        let programs = vec![
            PathBuf::from("/Applications/Docker.app/Contents/MacOS/com.docker.backend"),
            PathBuf::from("/usr/sbin/cfprefsd"),
        ];
        assert!(is_running(Path::new("/Applications/Docker.app"), &programs));
        assert!(!is_running(Path::new("/Applications/Dock.app"), &programs));
    }

    #[test]
    fn the_password_script_takes_paths_as_arguments_never_as_text() {
        let script = admin_script(2, Removal::Trash);
        assert!(script.contains("quoted form of item 1 of argv"));
        assert!(script.contains("quoted form of item 4 of argv"));
        assert!(script.contains("with administrator privileges"));
        let delete = admin_script(1, Removal::Delete);
        assert!(delete.contains("/bin/rm -rf"));
        assert!(!delete.contains("item 2"));
    }

    #[test]
    fn an_item_gets_a_free_name_in_the_trash() {
        let dir = tempfile::tempdir().unwrap();
        let trash = dir.path();
        assert_eq!(
            trash_spot(trash, Path::new("/Library/x.plist"), &HashSet::new()),
            trash.join("x.plist")
        );
        std::fs::write(trash.join("x.plist"), b"").unwrap();
        assert_eq!(
            trash_spot(trash, Path::new("/Library/x.plist"), &HashSet::new()),
            trash.join("x 2.plist")
        );
        std::fs::create_dir(trash.join("Helper")).unwrap();
        assert_eq!(
            trash_spot(trash, Path::new("/Library/Helper"), &HashSet::new()),
            trash.join("Helper 2")
        );
    }
}
