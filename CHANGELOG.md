# Changelog

All notable changes are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Tidybara: Tidybara Disk, Tidybara Dev and Tidybara Apps in one window, with one Cleanup
  basket for everything you pick.
- Tidybara Disk: see what uses space on a disk or folder as a tree, treemap and
  sunburst, and move what you pick to the Trash.
- Tidybara Dev: find `node_modules`, `target/`, `.venv` and other folders that
  developer tools rebuild on their own, plus tool caches, Docker, simulators
  and AI models.
- Tidybara Apps: remove apps with everything they keep in your Library, and find
  what removed apps left behind.
- Daylight and Ember themes.
- AI helper in every app, off until turned on: ask about the scan in a panel on
  the right and get suggestions to tick and add to Cleanup. It runs on your own
  Claude Code and sends only names, paths, sizes and dates. Tidybara Dev suggests
  only build folders and caches, Tidybara Apps only whole apps, and in Tidybara the
  helper is about the section shown.
- AI helper: point a question at a file or folder. Right-click an item and
  choose Ask AI Helper About This, or use Add a file or folder to search the
  scan or pick anything on your Mac in Finder (measured apart, names and sizes
  only). New Chat clears the chat and its suggestions.
- AI helper: see which model answers and change it (Default, Haiku, Sonnet, Opus
  or Fable), or how hard it thinks (Low to Max), without losing the chat, and
  drag the panel's edge to resize it. All are remembered.
- AI helper: what it looked at is one line that opens to show each step.
- ⌘ click an item in a list or a map to put it in Cleanup, or take it out.
- Tidybara Disk: scanning a whole disk shows its hidden space, what is in use but
  in no folder, and explains what it is. The total now matches what macOS says.
- Tidybara Disk: the folders it could not open are listed by who could open them:
  you (with Full Disk Access), an administrator, or nobody.

### Changed

- Menus have an icon beside every item, and everything you can click shows the
  pointing hand and a hover color.
- Spacing is the same across the apps, and messages float clear of the window's
  edges and the AI helper.
- Tidybara Apps: every other shelf has a light band behind it, so neighboring
  shelves are easy to tell apart.

### Fixed

- Tidybara Disk: the Full Disk Access banner no longer counts folders that access
  doesn't open, and offers to scan again once access is on.
- The strip around a banner has the window's own color.
- Items inside a folder scanned apart from the rest are found by their path
  even when that folder sits under the scanned one (Tidybara Apps' apps).
- Messages always sit in the bottom right corner with the same margin, also while
  a new scan hides the Cleanup bar.
- Tidybara Dev: asking for a scan while one runs no longer loses what that scan finds
  in tools such as Docker.
- Deleting a folder permanently never reaches a disk mounted inside it: Tidybara
  refuses and says to eject that disk first.
- Deleting permanently never follows a link that another program puts in place of
  a folder meanwhile, and no longer stops when something in the folder is gone
  already.
- Tidybara Dev: Docker clean-up only ever touches this Mac's Docker, not a server your
  Docker commands are set to use.
- A folder whose delete stops halfway shows the size of what is left right away; before,
  it kept its old size until the next scan.
- AI helper: suggestions stay on the right items after a new scan, a long question
  no longer stops the window, and a Claude Code that doesn't answer or is too old is
  named as such.

### Security

- Tidybara Apps: what the administrator's step moves to the Trash keeps its owner.
  Before, a system file that another program had hard-linked into it could have
  been handed to the current user.
