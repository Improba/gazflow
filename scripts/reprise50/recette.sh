#!/usr/bin/env bash
# Lance la recette sur quatre conteneurs hors réseau.
set -euo pipefail

binaire=$(realpath "${1:?Binaire gazflow-back requis}")
fixture=$(realpath "${2:?Requête surveillance42 backup requise}")
image=${3:-gazsim-back:latest}
racine=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
parent=$(realpath "${4:-/tmp}")
sortie=$(mktemp -d "$parent/reprise50.XXXXXXXX")
echo "$sortie"
mkdir "$sortie"/{audit,controle,depot,entrees,secours,source,suite}
cp "$fixture" "$sortie/entrees/requete.json"

commun=(docker run --rm --network none --cpus=2 --memory=6g -u "$(id -u):$(id -g)"
    -e OMP_NUM_THREADS=1 -e RAYON_NUM_THREADS=2 -e TOKIO_WORKER_THREADS=2
    -v "$binaire:/outil/gazflow-back:ro" -v "$racine/scripts:/app/scripts:ro"
    -v "$racine/docs/testing/surveillance42:/app/docs/testing/surveillance42:ro")
transfert=(-v "$sortie/depot:/depot:ro" -v "$sortie/controle:/controle:ro"
    -v "$sortie/suite:/suite:ro")
entrees=(-v "$sortie/entrees:/entrees:ro")
verifier=(python3 -B /app/scripts/reprise50/verifier.py)

"${commun[@]}" "${entrees[@]}" -v "$sortie/source:/source" -v "$sortie/audit:/audit" \
    -v "$sortie/depot:/depot" -v "$sortie/controle:/controle" -v "$sortie/suite:/suite" \
    "$image" "${verifier[@]}" primaire /outil/gazflow-back /entrees/requete.json \
    /source /depot /suite /controle /audit

rm -r -- "$sortie/source"
"${commun[@]}" "${entrees[@]}" "${transfert[@]}" -v "$sortie/secours:/secours" "$image" \
    bash -ec 'test ! -e /source; test ! -e /audit; exec "$@"' -- "${verifier[@]}" \
    secours /outil/gazflow-back /entrees/requete.json /depot /suite /controle /secours

"${commun[@]}" -v "$sortie/secours:/secours" "$image" \
    bash -ec 'test ! -e /source; test ! -e /entrees; test ! -e /depot; test ! -e /suite; test ! -e /controle; test ! -e /audit; exec "$@"' \
    -- "${verifier[@]}" redemarrer /outil/gazflow-back /secours

"${commun[@]}" "${entrees[@]}" -v "$sortie/secours:/secours:ro" -v "$sortie/audit:/audit" "$image" \
    "${verifier[@]}" comparer /entrees/requete.json /audit /secours > "$sortie/audit/resultats.json"
cat "$sortie/audit/resultats.json"
