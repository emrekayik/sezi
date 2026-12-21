#!/bin/sh
set -eu
cd "$(dirname "$0")"
uv run --with cactus-compute==4.4.0 python - "$@" <<'PY'
import os, sys
from pathlib import Path
os.environ.update(CACTUS_TELEMETRY="0", HF_HUB_DISABLE_TELEMETRY="1")
from cactus.agent import fetch

assets = Path(".cactus")
assets.mkdir(exist_ok=True)
flags = set(sys.argv[1:])
if flags - {"--voice", "--vision"}:
    raise SystemExit("Usage: ./setup-needle.sh [--voice] [--vision]")
models = [
    ("engine", fetch.fetch_library(dest_dir=fetch.engine_cache_dir())),
    ("needle3.cact", fetch.fetch_weights(3)),
]
if "--voice" in flags:
    models.append(("whistle.cact", fetch.fetch_weights(fetch.WHISTLE)))
if "--vision" in flags:
    models.append(("mirage.cact", fetch.fetch_weights(fetch.MIRAGE)))
for name, source in models:
    link = assets / name
    if link.is_symlink():
        link.unlink()
    link.symlink_to(Path(source).resolve())
    print(f"{name} -> {source}")
PY
