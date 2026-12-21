#!/bin/sh
# macOS smoke test without microphone access or desktop actions.
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -f "$tmp/command.aiff" "$tmp/command.wav" "$tmp/plan.json" "$tmp/expected.json"; rmdir "$tmp"' EXIT
say -v Samantha -o "$tmp/command.aiff" 'Open Safari and set the volume to forty percent.'
ffmpeg -loglevel error -i "$tmp/command.aiff" -ar 44100 -ac 2 "$tmp/command.wav"
cargo run --locked --offline -q -- --audio "$tmp/command.wav" > "$tmp/plan.json"
cargo run --locked --offline -q -- --json < examples/plan.json > "$tmp/expected.json"
diff -u "$tmp/expected.json" "$tmp/plan.json"
