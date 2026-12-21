#!/bin/sh
set -eu
cd "$(dirname "$0")"
uv run --with cactus-compute==4.4.0 python - <<'PY'
import os
from pathlib import Path
os.environ.update(CACTUS_TELEMETRY="0", HF_HUB_DISABLE_TELEMETRY="1")
from cactus.agent import fetch

assets = Path(".cactus")
assets.mkdir(exist_ok=True)
for name, source in [
    ("engine", fetch.fetch_library(dest_dir=fetch.engine_cache_dir())),
    ("needle3.cact", fetch.fetch_weights(3)),
]:
    link = assets / name
    if link.is_symlink():
        link.unlink()
    link.symlink_to(Path(source).resolve())
    print(f"{name} -> {source}")
PY
