#!/usr/bin/env bash
# Run the tracked Criterion benchmarks in Docker, writing measurements for this revision.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
destination=${1:?usage: bench-ci.sh output-directory}
mkdir -p "$destination"
destination=$(cd "$destination" && pwd)
cd "$root"
./scripts/fetch-import-corpus.sh
docker compose build back
docker compose run --rm --no-deps -T \
    -e CRITERION_HOME=/measurements -v "$destination:/measurements" \
    back cargo bench --locked -p gazflow-core --bench sparse_saddle --bench gas_eos -- --noplot

docker compose run --rm --no-deps -T \
    -e RAYON_NUM_THREADS=4 -e CRITERION_HOME=/measurements -v "$destination:/measurements" \
    back cargo bench --locked -p gazflow-io --bench steady_gaslib -- --noplot
