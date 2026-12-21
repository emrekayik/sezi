# Sezi

A local desktop assistant for macOS. Sezi turns English requests into JSON plans.
Run `cargo run -- --apps` to list installed applications. Sezi scans
`/Applications`, `/System/Applications` and `~/Applications` up to two folders deep,
plus Finder. Use the bundle filename without `.app`. Names are case insensitive.
Chrome maps to Google Chrome. Previews can name missing apps. Execution checks
all targets first and rejects missing or ambiguous installations.

## Try Needle 3

Install Rust with Cargo and [uv](https://docs.astral.sh/uv/). Run these commands
from the project root. Setup needs internet access on the first download.

```sh
./setup-needle.sh
cargo run -- "Please launch Chrome and turn the volume down to 40%" > plan.json
cat plan.json
```

Review every action. Models can omit steps or infer a different intent.
To apply the saved plan on macOS, run the following command.

```sh
cargo run -- --execute --json < plan.json
```

The setup script uses cactus-compute 4.4.0 to fetch the matching Cactus 4.2.2
engine and Needle 3 weights. It links the cached files into `.cactus/` under
the build-time project directory. Only use trusted engine binaries. If you move
the checkout or clear the cache, rerun setup and rebuild.

Rust loads the native [Cactus](https://github.com/cactus-compute/cactus) library
directly. Each invocation starts a fresh session with two [tool definitions](src/tools.json).
Inference runs offline without Python, an API key, microphone access or screen capture.
Sezi rejects negated, ungrounded or suppressed calls flagged by the engine.
Needle 3 handles every English prompt. The optional `--needle` flag remains
available for compatibility. Prompts always produce previews. If inference
fails, Sezi returns an error. Apps must be installed before execution.

## Review a saved plan

JSON input works without model setup. Preview the sample plan with this command.

```sh
cargo run -- --json < examples/plan.json
```

Only `--execute --json` applies actions.
JSON goes to stdout and status messages go to stderr. All input paths share
the same application list, volume limits and maximum of eight actions.
JSON input is limited to 64 KiB. Sezi validates the entire plan before execution.
If a macOS action fails, earlier actions remain in effect and later actions stop.

## Verify

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
# Include real Needle inference after setup
cargo test --locked -- --include-ignored
```

Tests preview plans without changing desktop settings.
