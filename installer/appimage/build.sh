#!/bin/sh
# Builds dist/miktexit-<version>-x86_64.AppImage.
#
# Needs Rust, and appimagetool on PATH or named in APPIMAGETOOL:
#   https://github.com/AppImage/appimagetool/releases
#
# The AppImage holds the two programs only. TeX Live is not bundled: the
# user installs it (see the README).
set -eu

root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"

# The version is the workspace's, as for the Windows installer.
version="$(sed -n 's/^version *= *"\([^"]*\)".*/\1/p' Cargo.toml | head -n 1)"
[ -n "$version" ] || { echo "No version found in Cargo.toml" >&2; exit 1; }

target="${CARGO_TARGET_DIR:-$root/target}"
cargo build --release -p miktexit -p miktexit-cli

appdir="$target/appimage/miktexit.AppDir"
rm -rf "$appdir"
mkdir -p "$appdir/usr/bin" "$appdir/usr/share/applications" "$appdir/usr/share/icons/hicolor/256x256/apps"
cp "$target/release/miktexit" "$target/release/miktexit-cli" "$appdir/usr/bin/"
cp installer/appimage/AppRun "$appdir/AppRun"
chmod +x "$appdir/AppRun" "$appdir/usr/bin/miktexit" "$appdir/usr/bin/miktexit-cli"
# appimagetool wants the desktop file and the icon at the top; desktops
# that integrate AppImages look in usr/share.
cp installer/appimage/miktexit.desktop "$appdir/"
cp installer/appimage/miktexit.desktop "$appdir/usr/share/applications/"
cp installer/appimage/miktexit.png "$appdir/"
cp installer/appimage/miktexit.png "$appdir/usr/share/icons/hicolor/256x256/apps/"

mkdir -p dist
out="dist/miktexit-$version-x86_64.AppImage"
ARCH=x86_64 "${APPIMAGETOOL:-appimagetool}" "$appdir" "$out"
echo "Built $out"
