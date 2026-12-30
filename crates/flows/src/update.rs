//! Updating the app from its releases on GitHub, on macOS and only when asked: "Check for
//! Updates" in Settings looks for a newer release, downloads it, checks it and puts it next
//! to the app. It takes the app's place when the person reopens the app, or quits it.
//!
//! macOS's own tools do the work (`curl`, `hdiutil`, `codesign`), so the app holds no
//! networking code. The checksum and signature catch a damaged download. That the release is
//! the project's own rests on HTTPS and GitHub: there is no Apple certificate to check.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const RELEASES: &str = "https://github.com/MazenTayseer/dustpanda/releases";
const BUNDLE_ID: &str = "app.dustpanda.mac";
/// Far more than a release has ever been (14 MB).
const LARGEST_DOWNLOAD: &str = "200000000";

/// How far an update is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// Nothing was asked for yet.
    #[default]
    Idle,
    Checking,
    /// There is nothing newer.
    Latest,
    Downloading(String),
    /// Checking the download and copying it next to the app.
    Preparing(String),
    /// This version is waiting next to the app.
    Ready(String),
    /// This version took the app's place; the running app is still the old one.
    Installed(String),
    /// There is a newer version, but the app can't be replaced where it is.
    ByHand(String),
    Failed(String),
}

impl State {
    /// Whether something is going on in the background.
    pub fn working(&self) -> bool {
        matches!(
            self,
            State::Checking | State::Downloading(_) | State::Preparing(_)
        )
    }
}

/// The app's updates. Clones share one state.
#[derive(Clone)]
pub struct Updates {
    state: Arc<Mutex<State>>,
    current: &'static str,
    /// The releases page, without a slash at its end.
    releases: String,
    /// What `curl` may use, also when it is sent on.
    protocol: &'static str,
    /// The app to replace, when it is one that can be.
    app: Option<PathBuf>,
}

impl Updates {
    /// Updates for the running app, which is version `current`.
    pub fn new(current: &'static str) -> Self {
        let app = std::env::current_exe().ok().and_then(|exe| bundle_of(&exe));
        Updates {
            state: Arc::default(),
            current,
            releases: RELEASES.to_owned(),
            protocol: "=https",
            app,
        }
    }

