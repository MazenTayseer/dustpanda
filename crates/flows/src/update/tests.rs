use super::*;

#[test]
fn versions_compare_by_number() {
    assert!(numbers("0.1.10") > numbers("0.1.9"));
    assert!(numbers("1.0.0") > numbers("0.99.99"));
    for not_one in [
        "", "1", "1.2", "1.2.3.4", "1.2.x", "1.2.+3", "1..3", "../1.2.3",
    ] {
        assert_eq!(numbers(not_one), None, "{not_one}");
    }
}

#[test]
fn only_an_app_that_can_be_replaced_is_one() {
    let of = |path: &str| bundle_of(Path::new(path));
    assert_eq!(
        of("/Applications/Dustpanda.app/Contents/MacOS/hub"),
        Some(PathBuf::from("/Applications/Dustpanda.app"))
    );
    for not_one in [
        "/Users/ada/dustpanda/target/debug/hub",
        "/Volumes/Dustpanda/Dustpanda.app/Contents/MacOS/hub",
        "/private/var/folders/x/T/AppTranslocation/1-2/d/Dustpanda.app/Contents/MacOS/hub",
    ] {
        assert_eq!(of(not_one), None, "{not_one}");
    }
}

#[test]
fn a_swap_that_fails_leaves_the_app() {
    let folder = tempfile::tempdir().unwrap();
    let app = folder.path().join("Dustpanda.app");
    fs::create_dir(&app).unwrap();
    fs::write(app.join("version"), "old").unwrap();
    // Nothing is waiting.
    assert!(swap(&app).is_err());
    assert_eq!(fs::read_to_string(app.join("version")).unwrap(), "old");
}

/// The whole way, with macOS's own tools and a made-up GitHub on this computer.
#[cfg(target_os = "macos")]
mod whole {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    /// Makes a signed app that says it is `version`, of the app `id`.
    fn make_app(app: &Path, id: &str, version: &str) {
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        fs::copy("/usr/bin/true", app.join("Contents/MacOS/hub")).unwrap();
        fs::write(
            app.join("Contents/Info.plist"),
            format!(
                r#"<?xml version="1.0"?><plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{id}</string>
<key>CFBundleExecutable</key><string>hub</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>{version}</string></dict></plist>"#
            ),
        )
        .unwrap();
        run(Command::new("/usr/bin/codesign")
            .args(["--force", "--sign", "-"])
            .arg(app))
        .unwrap();
    }

    fn version_of(app: &Path) -> String {
        let plist = app.join("Contents/Info.plist");
        run(Command::new("/usr/libexec/PlistBuddy")
            .args(["-c", "Print :CFBundleShortVersionString"])
            .arg(plist))
        .unwrap()
        .trim()
        .to_owned()
    }

