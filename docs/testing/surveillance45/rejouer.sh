#!/bin/sh
# From the Cargo workspace in Docker. Supply a new directory.
set -eu
out=${1:?Indiquer un nouveau répertoire de résultats}
mkdir "$out"
lot=../docs/testing/surveillance45
sh ../docs/testing/surveillance42/rejouer.sh "$out/initial"
python3 -B "$lot/index.py" "$out/initial" "$out/essais" target/debug/gazflow-back > "$out/resultats.json"
diff -u "$lot/resultats.json" "$out/resultats.json"
python3 -B "$lot/controle.py" "$out/essais"
