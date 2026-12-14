#!/usr/bin/env bash
# Linux packages of Spectrum Navigator: dist/spectrum-navigator_<ver>_linux-x86_64.tar.gz
# and dist/spectrum-navigator_<ver>_amd64.deb (command /usr/bin/sn, menu entry, icons).
# Run from anywhere: packaging/linux.sh. Needs Rust (rustup.rs) and, on Debian/Ubuntu,
#   sudo apt-get install build-essential pkg-config libxkbcommon-dev libgl1-mesa-dev \
#     libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev
# The program needs the glibc it was built with or newer: build on an old distribution
# (Ubuntu 22.04) for the package to run on most. CARGO_TARGET_DIR is honoured.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
target=${CARGO_TARGET_DIR:-$root/target}

# The package version is the program's own; 2.0.0 is published as 2.0, 2.0.10 stays.
# (tr: a Windows checkout has CRLF lines.)
ver=$(tr -d '\r' < gui/Cargo.toml | sed -n 's/^version = "\(.*\)"/\1/p' | head -1)
ver=$(echo "$ver" | sed -E 's/^([0-9]+\.[0-9]+)\.0$/\1/')
# In the file names: 2.0 is published as 2_0f (SN_SUFFIX, as in release.yml).
tag="$(echo "$ver" | tr . _)${SN_SUFFIX-f}"

cargo build --release --locked -p zxsn-gui --bin sn
sizes="32 48 64 128 256 512"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for s in $sizes; do
  cargo run -q --release --locked -p zxsn-gui --example icon_png -- "$work/sn-$s.png" "$s"
done

mkdir -p dist
dir="spectrum-navigator_${tag}_linux-x86_64"
rm -rf "$work/$dir"
mkdir "$work/$dir"
# The program and its portable settings: nothing else is needed to run it.
cp "$target/release/sn" assets/sn.toml LICENSE "$work/$dir/"
# The guide and the format descriptions in four languages, as in bin/.
cp docs/read_me.ru.md "$work/$dir/"
cp docs/formats.ru.md docs/formats-spec.ru.md "$work/$dir/"
for l in en es it sk cz pl; do
  cp "docs/read_me.$l.md" "docs/formats.$l.md" "docs/formats-spec.$l.md" "$work/$dir/"
done
tar czf "dist/$dir.tar.gz" -C "$work" "$dir"

# The .deb: the command /usr/bin/sn, a menu entry and the icon in every size.
pkg="$work/deb/spectrum-navigator"
install -Dm755 "$target/release/sn" "$pkg/usr/bin/sn"
install -Dm644 -t "$pkg/usr/share/doc/spectrum-navigator" README.ru.md README.en.md
install -Dm644 DESCRIPTION.md "$pkg/usr/share/doc/spectrum-navigator/DESCRIPTION.md"
install -Dm644 LICENSE "$pkg/usr/share/doc/spectrum-navigator/copyright"
# The template of the settings; each user's are in ~/.config/spectrum-navigator/sn.toml.
install -Dm644 assets/sn.toml "$pkg/usr/share/spectrum-navigator/sn.toml"
# The guide, the format descriptions and the spec in four languages, as in bin/.
install -Dm644 docs/read_me.ru.md "$pkg/usr/share/doc/spectrum-navigator/read_me.ru.md"
install -Dm644 docs/formats.ru.md "$pkg/usr/share/doc/spectrum-navigator/formats.ru.md"
install -Dm644 docs/formats-spec.ru.md "$pkg/usr/share/doc/spectrum-navigator/formats-spec.ru.md"
for l in en es it sk cz pl; do
  install -Dm644 "docs/read_me.$l.md" "$pkg/usr/share/doc/spectrum-navigator/read_me.$l.md"
  install -Dm644 "docs/formats.$l.md" "$pkg/usr/share/doc/spectrum-navigator/formats.$l.md"
  install -Dm644 "docs/formats-spec.$l.md" "$pkg/usr/share/doc/spectrum-navigator/formats-spec.$l.md"
done
for s in $sizes; do
  install -Dm644 "$work/sn-$s.png" "$pkg/usr/share/icons/hicolor/${s}x${s}/apps/spectrum-navigator.png"
done
mkdir -p "$pkg/usr/share/applications" "$pkg/DEBIAN"
cat > "$pkg/usr/share/applications/spectrum-navigator.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Spectrum Navigator
Comment=File manager for Sinclair and compatible computer images
Exec=sn
Icon=spectrum-navigator
Terminal=false
Categories=Utility;FileManager;
DESKTOP
size=$(du -sk "$pkg/usr" | cut -f1)
cat > "$pkg/DEBIAN/control" <<CTRL
Package: spectrum-navigator
Version: $ver
Section: utils
Priority: optional
Architecture: amd64
Installed-Size: $size
Depends: libc6, libstdc++6, libgl1, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libxcursor1, libxrandr2, libxi6
Recommends: libwayland-client0, libwayland-cursor0, libwayland-egl1
Maintainer: FasterHLM
Homepage: https://github.com/FasterHLM/spectrum-navigator
Description: two-panel file manager for Sinclair and compatible computer images (command: sn)
 TRD, SCL, FDI, FDD, TAP, TZX, ZX Microdrive MDR, DSK, D80/D40, MBD/MBH, MGT, SAM Coupé SAD, QL, QL MDV, QL QXL.WIN, Next NEX, TS-Config SPG, IF2 ROM and Timex DCK cartridges, ZX81 P, SD card images, ZIP.
 Based on zxsn by RomanRom2 (https://zxsn.ru).
CTRL
dpkg-deb --root-owner-group --build "$pkg" "dist/spectrum-navigator_${tag}_amd64.deb" > /dev/null
dpkg-deb --info "dist/spectrum-navigator_${tag}_amd64.deb"
ls -l dist/*linux-x86_64.tar.gz "dist/spectrum-navigator_${tag}_amd64.deb"
