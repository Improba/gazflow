#!/usr/bin/env bash
# Exact published GasLib topology and equipment fixtures used by the v2 import tests.
set -euo pipefail
cd "$(dirname "$0")/.."
for code in 11 24 40 135; do
    ./scripts/fetch_gaslib.sh "GasLib-$code"
done
for code in 582 4197; do
    ./scripts/fetch_gaslib.sh "GasLib-$code" --topology-only
done
(cd back/dat && sha256sum --check ../../docs/testing/references/gaslib-import.sha256)
