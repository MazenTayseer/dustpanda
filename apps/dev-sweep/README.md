# Dustpanda Dev

Clears the folders your build tools rebuild on their own: `node_modules`,
Rust's `target`, Python virtual environments and caches, Gradle and Xcode
build data, and web build caches. Dustpanda Dev groups them by project, shows
when you last worked on each project, and moves the ones you choose to the
Trash. Everything it finds comes back the next time you install or build.

Written in pure Rust with [egui](https://github.com/emilk/egui), on the
Dustpanda shared code: scanning and removal from `crates/sweep`, the
cleanup flow (the Cleanup bar, the review, Settings) from `crates/flows`,
and the look from the UI kit in `crates/ui`.

## Run it

You need Rust and (on macOS) the Xcode Command Line Tools.

```sh
cargo run --release -p devsweep                  # from the workspace root
cargo run --release -p devsweep -- ~/Projects    # and scan a folder right away
```

## Build an installable app

```sh
cargo install cargo-bundle --locked   # once
cargo bundle --release                # in apps/dev-sweep: "../../target/release/bundle/osx/Dustpanda Dev.app"
```

## What it finds

Two kinds, shown on two tabs over the map, **in projects** and **in tool
caches**, so a project's own build folders are never mixed up with the caches
your tools share between all projects. Both go to the same Cleanup.

### In projects

A folder counts only when the file that makes it rebuildable sits beside it,
so a folder that merely has the same name is left alone. Junk is never looked
into for more junk (a `node_modules` inside a `node_modules` counts once).

| Folder | Only when beside it | Kind | Comes back with |
|---|---|---|---|
| `node_modules` | `package.json` | Node | `npm install` (or pnpm, yarn) |
| `target` | `Cargo.toml` | Rust | `cargo build` |
| `.venv`, `venv` | `pyproject.toml`, `requirements.txt`, `setup.py` | Python | creating the environment again |
| `.gradle`, `build` | `build.gradle(.kts)` | Java/Gradle | `gradle build` |
| `Pods` | `Podfile` | Apple | `pod install` |
| `.next`, `.nuxt`, `.turbo`, `.parcel-cache` | `package.json` | Web build | the next build |
| `__pycache__`, `.pytest_cache`, `.mypy_cache` | | Python caches | on its own |

A project is the nearest git repository around the junk; outside one, the
nearest folder with a project file; failing that, the folder the junk sits
in. "Last touched" is the newest file in the project outside its junk and
`.git`.

### Tool caches

Looked for in your home folder with every scan, whatever folder you scan.
Grouped by tool, in three sections: download and build caches, containers
and simulators, and AI models. "Last used" is the newest file in the tool's
items.

**Download and build caches** come back on their own:

| Tool | Folder | Comes back with |
|---|---|---|
| Xcode | `~/Library/Developer/Xcode/DerivedData` | the next Xcode build |
| Gradle | `~/.gradle/caches`, `~/.gradle/wrapper/dists` | the next Gradle build |
| npm | `~/.npm/_cacache` | the next `npm install` |
| Yarn | `~/Library/Caches/Yarn`, `~/.cache/yarn` | the next `yarn install` |
| Cargo | `~/.cargo/registry`, `~/.cargo/git` | the next `cargo build` |
| pip | `~/Library/Caches/pip`, `~/.cache/pip` | the next `pip install` |
| Homebrew | `~/Library/Caches/Homebrew` | when Homebrew next needs it |
| CocoaPods | `~/Library/Caches/CocoaPods` | the next `pod install` |
| Go | `~/Library/Caches/go-build`, `~/.cache/go-build` | the next `go build` |

**Containers and simulators** are asked of their tools, and each tool clears
its own with its own command (shown before anything runs; no shell is used):

| Tool | Row | Cleared with | Comes back with |
|---|---|---|---|
| Docker | Images not in use | `docker image prune -a -f` | the next pull or build |
| Docker | Build cache | `docker builder prune -a -f` | the next build, slower the first time |
| Docker | Stopped containers | `docker container prune -f` | not at all: what changed inside them is lost |
| Simulators | each runtime no simulator uses | `xcrun simctl runtime delete <id>` | downloading it again in Xcode |
| Simulators | Unavailable simulators | `xcrun simctl delete unavailable` | not needed: they can't run |
| Simulators | Device support, a row per OS version (iOS, watchOS, tvOS) | the Trash | connecting the device again |

Docker is read with `docker system df` while Docker is running; when it
isn't, its disk image shows as one kept row. Only this Mac's Docker is read and
cleared, also when your Docker commands are set to use a server. Simulators are read with `xcrun
simctl` only when Xcode itself is installed, so the command line tools never
offer to install themselves.

**AI models** come back only by downloading them again, often several
gigabytes, so the app says so in warm text and **Every cache but AI models**
in Add in Bulk leaves them out:

| Tool | Where | A row per | Goes |
|---|---|---|---|
| Ollama | `~/.ollama/models` | model (`llama3.1:70b`) | its manifest and the files only it uses, to the Trash |
| LM Studio | `~/.lmstudio/models`, `~/.cache/lm-studio/models` | model (publisher/model) | to the Trash |
| Hugging Face | `~/.cache/huggingface/hub` | model, dataset or space (`openai/whisper-large-v3`) | to the Trash |

Ollama is read from its files, not through `ollama rm`, so it works without
the Ollama server running. A model whose manifest can't be read leaves the
whole folder as one row, since no model could then say which files are only
its own.

**Kept**, shown with a lock and never added to Cleanup: Docker's volumes
(your databases and uploads), Docker's disk image when Docker isn't running,
simulators in use (their apps and data), and Ollama files shared by several
models. They count in a "+ kept" total of their own, not in what can be
cleared.

Only the default places are read: `OLLAMA_MODELS` and `HF_HOME` are not.

Left out on purpose: Maven's `~/.m2` (it can hold artifacts only built on
this Mac), pnpm's store (projects link into it), Xcode's Archives (your own
builds), and Go's module cache (its files are read-only).

