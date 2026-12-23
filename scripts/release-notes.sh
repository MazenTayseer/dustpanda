#!/bin/bash
# Prints the start of a release's notes, for the draft on GitHub: a place to say what is new,
# and how to open an app that isn't signed. The commits since the last release are in a
# comment, which shows while editing the draft and not on the page.
#
#   scripts/release-notes.sh v0.2.0
set -euo pipefail
cd "$(dirname "$0")/.."

tag=$1
echo "## What’s new"
echo
echo "- "
echo
if last=$(git describe --tags --abbrev=0 --match 'v*' "$tag^" 2>/dev/null); then
    echo "<!-- Commits since $last, to help you write the list above:"
    # "--" could end the comment early.
    git log --no-merges --format='- %s' "$last..$tag" | sed 's/--/- -/g'
    echo "-->"
    echo
fi
cat <<NOTES
## Install

For macOS 11 or newer, on Apple silicon and Intel Macs.

1. Open \`Tidybara-${tag#v}.dmg\` and drag Tidybara to Applications.
2. Open Tidybara. macOS blocks it, because it isn't signed with an Apple certificate.
3. Go to **System Settings › Privacy & Security** and choose **Open Anyway**.

You only do this once per version. After an update, you may have to allow Full Disk Access again.
NOTES
