#!/bin/bash
# Makes icon/Assets.car and icon/Spotium.icns from Spotium.icon, which opens
# in Icon Composer. It takes Xcode 26, so what it makes is kept in the
# repository: bundle.sh does without.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$here/icon"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
xcrun actool "$here/Spotium.icon" --compile "$here/icon" --app-icon Spotium \
    --platform macosx --minimum-deployment-target 12.0 \
    --output-partial-info-plist "$work/partial.plist" \
    --output-format human-readable-text