## Using it

- Tick a folder, or a whole project, to add it to Cleanup. **Add in Bulk**
  adds every project untouched for 1, 3, 6 or 12 months, or everything of one
  kind.
- The list and the map color each project by how long it has been untouched,
  in six steps named in the legend (colder in Daylight, hotter in Ember, means
  older). Sort the list oldest or biggest first.
- Click a build folder, or double-click a project on the map, to see that
  project's build folders in the map; Back returns to all projects.
- Settings (the gear, or ⌘,) switches between the Daylight and Ember
  themes, or matches your Mac's appearance.
- **Review & Move to Trash** lists what goes and how each comes back. Items go
  to the Trash, so they can be put back; deleting for good is a separate,
  confirmed choice. When Cleanup holds items a tool clears itself, the button
  reads **Review & Clear**, and the review shows each command and says it
  can't be undone. The tools run in the background; a note says how much was
  freed, or what the tool said went wrong.

## Layout

```
src/
  rules.rs           what counts as junk, and the walk that finds it
  report.rs          junk grouped into projects, with sizes and last-touched dates
  ui/
    app.rs           the app state, the screen layout, and what each action does
    welcome.rs       the first page: what each place had to clear
    results.rs       the header over the map, the details strip, "Nothing to clear"
    list.rs          the folder panel: projects and their build folders, Add in Bulk
    map.rs           the map of projects, or of one project's build folders
    places_menu.rs   the menu under "Scan Folder…"
    tests.rs         the app run headless (DEVSWEEP_SCREENSHOTS=<dir> saves pictures)
examples/find.rs     times a scan and the junk search on a folder
assets/icons/        app icons (icon.svg is the source, icon-small.svg for 32 and 48 px, icon-tiny.svg for 16 px; the PNG, ICNS and ICO are rendered from them)
```