    /// A made-up GitHub whose latest release is 0.2.0, with this disk image and checksum.
    fn serve(image: Vec<u8>, checksum: String) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let releases = format!("http://{}/releases", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                let request = lines.next().unwrap().unwrap();
                while lines.next().is_some_and(|line| !line.unwrap().is_empty()) {}
                let path = request.split(' ').nth(1).unwrap();
                let (head, body): (&str, &[u8]) = match path {
                    "/releases/latest" => ("302 Found\r\nLocation: /releases/tag/v0.2.0", b""),
                    "/releases/tag/v0.2.0" => ("200 OK", b""),
                    "/releases/download/v0.2.0/Dustpanda-0.2.0.dmg" => ("200 OK", &image),
                    "/releases/download/v0.2.0/Dustpanda-0.2.0.dmg.sha256" => {
                        ("200 OK", checksum.as_bytes())
                    }
                    _ => ("404 Not Found", b""),
                };
                let length = body.len();
                let _ = write!(
                    stream,
                    "HTTP/1.1 {head}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
                );
                let _ = stream.write_all(body);
            }
        });
        releases
    }

    struct Set {
        _folder: tempfile::TempDir,
        app: PathBuf,
        updates: Updates,
    }

    impl Set {
        /// Version `current` of the app, and a release of the app `id` that says it is `version`.
        fn new(current: &'static str, id: &str, version: &str, checksum: Option<&str>) -> Set {
            let folder = tempfile::tempdir().unwrap();
            let app = folder.path().join("Applications/Dustpanda.app");
            make_app(&app, BUNDLE_ID, current);
            let disk = folder.path().join("disk");
            make_app(&disk.join("Dustpanda.app"), id, version);
            let image = folder.path().join("release.dmg");
            run(Command::new("/usr/bin/hdiutil")
                .args(["create", "-quiet", "-format", "UDZO", "-srcfolder"])
                .arg(&disk)
                .arg(&image))
            .unwrap();
            let sum = run(Command::new("/usr/bin/shasum")
                .args(["-a", "256"])
                .arg(&image));
            let sum = checksum.map_or(sum.unwrap(), str::to_owned);
            let updates = Updates {
                state: Arc::default(),
                current,
                releases: serve(fs::read(&image).unwrap(), sum),
                protocol: "=http",
                app: Some(app.clone()),
            };
            Set {
                _folder: folder,
                app,
                updates,
            }
        }

        fn finish(&self) -> State {
            self.updates.start(|| {});
            let deadline = Instant::now() + Duration::from_secs(60);
            while self.updates.state().working() {
                assert!(Instant::now() < deadline, "the update never ended");
                std::thread::sleep(Duration::from_millis(20));
            }
            self.updates.state()
        }

        /// Whether the app is still `version`, with nothing left next to it.
        fn is_only(&self, version: &str) -> bool {
            let beside = fs::read_dir(self.app.parent().unwrap()).unwrap().count();
            version_of(&self.app) == version && beside == 1
        }
    }

    #[test]
    fn a_newer_version_takes_the_apps_place_when_asked() {
        let set = Set::new("0.1.0", BUNDLE_ID, "0.2.0", None);
        assert_eq!(set.finish(), State::Ready("0.2.0".into()));
        assert_eq!(version_of(&set.app), "0.1.0", "not before it is asked for");
        assert!(set.updates.install());
        assert_eq!(set.updates.state(), State::Installed("0.2.0".into()));
        assert!(set.is_only("0.2.0"));
        check_app(&set.app, "0.2.0").unwrap();
    }

    #[test]
    fn quitting_installs_what_is_ready() {
        let set = Set::new("0.1.0", BUNDLE_ID, "0.2.0", None);
        set.finish();
        set.updates.quit();
        assert!(set.is_only("0.2.0"));
    }

    #[test]
    fn the_latest_version_stays() {
        for current in ["0.2.0", "0.3.0"] {
            let set = Set::new(current, BUNDLE_ID, "0.2.0", None);
            assert_eq!(set.finish(), State::Latest);
            assert!(set.is_only(current));
        }
    }

    #[test]
    fn a_download_that_is_wrong_changes_nothing() {
        let zeros = "0".repeat(64);
        for (id, version, checksum) in [
            (BUNDLE_ID, "0.2.0", Some(zeros.as_str())),
            (BUNDLE_ID, "0.2.0", Some("")),
            (BUNDLE_ID, "0.1.9", None),
            ("com.example.other", "0.2.0", None),
        ] {
            let set = Set::new("0.1.0", id, version, checksum);
            assert!(matches!(set.finish(), State::Failed(_)), "{id} {version}");
            assert!(!set.updates.install());
            set.updates.quit();
            assert!(set.is_only("0.1.0"));
        }
    }

    #[test]
    fn an_app_changed_after_signing_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let app = folder.path().join("Dustpanda.app");
        make_app(&app, BUNDLE_ID, "0.2.0");
        check_app(&app, "0.2.0").unwrap();
        fs::copy("/usr/bin/false", app.join("Contents/MacOS/hub")).unwrap();
        assert!(check_app(&app, "0.2.0").is_err());
    }

    #[test]
    fn a_folder_that_cant_be_changed_means_by_hand() {
        use std::os::unix::fs::PermissionsExt;
        let set = Set::new("0.1.0", BUNDLE_ID, "0.2.0", None);
        let parent = set.app.parent().unwrap();
        fs::set_permissions(parent, fs::Permissions::from_mode(0o555)).unwrap();
        let state = set.finish();
        fs::set_permissions(parent, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(state, State::ByHand("0.2.0".into()));
        assert!(set.is_only("0.1.0"));
    }

    #[test]
    fn no_connection_says_so_and_can_be_tried_again() {
        let mut set = Set::new("0.1.0", BUNDLE_ID, "0.2.0", None);
        let works = std::mem::replace(
            &mut set.updates.releases,
            "http://127.0.0.1:1/releases".into(),
        );
        assert_eq!(
            set.finish(),
            State::Failed("Can’t reach GitHub. Check your internet connection.".into())
        );
        set.updates.releases = works;
        assert_eq!(set.finish(), State::Ready("0.2.0".into()));
    }

    #[test]
    fn only_https_is_used() {
        let mut set = Set::new("0.1.0", BUNDLE_ID, "0.2.0", None);
        set.updates.protocol = Updates::new("0.1.0").protocol;
        assert!(matches!(set.finish(), State::Failed(_)));
    }
}
