#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

profile=${1:-validation}
if (($#)); then shift; fi
compose=(docker compose run --rm --no-deps -T)
case "$profile" in
    rapide)
        (($# == 0)) || { echo 'Le profil rapide ne reçoit aucun argument.' >&2; exit 2; }
        # Compile before timing: the budget is for test execution on a prepared worktree.
        "${compose[@]}" back cargo test --locked --profile validation -p gazflow-core --no-run
        /usr/bin/time -p timeout "${GAZFLOW_RAPIDE_BUDGET:-60}s" "${compose[@]}" back cargo test --locked --profile validation -p gazflow-core
        ;;
    validation)
        flags=()
        observations=
        mode=--check-matrix
        while (($#)); do
            case "$1" in
                --allow-missing-core) flags+=("$1"); shift ;;
                --write-matrix) mode=--write-matrix; shift ;;
                --observations)
                    (($# >= 2)) || { echo 'Répertoire d’observations manquant.' >&2; exit 2; }
                    observations="$(cd "$2" && pwd)"
                    compose+=(-v "$observations:/app/validation-observations:ro")
                    flags+=(--observations /app/validation-observations)
                    shift 2
                    ;;
                *) echo "Option inconnue: $1" >&2; exit 2 ;;
            esac
        done
        if [[ "$mode" == --check-matrix && -n "$observations" ]]; then
            # A local set of observations can be inspected without rewriting the tracked baseline.
            matrix=()
        else
            matrix=("$mode" /app/docs/science/validation/README.md)
        fi
        "${compose[@]}" back cargo run --locked -q -p gazflow-core --example validation_cases -- \
            /app/docs/science/validation/cases "${flags[@]}" "${matrix[@]}"
        ;;
    nocturne)
        (($# == 0)) || { echo 'Le profil nocturne ne reçoit aucun argument.' >&2; exit 2; }
        ./scripts/verify_test_corpus.sh
        "${compose[@]}" back cargo test --locked --release -p gazflow-core \
            --test transient_box --test transient_acoustics --test transient_network \
            --test transient_quality_coupling --test transient_thermal_coupling
        "${compose[@]}" back cargo bench --locked -p gazflow-core --bench sparse_saddle
        ;;
    *) echo "Usage: $0 [rapide|validation|nocturne]" >&2; exit 2 ;;
esac
