#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
assets=$1
name=$2
build=$3
version=$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)
bin=$(./macos/sparkle.sh)/bin
account=com.emrekayik.sezi.updates
test "$("$bin/generate_keys" --account "$account" -p)" = "$(plutil -extract SUPublicEDKey raw macos/Info.plist)"
cd "$assets"
shasum -a 256 -c SHA256SUMS
"$bin/sign_update" --account "$account" --verify appcast.xml
field() { xmllint --nonet --xpath "string($1)" appcast.xml; }
test "$(field '/rss/channel/*[local-name()="bundleIdentifier"]')" = com.emrekayik.sezi
test "$(field '/rss/channel/item/*[local-name()="version"]')" = "$build"
test "$(field '/rss/channel/item/*[local-name()="shortVersionString"]')" = "$version"
test "$(field '/rss/channel/item/enclosure/@url')" = "https://github.com/emrekayik/sezi/releases/download/v$version/$name"
test "$(field '/rss/channel/item/enclosure/@length')" = "$(stat -f%z "$name")"
signature=$(field '/rss/channel/item/enclosure/@*[local-name()="edSignature"]')
test -n "$signature"
"$bin/sign_update" --account "$account" --verify "$name" "$signature"
