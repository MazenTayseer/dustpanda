//! What Tidybara Apps asks macOS: when apps were last opened (Spotlight), which apps exist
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
    let output = Command::new("/usr/bin/mdls")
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

/// The bundle id of every app Spotlight knows of, wherever it is, or None when Spotlight
/// doesn't answer (indexing off, or `mdfind` failed).
pub fn known_bundle_ids() -> Option<HashSet<String>> {
    let output = Command::new("/usr/bin/mdfind")
        .args([
            "-attr",
            "kMDItemCFBundleIdentifier",
            "kMDItemContentType == 'com.apple.application-bundle'",
        ])
        .output();
    match output {
        Ok(out) if out.status.success() => {
            Some(parse_mdfind_ids(&String::from_utf8_lossy(&out.stdout)))
        }
        _ => None,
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
    match Command::new("/bin/ps")
        .args(["-axww", "-o", "comm="])
        .output()
    {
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
    let status = Command::new("/usr/bin/osascript")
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

/// The AppleScript that runs its first argument as a shell script, with an
/// administrator's password, giving it the other arguments. Nothing is ever pasted into
/// the script's text: each argument is passed on as `quoted form`.
pub const ADMIN_SCRIPT: &str = "on run argv
set cmd to \"/bin/sh -c \" & quoted form of item 1 of argv & \" tidybara\"
repeat with i from 2 to count of argv
set cmd to cmd & \" \" & quoted form of item i of argv
end repeat
do shell script cmd with administrator privileges
end run";

/// The shell script the administrator runs. Each item comes as its path and the real
/// folder it was checked in (and, for the Trash, its place there and the Trash's real
/// folder). It first goes into the folder it will change and checks that this is still that
/// real folder, then removes by name from there, so nothing swapped in while the password
/// was being asked for is removed, or written to, as root. An item that is a symlink is
/// refused, and a disk mounted inside one is never entered. It stops at the first item
/// that changed (exit 3) or failed.
///
/// What goes to the Trash keeps its owner. Handing it to you (`chown -R`) would hand over
/// whatever a program had hard-linked into it, such as a system file.
pub fn admin_shell(how: Removal) -> &'static str {
    match how {
        Removal::Delete => {
            r#"while [ "$#" -gt 0 ]; do
p="$1"; want="$2"; shift 2
cd -P -- "${p%/*}/" || exit 3
[ "$(/bin/pwd -P)" = "$want" ] || exit 3
name="./${p##*/}"
[ ! -L "$name" ] || exit 3
/bin/rm -rfx -- "$name" || exit 1
done"#
        }
        Removal::Trash => {
            r#"while [ "$#" -gt 0 ]; do
p="$1"; want="$2"; spot="$3"; trash="$4"; shift 4
got="$(cd -P -- "${p%/*}/" && /bin/pwd -P)" || exit 3
[ "$got" = "$want" ] || exit 3
from="$want/${p##*/}"
[ ! -L "$from" ] || exit 3
cd -P -- "${spot%/*}/" || exit 3
[ "$(/bin/pwd -P)" = "$trash" ] || exit 3
name="./${spot##*/}"
[ ! -e "$name" ] && [ ! -L "$name" ] || exit 3
/bin/mv -n -- "$from" "$name" || exit 1
done"#
        }
    }
}

/// The real folder `path` is in, with every symlink resolved. The administrator's script
/// removes `path` only if its folder still resolves to this.
fn real_folder(path: &Path) -> Result<PathBuf, String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("{} has no folder.", path.display()))?;
    std::fs::canonicalize(parent).map_err(|e| format!("{}: {e}", parent.display()))
}

