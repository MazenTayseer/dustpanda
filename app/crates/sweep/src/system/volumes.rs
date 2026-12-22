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
    points.extend(every_mount().iter().map(mounted_on));
    points.sort();
    points.dedup();
    points
}

/// What is in use on a disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiskUse {
    /// Bytes in use, whether they are in folders or not.
    pub used: u64,
    /// The part in volumes macOS keeps for itself (starting up, swap memory, updates),
    /// which are not in the disk's folders.
    pub own_volumes: u64,
}

/// What is in use on the disk that starts this Mac, when `root` is that whole disk.
/// `None` for any other folder and on other systems.
///
/// The disk is an APFS container that several volumes share. macOS shows two of them as
/// one ("/" and its Data volume) and keeps the others out of sight.
pub fn disk_use(root: &Path) -> Option<DiskUse> {
    #[cfg(target_os = "macos")]
    {
        if root != Path::new("/") {
            return None;
        }
        let mounts: Vec<(PathBuf, String)> = every_mount()
            .iter()
            .map(|m| (mounted_on(m), device(m)))
            .collect();
        let system = volume_id(&mounts.iter().find(|(at, _)| at == root)?.1)?.to_owned();
        let container = &system[..system.rfind('s')?];
        let (mut own_volumes, mut others) = (0, 0);
        let mut seen = vec![system.as_str()];
        for (at, device) in &mounts {
            let Some(volume) = volume_id(device) else {
                continue;
            };
            let shared = volume
                .rfind('s')
                .is_some_and(|end| &volume[..end] == container);
            // An update can mount a volume a second time.
            if !shared || seen.contains(&volume) {
                continue;
            }
            seen.push(volume);
            if at == Path::new("/System/Volumes/Data") {
                continue;
            }
            let used = volume_use(at).unwrap_or(0);
            if at.starts_with("/System/Volumes") {
                own_volumes += used;
            } else {
                // A volume somebody added: a disk of its own in the list of places.
                others += used;
            }
        }
        Some(DiskUse {
            used: container_use(root)?.saturating_sub(others),
            own_volumes,
        })
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = root;
        None
    }
}

/// "/dev/disk3s1s1" -> "disk3s1": the volume, without the snapshot that is mounted of it.
#[cfg(any(target_os = "macos", test))]
fn volume_id(device: &str) -> Option<&str> {
    let name = device.strip_prefix("/dev/")?;
    let numbers = name.strip_prefix("disk")?;
    let mut ends = numbers.match_indices('s').map(|(i, _)| i + "disk".len());
    ends.next()?;
    Some(ends.next().map_or(name, |end| &name[..end]))
}

/// The bytes in use in the whole container that holds `path`.
#[cfg(target_os = "macos")]
fn container_use(path: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut stats = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: `path` ends with a zero, and the call fills in `stats` when it returns 0.
    let stats = unsafe {
        if libc::statfs(path.as_ptr(), stats.as_mut_ptr()) != 0 {
            return None;
        }
        stats.assume_init()
    };
    Some(stats.f_blocks.saturating_sub(stats.f_bfree) * u64::from(stats.f_bsize))
}

/// The bytes one volume uses of the container it shares.
#[cfg(target_os = "macos")]
fn volume_use(mount: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    /// What the call hands back: its own length, then the one number asked for.
    #[repr(C, packed(4))]
    struct Answer {
        length: u32,
        used: libc::off_t,
    }
    let path = std::ffi::CString::new(mount.as_os_str().as_bytes()).ok()?;
    let mut ask = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: 0,
        volattr: libc::ATTR_VOL_INFO | libc::ATTR_VOL_SPACEUSED,
        dirattr: 0,
        fileattr: 0,
        forkattr: 0,
    };
    let mut answer = Answer { length: 0, used: 0 };
    // SAFETY: `path` ends with a zero; the call reads `ask` and writes at most
    // `size_of::<Answer>()` bytes to `answer`, which is plain numbers.
    let failed = unsafe {
        libc::getattrlist(
            path.as_ptr(),
            (&raw mut ask).cast(),
            (&raw mut answer).cast(),
            size_of::<Answer>(),
            0,
        )
    };
    let whole = answer.length as usize == size_of::<Answer>();
    (failed == 0 && whole).then(|| u64::try_from(answer.used).unwrap_or(0))
}

#[cfg(target_os = "macos")]
fn every_mount() -> Vec<libc::statfs> {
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
}

/// Where a disk is mounted.
#[cfg(target_os = "macos")]
fn mounted_on(mount: &libc::statfs) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    // SAFETY: the system ends the name with a zero, inside its fixed-size field.
    let name = unsafe { std::ffi::CStr::from_ptr(mount.f_mntonname.as_ptr()) };
    PathBuf::from(std::ffi::OsStr::from_bytes(name.to_bytes()))
}

/// The device a mount shows ("/dev/disk3s5").
#[cfg(target_os = "macos")]
fn device(mount: &libc::statfs) -> String {
    // SAFETY: as in `mounted_on`.
    let name = unsafe { std::ffi::CStr::from_ptr(mount.f_mntfromname.as_ptr()) };
    name.to_string_lossy().into_owned()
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
    fn a_volume_is_named_without_its_snapshot() {
        assert_eq!(volume_id("/dev/disk3s1s1"), Some("disk3s1"));
        assert_eq!(volume_id("/dev/disk13s5"), Some("disk13s5"));
        assert_eq!(volume_id("/dev/disk4"), None);
        assert_eq!(volume_id("devfs"), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_whole_disk_is_measured_and_nothing_else() {
        assert_eq!(disk_use(Path::new("/Users")), None);
        let disk = disk_use(Path::new("/")).unwrap();
        assert!(disk.own_volumes < disk.used, "{disk:?}");
        assert!(disk.used < list()[0].total_bytes, "{disk:?}");
        // macOS starts up from a volume of its own, so there is always something.
        assert!(disk.own_volumes > 0, "{disk:?}");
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
