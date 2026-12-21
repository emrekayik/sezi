#!/bin/sh
# macOS smoke test without microphone access or desktop actions.
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -f "$tmp/command.aiff" "$tmp/command.wav" "$tmp/plan.json" "$tmp/expected.json" "$tmp/ffmpeg" "$tmp/voice.json"; rmdir "$tmp"' EXIT
say -v Samantha -o "$tmp/command.aiff" 'Open Safari and set the volume to forty percent.'
ffmpeg -loglevel error -i "$tmp/command.aiff" -ar 44100 -ac 2 "$tmp/command.wav"
cargo run --locked --offline -q -- --audio "$tmp/command.wav" > "$tmp/plan.json"
cargo run --locked --offline -q -- --json < examples/plan.json > "$tmp/expected.json"
diff -u "$tmp/expected.json" "$tmp/plan.json"

# Exercise the recording pipeline with a deterministic source instead of a device.
export REAL_FFMPEG="$(command -v ffmpeg)"
export VOICE_WAV="$tmp/command.wav"
cat > "$tmp/ffmpeg" <<'SH'
#!/bin/sh
set -eu
[ "$6 $7 $8 $9" = "-f avfoundation -i :default" ]
shift 9
exec "$REAL_FFMPEG" -nostdin -loglevel error -i "$VOICE_WAV" "$@"
SH
chmod +x "$tmp/ffmpeg"
PATH="$tmp:$PATH" cargo run --locked --offline -q -- --voice 5 > "$tmp/voice.json"
diff -u "$tmp/expected.json" "$tmp/voice.json"
