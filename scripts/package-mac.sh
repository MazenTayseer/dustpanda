#!/bin/bash
# Makes the Dustpanda .dmg people download: one app for Apple silicon and Intel Macs, with the
# licenses of everything inside it. Needs cargo-bundle, cargo-about and both Rust targets.
#
#   scripts/package-mac.sh    # writes target/dist/Dustpanda-<version>.dmg and its checksum
set -euo pipefail
cd "$(dirname "$0")/.."

arm=aarch64-apple-darwin
intel=x86_64-apple-darwin
version=$(sed -n 's/^version = "\(.*\)"/\1/p' apps/hub/Cargo.toml)
dist=target/dist
app=$dist/disk/Dustpanda.app
dmg=Dustpanda-$version.dmg

export MACOSX_DEPLOYMENT_TARGET=11.0
# Keeps this computer's folder names, such as the home folder, out of the app.
export RUSTFLAGS="--remap-path-prefix=$PWD=/dustpanda --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"

cargo build --release --locked -p hub --target "$arm" --target "$intel"
(cd apps/hub && cargo bundle --release --format osx --target "$arm")

rm -rf "$dist"
mkdir -p "$dist/disk"
cp -R "target/$arm/release/bundle/osx/Dustpanda.app" "$app"
lipo -create "target/$arm/release/hub" "target/$intel/release/hub" -output "$app/Contents/MacOS/hub"
/usr/libexec/PlistBuddy -c "Add :LSMinimumSystemVersion string $MACOSX_DEPLOYMENT_TARGET" \
    "$app/Contents/Info.plist"

licenses=$app/Contents/Resources/Licenses
mkdir "$licenses"
cp LICENSE-MIT LICENSE-APACHE crates/ui/assets/fonts/OFL-*.txt "$licenses/"
cargo about generate --locked --fail --manifest-path apps/hub/Cargo.toml \
    --output-file "$licenses/Libraries.txt" about.hbs

# "-" signs without a certificate. macOS still warns about the app, but without this it calls
# a downloaded copy damaged and offers no way to open it.
codesign --force --sign - --identifier app.dustpanda.mac "$app"
codesign --verify --strict --all-architectures "$app"

ln -s /Applications "$dist/disk/Applications"
# Now and then macOS holds on to the new disk image for a moment.
for try in 1 2 3; do
    hdiutil create -quiet -ov -volname Dustpanda -srcfolder "$dist/disk" -format UDZO "$dist/$dmg" && break
    [ "$try" -lt 3 ] || exit 1
    sleep 5
done
rm -r "$dist/disk"
(cd "$dist" && shasum -a 256 "$dmg" > "$dmg.sha256")
echo "$dist/$dmg"