/// The arguments `admin_shell(how)` takes for `paths`.
fn admin_args(
    paths: &[PathBuf],
    how: Removal,
    places: &find::Places,
) -> Result<Vec<PathBuf>, String> {
    let spots = match how {
        Removal::Trash => trash_spots(&places.home.join(".Trash"), paths),
        Removal::Delete => Vec::new(),
    };
    let mut args = Vec::new();
    for (i, path) in paths.iter().enumerate() {
        let folder = real_folder(path)?;
        // Where it really is must be a place Tidybara Apps removes from, too.
        let real = folder.join(path.file_name().unwrap_or_default());
        if !places.may_remove(&real) {
            return Err(format!(
                "Tidybara Apps won't remove {}: it is really {}.",
                path.display(),
                real.display()
            ));
        }
        args.push(path.clone());
        args.push(folder);
        if let Some(spot) = spots.get(i) {
            args.push(spot.clone());
            args.push(real_folder(spot)?);
        }
    }
    Ok(args)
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
            "Tidybara Apps won't remove {}: it isn't an app or a file an app keeps.",
            path.display()
        ));
    }
    let args = admin_args(paths, how, places)?;
    let out = Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(ADMIN_SCRIPT)
        .arg(admin_shell(how))
        .args(&args)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    let message = String::from_utf8_lossy(&out.stderr);
    if message.contains("-128") {
        Err("Removing them needs your password, and it was cancelled.".into())
    } else if out.status.code() == Some(1) && message.contains("(3)") {
        Err(
            "Nothing more was removed: an item changed while the password was being asked for."
                .into(),
        )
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
        assert!(ADMIN_SCRIPT.contains("quoted form of item 1 of argv"));
        assert!(ADMIN_SCRIPT.contains("quoted form of item i of argv"));
        assert!(ADMIN_SCRIPT.contains("with administrator privileges"));
        assert!(admin_shell(Removal::Delete).contains("/bin/rm -rfx -- \"$name\""));
        assert!(admin_shell(Removal::Trash).contains("/bin/mv -n -- \"$from\" \"$name\""));
        // Root never gives files away: a system file may be hard-linked into an item.
        for how in [Removal::Delete, Removal::Trash] {
            assert!(!admin_shell(how).contains("chown"));
        }
    }

    /// Runs the administrator's shell script as the current user, the way the
    /// administrator would.
    fn run_admin_shell(how: Removal, args: &[&Path]) -> Option<i32> {
        Command::new("/bin/sh")
            .arg("-c")
            .arg(admin_shell(how))
            .arg("tidybara")
            .args(args)
            .status()
            .unwrap()
            .code()
    }

    // Other systems' `rm` has no `-x`.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_password_script_removes_only_what_is_still_where_it_was_checked() {
        let dir = tempfile::tempdir().unwrap();
        let real = std::fs::canonicalize(dir.path()).unwrap();
        let caches = real.join("Caches");
        let system = real.join("System");
        std::fs::create_dir_all(caches.join("com.x")).unwrap();
        std::fs::create_dir_all(system.join("com.x")).unwrap();

        // `Caches` is swapped for a symlink to `System` after it was checked: refused.
        std::fs::rename(&caches, real.join("Caches.old")).unwrap();
        std::os::unix::fs::symlink(&system, &caches).unwrap();
        let item = caches.join("com.x");
        assert_eq!(run_admin_shell(Removal::Delete, &[&item, &caches]), Some(3));
        assert!(system.join("com.x").exists());

        // An item that is itself a symlink: refused, its target untouched.
        std::fs::remove_file(&caches).unwrap();
        std::fs::rename(real.join("Caches.old"), &caches).unwrap();
        std::os::unix::fs::symlink(system.join("com.x"), caches.join("link")).unwrap();
        assert_eq!(
            run_admin_shell(Removal::Delete, &[&caches.join("link"), &caches]),
            Some(3)
        );
        assert!(system.join("com.x").exists());

        // Unchanged: removed.
        assert_eq!(run_admin_shell(Removal::Delete, &[&item, &caches]), Some(0));
        assert!(!item.exists());
    }

    #[test]
    fn the_password_script_moves_to_the_trash_only_into_a_free_spot_in_the_trash() {
        let dir = tempfile::tempdir().unwrap();
        let real = std::fs::canonicalize(dir.path()).unwrap();
        let (library, trash, elsewhere) = (
            real.join("Library"),
            real.join(".Trash"),
            real.join("Elsewhere"),
        );
        for d in [&library, &trash, &elsewhere] {
            std::fs::create_dir(d).unwrap();
        }
        let item = library.join("com.x.plist");
        std::fs::write(&item, "").unwrap();

        // A symlink appeared where the item was to go: refused.
        let spot = trash.join("com.x.plist");
        std::os::unix::fs::symlink(&elsewhere, &spot).unwrap();
        let args = [item.as_path(), &library, &spot, &trash];
        assert_eq!(run_admin_shell(Removal::Trash, &args), Some(3));
        assert!(item.exists());

        std::fs::remove_file(&spot).unwrap();
        assert_eq!(run_admin_shell(Removal::Trash, &args), Some(0));
        assert!(!item.exists() && spot.exists());

        // The Trash was swapped for a link after it was checked: nothing lands there.
        std::fs::write(&item, "").unwrap();
        std::fs::remove_file(&spot).unwrap();
        std::fs::rename(&trash, real.join("Trash.old")).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &trash).unwrap();
        assert_eq!(run_admin_shell(Removal::Trash, &args), Some(3));
        assert!(item.exists() && !elsewhere.join("com.x.plist").exists());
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
