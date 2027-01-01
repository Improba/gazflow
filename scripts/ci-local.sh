#!/usr/bin/env bash
# Run expensive checks only on a developer machine, one suite at a time.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ -n "${GITHUB_ACTIONS:-}" ]]; then
    echo "Use scripts/ci-core.sh on GitHub." >&2
    exit 2
fi
if [[ $# != 1 ]]; then
    echo "Usage: $0 full|nightly|native" >&2
    exit 2
fi
export GAZFLOW_BUILD_REVISION
GAZFLOW_BUILD_REVISION=$(git rev-parse HEAD)
back=(docker compose run --rm --no-deps -T)
case "$1" in
    full)
        python3 -B scripts/test_fetch_test_corpus.py
        docker run --rm --cpus=1 -v "$PWD:/repo:ro" python:3.12-slim sh -ec '
          pip -q install openapi-spec-validator==0.7.2 PyYAML==6.0.2
          python -B /repo/scripts/check-openapi-v2.py
          python -B -m unittest discover -s /repo/docs/contracts/study-v1
          python -B -m unittest discover -s /repo/docs/science/validation/h2-binary-thermophysics'
        ./scripts/ci.sh
        "${back[@]}" back cargo test --locked -p gazflow-io --test gaslib39_pressure -- --ignored
        ./scripts/validation.sh rapide
        ./scripts/validation.sh validation
        ;;
    nightly)
        ./scripts/verify_test_corpus.sh
        docker compose build back
        ./scripts/validation.sh nocturne
        mkdir -p bench-results
        out=$(mktemp -d "$PWD/bench-results/nightly.XXXXXXXX")
        echo "Saving reports under $out" >&2
        "${back[@]}" -v "$out:/evidence" back sh /app/scripts/demo-studies.sh /evidence
        "${back[@]}" back sh /app/scripts/odre-nightly.sh "$GAZFLOW_BUILD_REVISION" > "$out/odre.json"
        python3 -B docs/science/validation/series/check_odre.py "$out/odre.json" > "$out/comparisons.json"
        ;;
    native)
        case "$(uname -m)" in
            x86_64) arch=X64 ;;
            aarch64) arch=ARM64 ;;
            *) echo "Use a native Linux x86-64 or AArch64 machine." >&2; exit 2 ;;
        esac
        [[ "$(uname -s)" == Linux ]] || exit 2
        git diff --quiet HEAD -- back/crates/gazflow-core back/Cargo.toml back/Cargo.lock \
          scripts/native74 docs/science/validation/transient/osiadacz_triangle/reference-input.json ||
          { echo "Commit the benchmark inputs before measuring a revision." >&2; exit 2; }
        mkdir -p bench-results
        out=$(mktemp -d "$PWD/bench-results/native.XXXXXXXX")
        echo "Saving report under $out" >&2
        docker run --rm --cpus=1 -e CARGO_BUILD_JOBS=1 -e "RUNNER_ARCH=$arch" \
          -e GAZFLOW_BUILD_REVISION -v "$PWD:/repo:ro" -v "$out:/reports" \
          -e CARGO_TARGET_DIR=/tmp/target -w /repo/back rust:1.88-bookworm sh -ec '
            command -v python3 || (apt-get update && apt-get install -y --no-install-recommends python3)
            cargo build --locked --release -p gazflow-core --example simone_triangle
            python3 -B ../scripts/native74/triangle.py "$GAZFLOW_BUILD_REVISION" "/reports/$RUNNER_ARCH.json" \
              --binary /tmp/target/release/examples/simone_triangle'
        ;;
    *) echo "Unknown suite: $1" >&2; exit 2 ;;
esac
