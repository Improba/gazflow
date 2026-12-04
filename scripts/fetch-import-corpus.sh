#!/usr/bin/env bash
# Exact published GasLib topology and equipment fixtures used by the v2 import tests.
set -euo pipefail
cd "$(dirname "$0")/.."
for code in 11 24 40 135; do
    ./scripts/fetch_gaslib.sh "GasLib-$code"
done
for code in 582 4197; do
    ./scripts/fetch_gaslib.sh "GasLib-$code" --topology-only
done
# L9 replays one exact nomination from the public 582 archive.
nomination_dir=back/dat/Nominations-582-v2-20211129
nomination_path="$nomination_dir/nomination_mild_618.scn"
if [[ ! -s "$nomination_path" ]]; then
    tmp_dir="$(mktemp -d)"
    trap 'rm -rf "$tmp_dir"' EXIT
    curl -fsSL --retry 2 -o "$tmp_dir/nominations.zip" https://gaslib.zib.de/download/data/Nominations-582-v2-20211129.zip
    unzip -p "$tmp_dir/nominations.zip" '*nomination_mild_618.scn' > "$tmp_dir/nomination_mild_618.scn"
    mkdir -p "$nomination_dir"
    install -m 644 "$tmp_dir/nomination_mild_618.scn" "$nomination_path"
fi
(cd back/dat && sha256sum --check ../../docs/testing/references/gaslib-import.sha256)
