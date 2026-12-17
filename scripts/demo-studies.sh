#!/bin/sh
# Run in a disposable backend container. No host ports or existing databases are used.
set -eu
output=${1:?Indiquer le répertoire absolu des preuves}
case "$output" in /*) ;; *) echo "Répertoire absolu requis" >&2; exit 2 ;; esac
cd /app/back
python3 -B /app/scripts/test-demo-origin.py
cargo build --locked -p gazflow-server --features nlp-ipopt --bin gazflow-back
run=$(mktemp -d)
binary="$PWD/target/debug/gazflow-back"
mkdir -p "$run/empty" "$output"
cleanup() {
    if [ -n "${source_pid:-}" ]; then kill "$source_pid" 2>/dev/null || true; fi
    if [ -n "${destination_pid:-}" ]; then kill "$destination_pid" 2>/dev/null || true; fi
}
trap cleanup EXIT
GAZFLOW_DB_PATH="$run/source.sqlite" GAZFLOW_PORT=3001 "$binary" &
source_pid=$!
(cd "$run/empty" && exec env GAZFLOW_DB_PATH="$run/destination.sqlite" GAZFLOW_PORT=3002 "$binary") &
destination_pid=$!
for port in 3001 3002; do
    for attempt in $(seq 1 60); do
        kill -0 "$source_pid" "$destination_pid"
        if curl --silent --fail --max-time 1 "http://127.0.0.1:$port/api/health" >/dev/null; then break; fi
        if [ "$attempt" -eq 60 ]; then echo "Démarrage impossible sur le port $port" >&2; exit 1; fi
        sleep 1
    done
done
python3 /app/scripts/validate-demo-studies.py capture-nova \
    --source http://127.0.0.1:3001 --output "$output/nova"
# Replay the checked-in controls even if a different local optimum was found today.
python3 /app/scripts/validate-demo-studies.py verify \
    --source http://127.0.0.1:3001 --destination http://127.0.0.1:3002 --output "$output"
