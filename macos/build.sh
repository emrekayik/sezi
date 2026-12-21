#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
# Pin a local identity so later builds never silently switch to ad hoc signing.
identity=${SEZI_SIGN_IDENTITY:-$(git config --local --get sezi.signingIdentity || true)}
if [ -z "$identity" ]; then
    echo "Choose a signing identity with security find-identity -v -p codesigning." >&2
    echo "Run git config --local sezi.signingIdentity <fingerprint> before building." >&2
    echo "For a disposable ad hoc build only, use SEZI_SIGN_IDENTITY=-." >&2
    exit 1
fi
if [ "$identity" != - ]; then
    if ! printf '%s\n' "$identity" | grep -Eq '^[[:xdigit:]]{40}$' ||
       ! security find-identity -v -p codesigning | awk '{print $2}' | grep -Fxiq "$identity"; then
        echo "Configured signing identity unavailable. Check the login keychain and certificate." >&2
        exit 1
    fi
else
    echo "Ad hoc build. Privacy permissions may reset on updates." >&2
fi
if [ "$(uname -m)" != arm64 ]; then
    echo "Sezi currently packages Apple silicon builds only." >&2
    exit 1
fi
sparkle=$(./macos/sparkle.sh)
cargo build --locked --release
app="${SEZI_APP_PATH:-$PWD/target/Sezi.app}"
contents="$app/Contents"
mkdir -p "$contents/MacOS" "$contents/Frameworks" "$contents/Resources"
cp macos/Info.plist "$contents/"
version=$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)
build=$(git rev-list --count HEAD 2>/dev/null || echo 1)
revision=$(git rev-parse --short HEAD 2>/dev/null || echo local)
if git rev-parse --verify HEAD >/dev/null 2>&1 && ! git diff --quiet HEAD --; then
    revision="$revision-modified"
fi
plutil -replace CFBundleShortVersionString -string "$version" "$contents/Info.plist"
plutil -replace CFBundleVersion -string "$build" "$contents/Info.plist"
plutil -insert SeziRevision -string "$revision" "$contents/Info.plist"
cp target/release/sezi "$contents/MacOS/Sezi"
cp -L .cactus/engine "$contents/Frameworks/libcactus.dylib"
cp -L .cactus/needle3.cact "$contents/Resources/"
cp macos/Icon/Sezi.icns macos/models.json examples/word_count.py "$contents/Resources/"
for model in whistle mirage; do
    if [ "${SEZI_BUNDLE_OPTIONAL:-1}" = 1 ] && test -f ".cactus/$model.cact"; then
        cp -L ".cactus/$model.cact" "$contents/Resources/"
    elif [ -f "$contents/Resources/$model.cact" ]; then
        unlink "$contents/Resources/$model.cact"
    fi
done
chmod 644 "$contents"/Resources/*.cact
chmod 755 "$contents/Frameworks/libcactus.dylib"
cp macos/licenses/Cactus.txt "$contents/Resources/Cactus-LICENSE.txt"
cp "$sparkle/LICENSE" "$contents/Resources/Sparkle-LICENSE.txt"
framework="$contents/Frameworks/Sparkle.framework"
ditto --noextattr --noqtn "$sparkle/Sparkle.framework" "$framework"
swiftc -swift-version 5 -target arm64-apple-macos14.0 -O -emit-library \
    -module-cache-path "$PWD/target/swift-cache" -F "$sparkle" -framework Sparkle \
    -Xlinker -rpath -Xlinker @loader_path -Xlinker -install_name -Xlinker @rpath/SeziUI.dylib \
    -module-name SeziUI macos/*.swift -o "$contents/Frameworks/SeziUI.dylib"
sign_component() {
    if [ "$distribution" = 1 ]; then
        codesign --force --options runtime --timestamp --sign "$identity" "$1"
    else
        codesign --force --sign "$identity" "$1"
    fi
}
distribution=0
if [ "$identity" != - ] && security find-identity -v -p codesigning | grep -iF "$identity" | grep -q 'Developer ID Application:'; then
    distribution=1
fi
nested="$framework/Versions/B"
for part in "$nested"/XPCServices/*.xpc "$nested/Autoupdate" "$nested/Updater.app" "$framework" "$contents"/Frameworks/*.dylib; do
    sign_component "$part"
done
sign_component "$app"
codesign --verify --deep --strict "$app"
echo "$app"
