#!/usr/bin/env bash
# Depuis /app/back, dans le conteneur du projet. Les classeurs restent en lecture seule.
set -euo pipefail
source_dir=$(cd "$(dirname "$0")" && pwd)
inputs=$(cd "${1:?Indiquer le répertoire des annexes A et B}" && pwd)
out=$(mktemp -d "$inputs/rejeu.XXXXXXXX")
echo "Dossier de rejeu $out"
cp "$source_dir"/*.py "$out/"
cp "$inputs"/1-s2.0-S2949821X26001195-mmc{1,2}.xlsx "$out/"
export PYTHONDONTWRITEBYTECODE=1
(
    cd "$out"
    python3 comparaison.py > in.jsonl
    for study in ports papay pression; do
        python3 "$study.py" > "$study-in.jsonl"
    done
)
examples=(--example h2_binary_properties --example transhyde_stock --example transhyde_pressure)
cargo test --locked --release -p gazflow-core "${examples[@]}"
cargo build --locked --release -p gazflow-core "${examples[@]}"
bin="$PWD/target/release/examples"
cd "$out"
for run in 1 2; do
    "$bin/h2_binary_properties" < in.jsonl > "gaz$run.jsonl"
    "$bin/transhyde_stock" gerg < ports-in.jsonl > "ports$run.jsonl"
    "$bin/transhyde_stock" papay < papay-in.jsonl > "papay$run.jsonl"
    "$bin/transhyde_pressure" < pression-in.jsonl > "pression$run.jsonl"
done
for study in gaz ports papay pression; do
    cmp "${study}1.jsonl" "${study}2.jsonl"
done
python3 comparaison.py gaz1.jsonl > resultats.json
for study in ports papay pression; do
    python3 "$study.py" "${study}1.jsonl" > "comparaison-$study.json"
done
python3 section.py > section.json
python3 controle_ports.py > verification-ports.json
python3 controle_pression.py > verification-pression.json
for report in resultats comparaison-ports comparaison-papay comparaison-pression section; do
    cmp "$source_dir/$report.json" "$report.json"
done
