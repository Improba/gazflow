#!/bin/sh
# From the Cargo workspace, in Docker. Use a new directory for the fixtures.
set -eu
out=${1:?Indiquer un nouveau répertoire de résultats}
mkdir "$out"
cargo build --locked -p gazflow-server --bin gazflow-back
cargo build --locked -p gazflow-study --example surveillance42
for mode in base backup counter buffer late missing common
do
  target/debug/examples/surveillance42 "$mode" > "$out/$mode.json"
  target/debug/gazflow-back replay-shift "$out/$mode.json" "$out/$mode.sqlite" 24 > "$out/$mode-prefix.json"
  target/debug/gazflow-back replay-shift "$out/$mode.json" "$out/$mode.sqlite" > "$out/$mode-out.json"
  target/debug/gazflow-back replay-shift "$out/$mode.json" "$out/$mode.sqlite" > "$out/$mode-replay.json"
done
python3 -B ../docs/testing/surveillance42/audit.py "$out" > "$out/resultats.json"
diff -u ../docs/testing/surveillance42/resultats.json "$out/resultats.json"
