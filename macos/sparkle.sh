#!/bin/sh
# Print the absolute path to the verified release, including Sparkle's CLI tools.
set -eu
cd "$(dirname "$0")/.."
version=2.11.0
sha=34940e60a4f8a0b1c3bcbb8a6ecc15a0708b55d0b667e9a3bfc732df354bb89e
dir="$PWD/target/sparkle-$version"
mkdir -p "$dir"
cd "$dir"
if [ ! -f Sparkle.tar.xz ]; then
    tmp=$(mktemp "$dir/download.XXXXXX")
    trap 'unlink "$tmp" 2>/dev/null || true' EXIT
    curl --proto '=https' --proto-redir '=https' --fail --location --retry 2 \
        "https://github.com/sparkle-project/Sparkle/releases/download/$version/Sparkle-$version.tar.xz" -o "$tmp"
    echo "$sha  $tmp" | shasum -a 256 -c - >&2
    mv "$tmp" Sparkle.tar.xz
    trap - EXIT
fi
echo "$sha  Sparkle.tar.xz" | shasum -a 256 -c - >&2
if [ ! -d "$sha" ]; then
    stage=$(mktemp -d "$dir/unpack.XXXXXX")
    tar -xf Sparkle.tar.xz -C "$stage" Sparkle.framework LICENSE bin
    mv "$stage" "$sha"
fi
echo "$dir/$sha"
