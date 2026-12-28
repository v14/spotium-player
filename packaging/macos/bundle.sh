#!/bin/bash
# Builds Spotium.app from a release binary, on a Mac:
#
#   packaging/macos/bundle.sh <binary> <output.app> <version>
#
# Signed ad hoc, which runs on one's own Mac. The keychain then takes each
# build for another app and asks again: name an identity from `security
# find-identity -p codesigning` in SPOTIUM_SIGN to keep it the same app.
set -euo pipefail

binary="$1"
app="$2"
version="$3"
here="$(cd "$(dirname "$0")" && pwd)"
ui="$here/../../ui"

[[ "$app" == *.app ]] || { echo "not an app's name: $app" >&2; exit 1; }
[ -f "$ui/app.luau" ] || { echo "no interface in $ui" >&2; exit 1; }

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m 755 "$binary" "$app/Contents/MacOS/Spotium"
sed "s/__VERSION__/$version/g" "$here/Info.plist" > "$app/Contents/Info.plist"
# The interface, without what only its tests and its demo need.
rsync -a --exclude '/demo*' --exclude '/tests' --exclude '/test_*.luau' \
    --exclude '.*' "$ui/" "$app/Contents/Resources/ui/"
cp -R "$here/../../licenses" "$app/Contents/Resources/licenses"

# Made by icon.sh: the glass icon, and the picture for a Mac before macOS 26.
cp "$here/icon/Assets.car" "$here/icon/Spotium.icns" "$app/Contents/Resources/"

codesign --force --sign "${SPOTIUM_SIGN:--}" "$app"
codesign --verify --strict "$app"
echo "$app"
