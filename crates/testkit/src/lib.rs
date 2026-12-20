//! What the apps' window tests share: temporary folders with names that stay the same
//! from run to run, settings kept in memory, and screenshots on request.

use egui_kittest::Harness;
use std::collections::HashMap;
use std::path::Path;

/// A temporary folder named after `app` and the running test (not a random name), so a
/// test's screenshots come out the same on every run.
///
/// Fixed names would let two test runs at once (two terminals, an editor and a terminal)
/// delete each other's folders, so the first call takes a lock that a second run waits on
/// until the first one ends.
pub fn temp_dir(app: &str) -> tempfile::TempDir {
    static LOCK: std::sync::OnceLock<std::fs::File> = std::sync::OnceLock::new();
    LOCK.get_or_init(|| {
        let file = std::fs::File::create(std::env::temp_dir().join("ck-tests.lock"))
            .expect("create the test lock");
        file.lock().expect("wait for the other test run");
        file
    });
    thread_local!(static MADE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
    let n = MADE.with(|made| made.replace(made.get() + 1));
    let thread = std::thread::current();
    let test = thread
        .name()
        .unwrap_or("test")
        .rsplit("::")
        .next()
        .unwrap_or("test");
    let name = format!("ck-{app}-{test}-{n}");
    let _ = std::fs::remove_dir_all(std::env::temp_dir().join(&name));
    tempfile::Builder::new()
        .prefix(&name)
        .rand_bytes(0)
        .tempdir()
        .unwrap()
}

/// Settings kept in memory, as eframe keeps them on disk between launches.
#[derive(Default)]
pub struct MemoryStorage(HashMap<String, String>);

impl eframe::Storage for MemoryStorage {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }
    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }
    fn flush(&mut self) {}
}

/// Saves a picture of the window as `name`.png in the folder the environment variable
/// `folder_var` names, when it is set.
pub fn screenshot<State>(harness: &mut Harness<'_, State>, folder_var: &str, name: &str) {
    let Some(dir) = std::env::var_os(folder_var) else {
        return;
    };
    let image = harness.render().expect("render the window");
    image
        .save(Path::new(&dir).join(format!("{name}.png")))
        .expect("save the screenshot");
}