    /// The version that is running.
    pub fn current(&self) -> &'static str {
        self.current
    }

    pub fn state(&self) -> State {
        self.lock().clone()
    }

    /// The page with every release, for the browser.
    pub fn page(&self) -> String {
        format!("{}/latest", self.releases)
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Looks for a newer version in the background and gets it ready. `changed` is called
    /// whenever the state changes.
    pub fn start(&self, changed: impl Fn() + Send + 'static) {
        {
            let mut state = self.lock();
            if state.working() || matches!(*state, State::Ready(_) | State::Installed(_)) {
                return;
            }
            *state = State::Checking;
        }
        let updates = self.clone();
        std::thread::spawn(move || {
            let set = |state| {
                *updates.lock() = state;
                changed();
            };
            let end = updates.prepare(&set).unwrap_or_else(State::Failed);
            set(end);
        });
    }

    fn prepare(&self, set: &dyn Fn(State)) -> Result<State, String> {
        let latest = self.latest()?;
        if numbers(&latest) <= numbers(self.current) {
            return Ok(State::Latest);
        }
        let Some(app) = &self.app else {
            return Ok(State::ByHand(latest));
        };
        // Made first: without the right to change the folder, there is nothing to download for.
        let Ok(staging) = Staging::new(app) else {
            return Ok(State::ByHand(latest));
        };
        set(State::Downloading(latest.clone()));
        let work = WorkFolder::new()?;
        let image = self.download(&latest, &work.0)?;
        set(State::Preparing(latest.clone()));
        copy_app(&image, &work.0.join("mount"), &staging.new_app())?;
        check_app(&staging.new_app(), &latest)?;
        staging.keep();
        Ok(State::Ready(latest))
    }

    /// The newest release's version: the releases page sends `latest` on to its tag.
    fn latest(&self) -> Result<String, String> {
        let page = self.page();
        let end = self.curl(&["--head", "-o", "/dev/null", "-w", "%{url_effective}", &page])?;
        end.trim()
            .rsplit_once("/tag/v")
            .map(|(_, version)| version.to_owned())
            .filter(|version| numbers(version).is_some())
            .ok_or_else(|| "GitHub’s answer made no sense.".to_owned())
    }

    /// Downloads a version's disk image to `folder`, and checks it against its checksum.
    fn download(&self, version: &str, folder: &Path) -> Result<PathBuf, String> {
        let name = format!("Dustpanda-{version}.dmg");
        let url = format!("{}/download/v{version}/{name}", self.releases);
        let image = folder.join(&name);
        let to = image
            .to_str()
            .ok_or("The temporary folder can’t be used.")?;
        let expected = self.curl(&[&format!("{url}.sha256")])?;
        self.curl(&["-o", to, &url])?;
        let actual = run(Command::new("/usr/bin/shasum")
            .args(["-a", "256"])
            .arg(&image))?;
        match (first_word(&expected), first_word(&actual)) {
            (Some(expected), Some(actual)) if expected.eq_ignore_ascii_case(actual) => Ok(image),
            _ => Err("The download is damaged.".to_owned()),
        }
    }

    fn curl(&self, args: &[&str]) -> Result<String, String> {
        let output = Command::new("/usr/bin/curl")
            // First, so a settings file of the person's own changes nothing.
            .arg("-q")
            .args(["-fsSL", "--proto", self.protocol])
            .args(["--proto-redir", self.protocol])
            .args(["--connect-timeout", "15", "--max-redirs", "5"])
            // Gives up when nothing comes for half a minute.
            .args(["--speed-limit", "1", "--speed-time", "30"])
            .args(["--max-filesize", LARGEST_DOWNLOAD])
            .args(args)
            .stdin(Stdio::null())
            .output()
            .map_err(|err| format!("The download couldn’t start ({err})."))?;
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
        }
        Err(match output.status.code() {
            // No such host, no connection, too slow, cut off.
            Some(5 | 6 | 7 | 18 | 28 | 35 | 52 | 56) => {
                "Can’t reach GitHub. Check your internet connection.".to_owned()
            }
            _ => "GitHub didn’t give the update.".to_owned(),
        })
    }

    /// Puts the version that is ready in the app's place. False when there is none, or it
    /// failed (the state says why, and the app is as it was).
    pub fn install(&self) -> bool {
        let State::Ready(version) = self.state() else {
            return false;
        };
        let Some(app) = &self.app else { return false };
        let result = swap(app);
        let done = result.is_ok();
        *self.lock() = match result {
            Ok(()) => State::Installed(version),
            Err(err) => State::Failed(format!("The app couldn’t be replaced ({err}).")),
        };
        done
    }

    /// Installs the version that is ready, and closes the app to open it again as that one.
    pub fn reopen(&self, ctx: &egui::Context) {
        // Installed already when opening it again failed before.
        if !self.install() && !matches!(self.state(), State::Installed(_)) {
            return;
        }
        // Without the helper that opens it again, the person can: the new version is there.
        if self.reopen_after_quit().is_ok() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// Opens the app again once this process has ended.
    fn reopen_after_quit(&self) -> std::io::Result<()> {
        let Some(app) = &self.app else { return Ok(()) };
        // Gives up after a minute, when the app didn't quit after all.
        const WAIT: &str = r#"n=0
while kill -0 "$1" 2>/dev/null; do
    n=$((n + 1)); [ "$n" -gt 300 ] && exit 1
    sleep 0.2
done
exec /usr/bin/open "$2""#;
        let mut helper = Command::new("/bin/sh");
        // Its own group, so it isn't ended together with the app.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut helper, 0);
        helper
            .args(["-c", WAIT, "sh"])
            .arg(std::process::id().to_string())
            .arg(app)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(drop)
    }

    /// Before the app quits: a version that is ready takes its place, for the next time it
    /// is opened. One that is almost ready is waited for, so nothing is left half done.
    pub fn quit(&self) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while matches!(self.state(), State::Preparing(_)) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        match self.state() {
            State::Ready(_) => {
                self.install();
            }
            State::Downloading(_) => {
                if let Some(app) = &self.app {
                    let _ = fs::remove_dir_all(staging_folder(app));
                }
            }
            _ => {}
        }
    }
}

/// The updates of the app `ctx` belongs to; None for an app without releases of its own.
pub fn of(ctx: &egui::Context) -> Option<Updates> {
    let id = egui::Id::unique("updates");
    if let Some(updates) = ctx.data(|data| data.get_temp::<Updates>(id)) {
        return Some(updates);
    }
    let updates = Updates::new(kit::frame::release(ctx)?);
    set(ctx, updates.clone());
    Some(updates)
}

/// Uses `updates` for the app `ctx` belongs to.
fn set(ctx: &egui::Context, updates: Updates) {
    ctx.data_mut(|data| data.insert_temp(egui::Id::unique("updates"), updates));
}

/// Shows `state` in Settings, for tests of an app's window: nothing is looked for.
pub fn show_for_test(ctx: &egui::Context, current: &'static str, state: State) {
    let updates = Updates {
        app: None,
        ..Updates::new(current)
    };
    *updates.lock() = state;
    set(ctx, updates);
}

/// "1.2.3" as numbers to compare; None for anything else.
fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.split('.').map(|part| {
        let digits = !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        digits.then(|| part.parse().ok()).flatten()
    });
    let numbers = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(numbers)
}

fn first_word(text: &str) -> Option<&str> {
    text.split_whitespace().next()
}

