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

### Fixed

- Items inside a folder scanned apart from the rest are found by their path
  even when that folder sits under the scanned one (Tidybara Apps' apps).
