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
swiftc -swift-version 5 -O -emit-library -module-cache-path "$PWD/target/swift-cache" \
    -module-name SeziUI macos/*.swift -o "$contents/Frameworks/SeziUI.dylib"
for lib in "$contents"/Frameworks/*.dylib; do codesign --force --sign "$identity" "$lib"; done
codesign --force --sign "$identity" "$app"
codesign --verify --deep --strict "$app"
echo "$app"
