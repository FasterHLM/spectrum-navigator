#!/usr/bin/env bash
# macOS package of Spectrum Navigator: dist/spectrum-navigator_<ver>_macos-arm64.dmg with
# "Spectrum Navigator.app" (Apple Silicon, ad-hoc signed), an Applications link and the
# install note. Run on a Mac from anywhere: packaging/macos.sh
# Needs the Command Line Tools (xcode-select --install) and Rust (https://rustup.rs).
# With --install the app is also copied into /Applications: a copy built on this Mac
# was never downloaded, so it starts with no Gatekeeper question.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
target=${CARGO_TARGET_DIR:-$root/target}
triple=aarch64-apple-darwin

# The package version is the program's own; 2.0.0 is published as 2.0, 2.0.10 stays.
# (tr: a Windows checkout has CRLF lines.)
ver=$(tr -d '\r' < gui/Cargo.toml | sed -n 's/^version = "\(.*\)"/\1/p' | head -1)
ver=$(echo "$ver" | sed -E 's/^([0-9]+\.[0-9]+)\.0$/\1/')
# In the file names: 2.0 is published as 2_0f (SN_SUFFIX, as in release.yml).
tag="$(echo "$ver" | tr . _)${SN_SUFFIX-f}"

if command -v rustup > /dev/null; then rustup target add "$triple" > /dev/null; fi
# The oldest macOS, the same as LSMinimumSystemVersion below (and Rust's default).
export MACOSX_DEPLOYMENT_TARGET=11.0
cargo build --release --locked -p zxsn-gui --bin sn --target "$triple"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo run -q --release --locked -p zxsn-gui --example icon_png -- "$work/sn-1024.png" 1024

stage="$work/dmg"
app="$stage/Spectrum Navigator.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$target/$triple/release/sn" "$app/Contents/MacOS/sn"
# Contents/Resources/sn.toml is the template of the settings; the program keeps them in
# ~/Library/Application Support/Spectrum Navigator/sn.toml (the signed app is never written).
cp assets/sn.toml "$app/Contents/Resources/"
set="$work/sn.iconset"
mkdir "$set"
for s in 16 32 128 256 512; do
  sips -z $s $s "$work/sn-1024.png" --out "$set/icon_${s}x${s}.png" > /dev/null
  sips -z $((s*2)) $((s*2)) "$work/sn-1024.png" --out "$set/icon_${s}x${s}@2x.png" > /dev/null
done
iconutil -c icns "$set" -o "$app/Contents/Resources/sn.icns"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Spectrum Navigator</string>
  <key>CFBundleDisplayName</key><string>Spectrum Navigator</string>
  <key>CFBundleIdentifier</key><string>io.github.fasterhlm.spectrum-navigator</string>
  <key>CFBundleExecutable</key><string>sn</string>
  <key>CFBundleIconFile</key><string>sn</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$ver</string>
  <key>CFBundleVersion</key><string>$ver</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
  <key>NSPrincipalClass</key><string>NSApplication</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
# The oldest macOS it runs on, as xpeccy-plus checks its bundle: Info.plist says it,
# and the binary must not ask for a newer one (dyld would refuse the app there).
floor=$(plutil -extract LSMinimumSystemVersion raw "$app/Contents/Info.plist")
minos=$(vtool -show-build "$app/Contents/MacOS/sn" | awk '$1 == "minos" { print $2 }')
echo "LSMinimumSystemVersion $floor, binary minos $minos"
if awk -v a="$minos" -v b="$floor" 'BEGIN { split(a, x, "."); split(b, y, "."); exit !(x[1] * 100 + x[2] > y[1] * 100 + y[2]) }'; then
  echo "the binary needs macOS $minos, Info.plist says $floor"; exit 1
fi

# Ad-hoc signature (no Apple developer certificate): enough for Apple Silicon to run the
# program; a downloaded copy still needs "Open Anyway" once (see the install note).
xattr -cr "$app"
codesign --force --deep --sign - --identifier io.github.fasterhlm.spectrum-navigator "$app"
codesign --verify --deep --strict --verbose=2 "$app"

ln -s /Applications "$stage/Applications"
cp README.ru.md README.en.md DESCRIPTION.md LICENSE "$stage/"
# the guide and the format descriptions in all languages, as in bin/
cp docs/read_me.ru.md "$stage/"
cp docs/formats.ru.md docs/formats-spec.ru.md "$stage/"
for l in en es it sk cz pl; do cp "docs/read_me.$l.md" "docs/formats.$l.md" "docs/formats-spec.$l.md" "$stage/"; done
cp packaging/macos-install.txt "$stage/Установка - Install.txt"
# As xpeccy-plus makes its .dmg, which opens on other Macs: HFS+ and no signature on the
# image itself. An ad-hoc signed image is judged by Gatekeeper on its own and fails, and
# then the app in it is refused with no "Open Anyway" offered.
mkdir -p dist
out="dist/spectrum-navigator_${tag}_macos-arm64.dmg"
hdiutil create -volname "Spectrum Navigator" -srcfolder "$stage" -fs HFS+ -ov -format UDZO "$out" > /dev/null
ls -l "$out"

if [ "${1:-}" = "--install" ]; then
  rm -rf "/Applications/Spectrum Navigator.app"
  ditto "$app" "/Applications/Spectrum Navigator.app"
  echo "installed: /Applications/Spectrum Navigator.app"
fi
