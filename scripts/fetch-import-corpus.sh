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
# L9 and D14 each use a pinned nomination from the public archives.
tmp_dir="$(mktemp -d)"
trap 'rm -rf "$tmp_dir"' EXIT
fetch_nomination() {
    local archive="$1" nomination="$2"
    local nomination_dir="back/dat/$archive"
    if [[ -s "$nomination_dir/$nomination" ]]; then
        return
    fi
    curl -fsSL --retry 2 -o "$tmp_dir/$archive.zip" "https://gaslib.zib.de/download/data/$archive.zip"
    unzip -p "$tmp_dir/$archive.zip" "*$nomination" > "$tmp_dir/$nomination"
    mkdir -p "$nomination_dir"
    install -m 644 "$tmp_dir/$nomination" "$nomination_dir/$nomination"
}
fetch_nomination Nominations-582-v2-20211129 nomination_mild_618.scn
fetch_nomination Nominations-4197-v1-20220119 nomination_hot_2476.scn
(cd back/dat && sha256sum --check ../../docs/testing/references/gaslib-import.sha256)
