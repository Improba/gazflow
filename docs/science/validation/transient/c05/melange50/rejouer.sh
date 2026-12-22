#!/usr/bin/env bash
# Depuis /app/back, avec les nominations de 1590 et 0685 disponibles sous dat.
set -euo pipefail
export RAYON_NUM_THREADS=2
d=$(cd "$(dirname "$0")" && pwd)
old=$(realpath "${1:?Résultats historiques de nomination50}")
out=$(realpath "${2:?Répertoire neuf}")
probe=$(realpath "${3:?Binaire avec sonde seule}")
bin=$(realpath "${4:?Binaire corrigé}")
test -d "$out" && test -z "$(ls -A "$out")" || exit 1
echo "890cbd16a2bf363aa3c039df5771ad4d767e3258faf32e1258c0511a9131b7c9  $old/seed1590.json" | sha256sum -c -
name=nomination_hot_1590.scn
bounds=$d/../echelle40/bornes.json
for offset in -20000 -22500 -45000; do
    "$probe" --nomination "$name" "$old/1590_$offset.json" "$old/seed1590.json" \
        "$out/probe$offset.json" "$bounds" > "$out/probe$offset.log" 2>&1
done
python3 -B "$d/diagnostic.py" "$out" > "$out/diagnostic.json"
cmp "$out/diagnostic.json" "$d/diagnostic.json"
for offset in $(seq -15000 -2500 -50000) -100000; do
    "$bin" --nomination "$name" "$old/1590_$offset.json" "$old/seed1590.json" \
        "$out/r1590_$offset.json" "$bounds" > "$out/r1590_$offset.log" 2>&1
done
# Le contrôleur relit également 0685. On le laisse vérifier les données historiques.
ln -s "$old/1590_last.json" "$old/0685_last.json" "$old"/r0685_*.json "$out/"
python3 -B "$d/../nomination50/pression.py" check dat "$out" > "$out/status.json"
python3 -B "$d/comparer.py" "$old" "$out" "$out/status.json" > "$out/resultats.json"
cmp "$out/resultats.json" "$d/resultats.json"
