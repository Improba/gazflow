#!/usr/bin/env bash
# The only job run on GitHub. All expensive campaigns are local.
set -euo pipefail
cd "$(dirname "$0")/.."
python3 -B scripts/test_check_science.py
python3 -B scripts/check_science.py
python3 -B -m unittest discover -s scripts/native74
python3 -B -m unittest discover -s docs/science/validation/holdout69
python3 -B docs/testing/corpus/synthetic/odre/test_odre.py
docker run --rm --cpus=2 -e CARGO_BUILD_JOBS=2 -e CARGO_PROFILE_DEV_DEBUG=0 \
  -e CARGO_TARGET_DIR=/tmp/target -v "$PWD:/app:ro" -w /app/back \
  rust:1.88-bookworm cargo check --locked -p gazflow-core --lib
