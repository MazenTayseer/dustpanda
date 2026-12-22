//! Lists the mounted disks ("volumes") shown on the start screen and in the Scan Folder menu.

use std::path::{Path, PathBuf};
use sysinfo::Disks;

#[derive(Clone, Debug)]
pub struct Volume {
    pub name: String,
    pub mount_point: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub removable: bool,
}

/// System-internal mount points that would only confuse people.
const HIDDEN: [&str; 9] = [
    "/System/Volumes", // macOS: Data, Preboot, VM, ... (the Data volume is shown as part of "/")
    "/private/var/vm",
    "/dev",
    "/proc",
    "/sys",
    "/run",
    "/snap",
    "/boot",
    "/var/lib/docker",
];

pub fn list() -> Vec<Volume> {
    let Ok(disks) = Disks::new_with_refreshed_list() else {
        return Vec::new(); // the app simply shows no disks
    };
    let mut volumes: Vec<Volume> = Vec::new();
    for disk in disks.iter() {
        let mount = disk.mount_point();
        if !is_user_visible(mount) || disk.total_space() == 0 {
            continue;
        }
        let mount_point = mount.to_string_lossy().into_owned();
        if volumes.iter().any(|v| v.mount_point == mount_point) {
            continue; // some systems list the same mount twice
        }
        let name = disk.name().to_string_lossy().into_owned();
        volumes.push(Volume {
            name: if name.is_empty() {
                mount_point.clone()
            } else {
                name
            },
            mount_point,
            total_bytes: disk.total_space(),
            available_bytes: disk.available_space(),
            removable: disk.is_removable(),
        });
    }
    // The main disk first, then the rest by name.
    volumes.sort_by_key(|v| (v.mount_point != "/", v.name.to_lowercase()));
    volumes
}

/// Where every disk is mounted, also those not shown to people (disk images, network
/// disks and tools' own mounts that Finder hides): nothing may be removed around one.
pub fn mount_points() -> Vec<PathBuf> {
    let mut points: Vec<PathBuf> = list()
        .into_iter()
        .map(|v| PathBuf::from(v.mount_point))
        .collect();
    #[cfg(target_os = "macos")]
    points.extend(every_mount());
    points.sort();
    points.dedup();
    points
}

#[cfg(target_os = "macos")]
fn every_mount() -> Vec<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    // SAFETY: a null buffer only asks how many there are.
    let count = unsafe { libc::getfsstat(std::ptr::null_mut(), 0, libc::MNT_NOWAIT) };
    // Room for a few mounted in between.
    let room = usize::try_from(count).unwrap_or(0) + 8;
    let mut mounts: Vec<libc::statfs> = Vec::with_capacity(room);
    let bytes = room * size_of::<libc::statfs>();
    // SAFETY: the buffer holds `room` entries, `bytes` long; the call fills in at most that
    // many and returns how many it did, so that many are initialized.
    unsafe {
        let filled = libc::getfsstat(mounts.as_mut_ptr(), bytes as libc::c_int, libc::MNT_NOWAIT);
        mounts.set_len(usize::try_from(filled).unwrap_or(0).min(room));
    }
    mounts
        .iter()
        .map(|mount| {
            // SAFETY: the system ends the name with a zero, inside its fixed-size field.
            let name = unsafe { std::ffi::CStr::from_ptr(mount.f_mntonname.as_ptr()) };
            PathBuf::from(std::ffi::OsStr::from_bytes(name.to_bytes()))
        })
        .collect()
}

fn is_user_visible(mount: &Path) -> bool {
    // Linux mounts USB drives under /run/media/<user>/..., so keep those.
    mount.starts_with("/run/media") || !HIDDEN.iter().any(|hidden| mount.starts_with(hidden))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_system_mounts() {
        assert!(!is_user_visible(Path::new("/System/Volumes/Data")));
        assert!(!is_user_visible(Path::new("/proc")));
        assert!(is_user_visible(Path::new("/")));
        assert!(is_user_visible(Path::new("/Volumes/USB Stick")));
        assert!(is_user_visible(Path::new("/run/media/alice/USB")));
        assert!(!is_user_visible(Path::new("/run/user/1000")));
    }

    #[test]
    fn the_main_disk_is_listed_first() {
        let volumes = list();
        assert!(!volumes.is_empty());
        if cfg!(unix) {
            assert_eq!(volumes[0].mount_point, "/");
        }
    }
}