/// The .app `exe` runs from, when it can be replaced: not on a disk image, and not the
/// hidden copy macOS runs a download from until it is moved.
fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    let is_app = macos.file_name() == Some(OsStr::new("MacOS"))
        && contents.file_name() == Some(OsStr::new("Contents"))
        && app.extension() == Some(OsStr::new("app"));
    let moves = app.starts_with("/Volumes")
        || app
            .components()
            .any(|part| part.as_os_str() == "AppTranslocation");
    (is_app && !moves).then(|| app.to_owned())
}

/// Where a new version waits: next to the app, so taking its place is only a rename.
fn staging_folder(app: &Path) -> PathBuf {
    app.with_file_name(".Dustpanda-update")
}

/// The folder a new version waits in, removed again unless it is kept.
struct Staging {
    folder: PathBuf,
    kept: bool,
}

impl Staging {
    fn new(app: &Path) -> std::io::Result<Self> {
        let folder = staging_folder(app);
        // One left behind when the app was ended by force.
        if folder.symlink_metadata().is_ok() {
            fs::remove_dir_all(&folder)?;
        }
        fs::create_dir(&folder)?;
        Ok(Staging {
            folder,
            kept: false,
        })
    }

    fn new_app(&self) -> PathBuf {
        self.folder.join("new.app")
    }

    fn keep(mut self) {
        self.kept = true;
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        if !self.kept {
            let _ = fs::remove_dir_all(&self.folder);
        }
    }
}

/// A temporary folder of this process, removed when done.
struct WorkFolder(PathBuf);

impl WorkFolder {
    fn new() -> Result<Self, String> {
        let since = std::time::UNIX_EPOCH
            .elapsed()
            .map_or(0, |time| time.as_nanos());
        let folder =
            std::env::temp_dir().join(format!("dustpanda-update-{}-{since}", std::process::id()));
        fs::create_dir(&folder)
            .map_err(|err| format!("There is no place for the download ({err})."))?;
        Ok(WorkFolder(folder))
    }
}

impl Drop for WorkFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Copies the app on the disk image `image` to `to`, with the image at `mount` meanwhile.
fn copy_app(image: &Path, mount: &Path, to: &Path) -> Result<(), String> {
    run(Command::new("/usr/bin/hdiutil")
        .args(["attach", "-quiet", "-nobrowse", "-readonly", "-noautoopen"])
        .arg("-mountpoint")
        .arg(mount)
        .arg(image))?;
    let copied = run(Command::new("/usr/bin/ditto")
        .arg(mount.join("Dustpanda.app"))
        .arg(to));
    let detach = |force: &[&str]| {
        run(Command::new("/usr/bin/hdiutil")
            .args(["detach", "-quiet"])
            .args(force)
            .arg(mount))
    };
    if detach(&[]).is_err() {
        // Now and then something is still looking at a new disk.
        let _ = detach(&["-force"]);
    }
    copied.map(drop)
}

/// Whether `app` is whole, is Dustpanda, and is the version that was asked for.
fn check_app(app: &Path, version: &str) -> Result<(), String> {
    run(Command::new("/usr/bin/codesign")
        .args(["--verify", "--strict", "--all-architectures"])
        .arg(app))?;
    let plist = app.join("Contents/Info.plist");
    let says = |key: &str| {
        run(Command::new("/usr/libexec/PlistBuddy")
            .args(["-c", &format!("Print :{key}")])
            .arg(&plist))
        .map(|text| text.trim().to_owned())
    };
    if says("CFBundleIdentifier")? == BUNDLE_ID && says("CFBundleShortVersionString")? == version {
        Ok(())
    } else {
        Err("The download isn’t the expected version of Dustpanda.".to_owned())
    }
}

/// Puts the version waiting next to `app` in its place. When that fails, `app` is as it was.
fn swap(app: &Path) -> std::io::Result<()> {
    let staging = staging_folder(app);
    let (new, old) = (staging.join("new.app"), staging.join("old.app"));
    fs::metadata(&new)?;
    fs::rename(app, &old)?;
    if let Err(err) = fs::rename(&new, app) {
        fs::rename(&old, app)?;
        return Err(err);
    }
    // The running app keeps what it has open.
    let _ = fs::remove_dir_all(&staging);
    Ok(())
}

/// Runs one of macOS's tools and returns what it printed.
fn run(command: &mut Command) -> Result<String, String> {
    let failed = |tool: &Command, why: &str| {
        let tool = Path::new(tool.get_program()).file_name();
        let tool = tool.unwrap_or_default().to_string_lossy();
        format!("The update couldn’t be opened ({tool}: {}).", why.trim())
    };
    match command.stdin(Stdio::null()).output() {
        Ok(output) if output.status.success() => {
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        }
        Ok(output) => Err(failed(command, &String::from_utf8_lossy(&output.stderr))),
        Err(err) => Err(failed(command, &err.to_string())),
    }
}

#[cfg(test)]
mod tests;
