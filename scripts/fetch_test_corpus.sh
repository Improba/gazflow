#!/usr/bin/env bash
# Télécharge les jeux externes du corpus opérationnel (P6–P13).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
CORPUS_DIR="$SCRIPT_DIR/../docs/testing/corpus"
EXTERNAL_DIR="$CORPUS_DIR/external"
mkdir -p "$EXTERNAL_DIR"
TMP_DIR="$(mktemp -d "$EXTERNAL_DIR/.fetch.XXXXXXXX")"
trap 'rm -rf "$TMP_DIR"' EXIT

# Les réponses 429 et les erreurs transitoires (dont 504) sont réessayées
# par curl. Une réponse partielle reste dans le répertoire temporaire.
download() {
  curl -fSL --retry 3 --connect-timeout 20 --max-time 180 --retry-max-time 240 -o "$1" "$2"
  test -s "$1"
}

echo "==> GasLib-39 (control valves, scénarios)"
G39_URL="https://zenodo.org/records/22141135/files/GasLibE-39-v1.zip"
G39_ZIP="$TMP_DIR/GasLib-39.zip"
download "$G39_ZIP" "$G39_URL"
python3 -B "$SCRIPT_DIR/gaslib39.py" "$G39_ZIP" "$TMP_DIR/gaslib-39"

echo "==> TRR154 transitoire GasLib-11 (.bcd + .state)"
TRR_BCD="https://www.trr154.fau.de/shared-files/6818/?GasLib-11-sinus-InputData-1.bcd-1.bcd"
TRR_STATE="https://www.trr154.fau.de/shared-files/6817/?GasLib-11-sinus_5000_60-initial-1.state-1.state"
# Fallback si l'ID shared-files change : page https://www.trr154.fau.de/transient-data/
mkdir -p "$TMP_DIR/transient/gaslib-11"
download "$TMP_DIR/transient/gaslib-11/GasLib-11-sinus-InputData.bcd" "$TRR_BCD"
download "$TMP_DIR/transient/gaslib-11/GasLib-11-sinus_5000_60-initial.state" "$TRR_STATE"

echo "==> SciGRID_gas IGGIELGN (extrait France)"
SCIGRID_URL="https://zenodo.org/records/4767098/files/IGGIELGN.zip"
SCIGRID_ZIP="$TMP_DIR/IGGIELGN.zip"
download "$SCIGRID_ZIP" "$SCIGRID_URL"
mkdir -p "$TMP_DIR/scigrid/fr-snippet"
python3 "$SCRIPT_DIR/extract_scigrid_snippet.py" "$SCIGRID_ZIP" "$TMP_DIR/scigrid/fr-snippet"

# Tous les fichiers exigés par verify_test_corpus.sh sont téléchargés et
# extraits avant le premier remplacement. Renommage par fichier sur le même volume.
for group in gaslib-39 transient scigrid; do
  while IFS= read -r -d '' file; do
    dest="$EXTERNAL_DIR/${file#"$TMP_DIR/"}"
    mkdir -p "$(dirname "$dest")"
    mv -f "$file" "$dest"
  done < <(find "$TMP_DIR/$group" -type f -print0)
done

echo ""
echo "Corpus externe prêt."
echo "Fixtures synthétiques (déjà versionnées) : $CORPUS_DIR/synthetic/"
echo "Inventaire : $CORPUS_DIR/manifest.yaml"
