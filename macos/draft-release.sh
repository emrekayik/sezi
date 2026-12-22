#!/bin/bash
# Only publish a draft, after checking the exact signed assets against HEAD.
set -euo pipefail
cd "$(dirname "$0")/.."
community=0
if [[ ${1:-} == --community ]]; then community=1; shift; fi
if [[ $# != 1 ]]; then echo "Usage: ./macos/draft-release.sh [--community] ASSETS_DIRECTORY" >&2; exit 2; fi
assets=$(cd "$1" && pwd)
repo=emrekayik/sezi
version=$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)
name="Sezi-$version-arm64.dmg"
dmg="$assets/$name"
if [[ ! -f "$dmg" ]]; then
    echo "Expected $name. Local test packages cannot be released." >&2
    exit 1
fi
test "$(git rev-parse --is-shallow-repository)" = false
git diff --quiet HEAD --
revision=$(git rev-parse HEAD)
build=$(git rev-list --count HEAD)
./macos/verify-assets.sh "$assets" "$name" "$build"
codesign --verify --strict "$dmg"
if [[ "$community" == 1 ]]; then
    codesign -dv "$dmg" 2>&1 | grep -Fx 'Signature=adhoc'
else
    xcrun stapler validate "$dmg"
    spctl --assess --type open --context context:primary-signature "$dmg"
fi
mountpoint=$(mktemp -d "$PWD/target/release-check.XXXXXX")
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$mountpoint" "$dmg"
trap 'hdiutil detach -quiet "$mountpoint"' EXIT
app="$mountpoint/Sezi.app"
codesign --verify --deep --strict "$app"
if [[ "$community" == 1 ]]; then
    codesign -dv "$app" 2>&1 | grep -Fx 'Signature=adhoc'
    resources="$app/Contents/Resources"
    test ! -e "$resources/whistle.cact" && test ! -e "$resources/mirage.cact" || exit 1
    test "$(shasum -a 256 "$resources/needle3.cact" | cut -d' ' -f1)" = "$(awk '/needle3/ {print $1}' macos/community.sha256)"
    grep -qi 'not notarized' "docs/releases/$version.md"
fi
test "$(plutil -extract SeziRevision raw "$app/Contents/Info.plist")" = "$(git rev-parse --short HEAD)"
test "$(plutil -extract CFBundleVersion raw "$app/Contents/Info.plist")" = "$build"
test "$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")" = "$version"
hdiutil detach -quiet "$mountpoint"
trap - EXIT
rmdir "$mountpoint"
test "$(gh api "repos/$repo/commits/main" --jq .sha)" = "$revision" || {
    echo "GitHub main differs from this checkout." >&2
    exit 1
}
gh release create "v$version" --repo "$repo" --draft --target "$revision" \
    --title "Sezi $version" --notes-file "docs/releases/$version.md" \
    "$dmg" "$assets/appcast.xml" "$assets/SHA256SUMS"
