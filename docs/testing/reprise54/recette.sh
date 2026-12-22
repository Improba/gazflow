#!/usr/bin/env bash
# Destruction du primaire créé par le banc, puis relève avec des montages indépendants.
set -euo pipefail

binaire=$(realpath "${1:?Binaire gazflow-back requis}")
requete=$(realpath "${2:?Requête surveillance42 backup requise}")
image=${3:-gazsim-back:latest}
parent=$(realpath "${4:-/tmp}")
racine=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../../.." && pwd)
banc=$(mktemp -d "$parent/reprise54.XXXXXXXX")
echo "$banc" >&2
mkdir "$banc"/{primaire,distant,secours,audit,retour}

commun=(docker run --rm --network none --cpus=2 --memory=6g -u "$(id -u):$(id -g)"
    -e OMP_NUM_THREADS=1 -e RAYON_NUM_THREADS=2 -e TOKIO_WORKER_THREADS=2
    -v "$binaire:/outil/gazflow-back:ro" -v "$racine/scripts:/app/scripts:ro"
    -v "$racine/docs/testing/reprise54:/app/docs/testing/reprise54:ro")
verifier=(python3 -B /app/docs/testing/reprise54/verifier.py)

"${commun[@]}" -v "$banc/primaire:/travail" -v "$banc/distant:/distant" \
    -v "$banc/audit:/audit" -v "$requete:/entrees/requete.json:ro" "$image" \
    "${verifier[@]}" primaire /outil/gazflow-back /entrees/requete.json /distant /travail /audit

"${commun[@]}" -v "$banc/primaire:/travail" -v "$banc/distant:/distant:ro" "$image" \
    bash -ec '
       if python3 -B /app/scripts/reprise54/continuite.py avancer --site primaire 26 \
           --distant /distant --travail /travail --binaire /outil/gazflow-back \
           >/tmp/reponse 2>/tmp/refus; then exit 1; fi
       test ! -s /tmp/reponse
       grep -F "Read-only file system" /tmp/refus
    ' > "$banc/audit/lecture-seule.txt"

rm -r -- "$banc/primaire"
test ! -e "$banc/primaire"
"${commun[@]}" -v "$banc/distant:/distant" -v "$banc/secours:/travail" "$image" \
    bash -ec 'test ! -e /audit; test ! -e /entrees; exec "$@"' -- \
    "${verifier[@]}" secours /outil/gazflow-back /distant /travail

"${commun[@]}" -v "$banc/distant:/distant" -v "$banc/retour:/travail" "$image" \
    "${verifier[@]}" retour /outil/gazflow-back /distant /travail > "$banc/audit/retour.txt"

"${commun[@]}" -v "$banc/secours:/travail" "$image" \
    bash -ec 'test ! -e /audit; test ! -e /distant; test ! -e /entrees; exec "$@"' -- \
    "${verifier[@]}" redemarrer /outil/gazflow-back /travail

"${commun[@]}" -v "$banc/secours:/travail:ro" -v "$banc/audit:/audit:ro" "$image" \
    "${verifier[@]}" comparer /travail /audit > "$banc/audit/resultats.json"
cat "$banc/audit/resultats.json"
