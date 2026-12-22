//! Lists the mounted disks ("volumes") shown on the start screen and in the Scan Folder menu.

use std::path::Path;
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
        println!("{volumes:#?}");
        assert!(!volumes.is_empty());
        if cfg!(unix) {
            assert_eq!(volumes[0].mount_point, "/");
        }
    }
}
