#!/usr/bin/env bash
# Exécuter depuis /app/back, dans le conteneur du projet.
set -euo pipefail

export R08_BALANCE_TRACE=1
for hourly in false true; do
  export R08_CASE=24-2112-$hourly
  for setting in initial default strict; do
    if [[ $setting == default ]]; then
      unset R08_PRECISION
    else
      export R08_PRECISION=$setting
    fi
    rc=0
    cargo test --locked --release -p gazflow-core \
      --test transient_r08_replication -- --ignored --nocapture || rc=$?
    printf 'R08_CASE_EXIT %s %s %s\n' "$hourly" "$setting" "$rc"
    case $rc in
      0|101) ;;
      *) exit "$rc" ;;
    esac
  done
done
