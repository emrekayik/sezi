#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo build --locked --release
app="${SEZI_APP_PATH:-$PWD/target/Sezi.app}"
contents="$app/Contents"
mkdir -p "$contents/MacOS" "$contents/Frameworks" "$contents/Resources"
cp macos/Info.plist "$contents/"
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
