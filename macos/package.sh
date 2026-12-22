#!/bin/bash
# Build a DMG in a fresh directory. Nothing here pushes tags or GitHub assets.
set -euo pipefail
cd "$(dirname "$0")/.."
mode=${1:-}
case "$mode" in
    --local|--notarize) ;;
    --community|--community-image)
        export SEZI_SIGN_IDENTITY=- SEZI_BUNDLE_OPTIONAL=0
        shasum -a 256 -c macos/community.sha256
        git diff --quiet HEAD --
        test "$(git rev-parse --is-shallow-repository)" = false
        ;;
    *) echo "Usage: ./macos/package.sh --local | --community | --community-image | --notarize" >&2; exit 2 ;;
esac
identity=$(git config --local --get sezi.signingIdentity || true)
identity=${SEZI_SIGN_IDENTITY:-$identity}
version=$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)
account=com.emrekayik.sezi.updates
if [[ "$mode" == --notarize ]]; then
    if ! security find-identity -v -p codesigning | awk -v id="$identity" \
        'toupper($2)==toupper(id) && /Developer ID Application:/ {found=1} END{exit !found}'; then
        echo "A Developer ID Application signing identity is required for distribution." >&2
        exit 1
    fi
    : "${SEZI_NOTARY_PROFILE:?Set a notarytool Keychain profile}"
    git diff --quiet HEAD -- || { echo "Commit tracked changes before distribution." >&2; exit 1; }
    test "$(git rev-parse --is-shallow-repository)" = false
fi
if [[ "$mode" != --community-image ]]; then
    bin=$(./macos/sparkle.sh)/bin
    key=$("$bin/generate_keys" --account "$account" -p)
    if [[ "$key" != "$(plutil -extract SUPublicEDKey raw macos/Info.plist)" ]]; then
        echo "The signing key in Keychain does not match the public update key." >&2
        exit 1
    fi
fi
mkdir -p target/packages
work=$(mktemp -d "$PWD/target/packages/Sezi-$version.XXXXXX")
export SEZI_APP_PATH="$work/image/Sezi.app"
./macos/build.sh
app=$SEZI_APP_PATH
info="$app/Contents/Info.plist"
test "$(plutil -extract CFBundleShortVersionString raw "$info")" = "$version"
build=$(plutil -extract CFBundleVersion raw "$info")
assets="$work/assets"
mkdir "$assets" "$work/mount"
suffix=""
if [[ "$mode" == --local ]]; then suffix="-local"; fi
name="Sezi-$version-arm64$suffix.dmg"
dmg="$assets/$name"
ln -s /Applications "$work/image/Applications"
hdiutil create -quiet -fs HFS+ -volname Sezi -srcfolder "$work/image" -format UDZO "$dmg"
if [[ "$mode" == --notarize ]]; then
    codesign --timestamp --sign "$identity" "$dmg"
    xcrun notarytool submit "$dmg" --keychain-profile "$SEZI_NOTARY_PROFILE" --wait
    xcrun stapler staple "$dmg"
    xcrun stapler validate "$dmg"
    spctl --assess --type open --context context:primary-signature "$dmg"
elif [[ "$mode" == --community* ]]; then
    codesign --sign - "$dmg"
    codesign --verify --strict "$dmg"
elif [[ "$identity" != - ]]; then
    codesign --sign "$identity" "$dmg"
fi
hdiutil verify -quiet "$dmg"
hdiutil attach -quiet -readonly -nobrowse -mountpoint "$work/mount" "$dmg"
trap 'hdiutil detach -quiet "$work/mount"' EXIT
test "$(readlink "$work/mount/Applications")" = /Applications
codesign --verify --deep --strict "$work/mount/Sezi.app"
cmp "$info" "$work/mount/Sezi.app/Contents/Info.plist"
hdiutil detach -quiet "$work/mount"
trap - EXIT
if [[ "$mode" == --community-image ]]; then
    (cd "$assets" && shasum -a 256 "$name" > SHA256SUMS)
    echo "Test image only, without Sparkle signatures: $assets"
    exit 0
fi
prefix="https://github.com/emrekayik/sezi/releases/download/v$version/"
"$bin/generate_appcast" --account "$account" --maximum-deltas 0 --download-url-prefix "$prefix" "$assets"
(
    cd "$assets"
    shasum -a 256 "$name" appcast.xml > SHA256SUMS
)
./macos/verify-assets.sh "$assets" "$name" "$build"
echo "Verified $mode artifacts in $assets"
