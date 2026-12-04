#!/usr/bin/env bash
# Contract sentinels and TRR154 execution tests; LV extends this target with external oracles.
set -euo pipefail
cd "$(dirname "$0")/.."
./scripts/verify_test_corpus.sh
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-core
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-legacy contingency_does_not_count_an_unconverged_iterate_as_held
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-legacy study_sink_does_not_report_a_fraction_at_unconverged_nomination
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-legacy trr154
