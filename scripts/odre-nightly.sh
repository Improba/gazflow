#!/bin/sh
# Run only inside a dedicated back container. The report alone goes to stdout.
set -eu
revision=${1:?Pass the full engine revision}
cd /app/back
cargo build --locked -p gazflow-server --bin gazflow-back >&2
run=$(mktemp -d)
GAZFLOW_DB_PATH="$run/runs.sqlite" RUST_LOG=warn ./target/debug/gazflow-back >&2 &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
for attempt in $(seq 1 60); do
    kill -0 "$pid"
    if curl --silent --fail --max-time 1 http://127.0.0.1:3001/api/health >/dev/null; then
        python3 /app/scripts/validate-odre.py --api http://127.0.0.1:3001/api/v2 \
            --engine-revision "$revision" --output "$run/report.json" >&2
        cat "$run/report.json"
        exit 0
    fi
    sleep 1
done
echo "Le serveur de test ODRÉ ne répond pas." >&2
exit 1
