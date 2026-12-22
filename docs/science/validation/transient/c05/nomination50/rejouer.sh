#!/usr/bin/env bash
# Depuis /app/back, avec l'archive montée en lecture seule sous /archive.
set -euo pipefail
export RAYON_NUM_THREADS=2
bin=$(realpath "${1:?Binaire echelle40 requis}")
out=$(realpath "${2:?Répertoire de résultats neuf requis}")
d=$(cd "$(dirname "$0")" && pwd)
a=$d/../echelle40
temporary=dat/Nominations-4197-v1-20220119
test -d "$temporary" && test -d "$out" || exit 1
test -z "$(ls -A "$temporary")" && test -z "$(ls -A "$out")" || exit 1
python3 -B "$d/selection.py" /archive > "$out/selection.json"
cmp "$out/selection.json" "$d/selection.json"
gzip -dc "$a/amorce-n12.json.gz" > "$out/n12.json"
cp /archive/Nominations-4197-v1-20220119/nomination_hot_2476.scn "$temporary/"
"$bin" "$a/commandes-55.json" "$out/n12.json" "$out/55.json"
python3 -B "$a/amorce.py" "$out/55.json" > "$out/seed55.json"
"$bin" "$a/commandes-intermediaires.json" "$out/seed55.json" "$out/inter.json"
python3 -B "$a/amorce.py" "$out/inter.json" > "$out/seed0.json"
echo "7ca9fe17f260d8e40227367a158cfb040bccaa37e5942b50481de5aa2ad421ba  $out/seed0.json" | sha256sum -c -
for code in 2476 1590 0685 2596; do
    name="nomination_hot_$code.scn"
    if test "$code" != 2476; then
        cp "/archive/Nominations-4197-v1-20220119/$name" "$temporary/"
    fi
    "$bin" --nomination "$name" "$a/commandes.json" "$out/seed0.json" "$out/$code.json" "$a/bornes.json"
    mv "$temporary/$name" "$out/$name"
done
python3 -B "$d/continuation.py" /archive "$temporary" "$out" "$bin" > "$out/ramp.jsonl"
python3 -B "$d/audit50.py" /archive "$out" > "$out/resultats.json"
cmp "$d/resultats.json" "$out/resultats.json"
python3 -B "$d/pression.py" grid /archive "$out" "$bin"
python3 -B "$d/pression.py" check /archive "$out" > "$out/grille.json"
