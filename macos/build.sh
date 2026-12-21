#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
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
for model in whistle mirage; do
    if test -f ".cactus/$model.cact"; then cp -L ".cactus/$model.cact" "$contents/Resources/"; fi
done
swiftc -swift-version 5 -O -emit-library -module-cache-path "$PWD/target/swift-cache" \
    -module-name SeziUI macos/*.swift -o "$contents/Frameworks/SeziUI.dylib"
for lib in "$contents"/Frameworks/*.dylib; do codesign --force --sign - "$lib"; done
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
echo "$app"
