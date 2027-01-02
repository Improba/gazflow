#!/usr/bin/env bash
set -euo pipefail

# CI complète : build + tests back et front, via Docker Compose.

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$SCRIPT_DIR/.."

cd "$ROOT"

suite=${1:---all}
if [[ $# -gt 1 || ( "$suite" != --standard && "$suite" != --ipopt && "$suite" != --all ) ]]; then
  echo "Usage: $0 [--standard|--ipopt|--all]" >&2
  exit 2
fi

echo "========================================="
echo "  GazFlow CI (Docker)"
echo "========================================="

echo ""
echo "--- [0/8] Corpus de test (local) ---"
if [[ -x "$SCRIPT_DIR/verify_test_corpus.sh" ]]; then
  "$SCRIPT_DIR/verify_test_corpus.sh"
else
  echo "  skip verify_test_corpus.sh (absent ou non exécutable)"
fi

echo ""
echo "--- [1/8] Build des images ---"
if [[ "$suite" == --ipopt ]]; then
  docker compose build back
else
  docker compose build

  echo ""
  echo "--- Cohérence de la documentation scientifique ---"
  docker compose run --rm --no-deps -T -v "$PWD:/repo:ro" back sh -ec '
  python3 -B /repo/docs/science/validation/planning/cache42/figure.py --check
  python3 -B /repo/docs/science/validation/transient/b13/pointes/campagne/cache_cli.py
  python3 -B /repo/docs/science/validation/transient/e06/tube49/mesures/interface.py /repo/front/src/fixtures/nitrogen11.json
  python3 -B /repo/docs/science/validation/transient/e06/tube49/figure.py --check
  python3 -B -m unittest discover -s /repo/scripts/cpu
  python3 -B -m unittest discover -s /repo/scripts/native74
  python3 -B /repo/scripts/test_check_science.py
  python3 -B /repo/scripts/check_science.py
  python3 -B -m unittest discover -s /repo/scripts/forecast-d03
  python3 -B -m unittest discover -s /repo/scripts/forecast-d03/prevoir42
  python3 -B -m unittest discover -s /repo/scripts/forecast-d03/prevoir45
  python3 -B -m unittest discover -s /repo/scripts/forecast-d03/prevoir46

  python3 -B -m unittest discover -s /repo/scripts/forecast-d03/prevoir47
  python3 -B -m unittest discover -s /repo/scripts/forecast-d03/prevoir47b
  python3 -B -m unittest discover -s /repo/docs/testing/surveillance46
  python3 -B -m unittest discover -s /repo/docs/science/validation/transient/e06/ondes46
  python3 -B -m unittest discover -s /repo/docs/science/validation/transient/e06/te46
  python3 -B -m unittest discover -s /repo/docs/science/validation/transient/e06/ondes45
  python3 -B -m unittest discover -s /repo/docs/science/validation/transient/e06/ondes45/moteur
  python3 -B -m unittest discover -s /repo/scripts/fiabilite57
  python3 -B -m unittest discover -s /repo/docs/science/validation/transient/c05/fenetre59
  python3 -B -m unittest discover -s /repo/docs/science/validation/transient/c05/pilotage60
  python3 -B -m unittest discover -s /repo/docs/science/validation/benchmarks/d14-full-networks/pool66
  for suite in c05/calcul66 c05/reprise62 independant66
  do
    python3 -B -m unittest discover -s "/repo/docs/science/validation/transient/$suite"
  done
  for suite in holdout69 generated78 precision80 dispersion82 constants86 front90 holdout97 benchmarks/d14-full-networks/consolidation81 transient/c05/relaxation57 transient/c05/convergence58 transient/c05/stock58 benchmarks/d14-full-networks planning/estime56 planning/report55 planning/matin55 planning/regimes54 transient/c05/composition56 transient/c05/pas55 transient/c05/isolement55 transient/e06/ramifie54 hydrates-e08/melanges54 \
    planning/replan50 transient/c05/nomination50 transient/c05/melange50 transient/e06/branches50 transient/b14/precision50 hydrates-e08/melanges50 \
    planning/replan49 transient/regulation49 transient/e06/tube49/paroi planning/cache42 hydrates-e08/rosee42 planning/replan42 transient/c05/pilotage42 transient/c05/stabilite46 transient/regulation46 transient/regulation47 transient/e06/retours47 planning/actif40 transient/b13/pointes/campagne/stock hydrates-e08/validation40 transient/e06/rupture40
  do
    python3 -B -m unittest discover -s "/repo/docs/science/validation/$suite"
  done
'

  echo "--- [2/8] Rust : cargo check ---"
  docker compose run --rm back cargo check --workspace --locked

  echo ""
  echo "--- [3/8] Rust : clippy ---"
  docker compose run --rm back cargo clippy --workspace --locked --features gazflow-server/nlp-ipopt,gazflow-io/nlp-ipopt -- -D warnings

  echo ""
  echo "--- [4/8] Rust : cargo test ---"
  docker compose run --rm back cargo test --workspace --locked
  docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-study --features c12-prefix --test pilotage --test multi_period_planning
  docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-core --features c12-prefix --lib transient::step_control::stock
  docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-core --example transhyde_stock --example transhyde_pressure --example rupture40 --example ondes45
  docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-io --example echelle40
  docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-study --example surveillance42
  docker compose run --rm --no-deps -T back sh -ec '
  sh ../docs/testing/surveillance45/rejouer.sh /tmp/surveillance
  python3 -B ../docs/science/validation/planning/stock59/verify.py target/debug/gazflow-back > /tmp/stock59.json
  d=../docs/testing/surveillance46
  python3 -B "$d/auditer.py" campagne /tmp/surveillance/essais > /tmp/disponibilite.json
  diff -u "$d/resultats.json" /tmp/disponibilite.json

  python3 -B ../scripts/surveillance47/evaluer.py /tmp/surveillance/essais /tmp/surveillance47 target/debug/gazflow-back > /tmp/ecarts.json
  diff -u ../docs/testing/surveillance47/resultats.json /tmp/ecarts.json
  python3 -B ../docs/science/validation/transient/e06/tube49/mesures/comparer.py target/debug/gazflow-back --check > /tmp/tube.json
  python3 -B ../docs/science/validation/transient/e06/tube49/mesures/rapport.py target/debug/gazflow-back > /tmp/azote.html
  target/debug/examples/surveillance42 backup > /tmp/releve.json
  python3 -B ../scripts/reprise49/verifier.py target/debug/gazflow-back /tmp/releve.json /tmp/reprise49 > /tmp/reprise49.json
  v=../scripts/reprise50/verifier.py
  b=target/debug/gazflow-back
  r=$(mktemp -d)
  mkdir "$r/source" "$r/depot" "$r/suite" "$r/control" "$r/audit" "$r/target"
  python3 -B "$v" primaire "$b" /tmp/releve.json "$r/source" "$r/depot" "$r/suite" "$r/control" "$r/audit"
  python3 -B "$v" secours "$b" /tmp/releve.json "$r/depot" "$r/suite" "$r/control" "$r/target"
  python3 -B "$v" redemarrer "$b" "$r/target"
  python3 -B "$v" comparer /tmp/releve.json "$r/audit" "$r/target" > /tmp/reprise50.json
  python3 -B ../docs/science/validation/transient/e06/cuve/etude/verifier.py target/debug/gazflow-back --check > /tmp/cuve.json
  python3 -B ../docs/science/validation/transient/e06/cuve/echange53/verifier.py target/debug/gazflow-back --check > /tmp/cuve-echange.json
'
fi

if [[ "$suite" != --standard ]]; then
  echo ""
  echo "--- [4b/8] Rust : cargo test --features nlp-ipopt ---"
  docker compose run --rm -e OMP_NUM_THREADS=1 back cargo test --workspace --locked --features gazflow-server/nlp-ipopt,gazflow-io/nlp-ipopt
  docker compose run --rm --no-deps -T back sh -ec '
  # Optimisé, assertions de débogage gardées : la recherche à 582 nœuds dure six minutes sinon.
  cargo build --locked --profile validation -p gazflow-io --features nlp-ipopt --example nominated_study
  python3 /app/scripts/validate-nominations.py --binary target/validation/examples/nominated_study
'


  echo ""
  echo "Rejeu des incidents réservés D05"
  docker compose run --rm --no-deps -T back sh -ec '
  cargo build --locked -p gazflow-study --example diagnose_d05
  python3 -B /app/scripts/incidents-d05/verify_holdout.py target/debug/examples/diagnose_d05
'

  echo "Connecteurs simulés, accès et reprise"
  docker compose run --rm --no-deps -T back sh -ec '
  cargo build --locked -p gazflow-server --features nlp-ipopt --bin gazflow-back
  cargo build --locked -p gazflow-study --example replay_d01 --example replay_d07
  python3 -B /app/scripts/d07/recette_d07.py --server-bin target/debug/gazflow-back \
    --replay-bin target/debug/examples/replay_d07 --replay-d01-bin target/debug/examples/replay_d01
'

  echo "--- [4c/8] Réponses réelles du serveur et contrat OpenAPI v2 ---"
  contract_examples=$(mktemp -d)
  trap 'rm -rf "$contract_examples"' EXIT
  docker compose run --rm --no-deps -T \
    -v "$contract_examples:/contract-examples" \
    -e GAZFLOW_V2_HTTP_EXAMPLES=/contract-examples back \
    cargo test --workspace --locked --features gazflow-server/nlp-ipopt,gazflow-io/nlp-ipopt --test api_v2 --test study_access
  docker run --rm -v "$PWD:/repo:ro" -v "$contract_examples:/contract-examples:ro" python:3.12-slim sh -ec '
  pip -q install openapi-spec-validator==0.7.2 PyYAML==6.0.2
  python /repo/scripts/check-openapi-v2.py --http-examples /contract-examples
'
fi

if [[ "$suite" != --ipopt ]]; then
  echo "--- [5/8] Frontend : npm install ---"
  # --no-deps : sinon Compose démarre aussi le service back (cargo watch) qui compile
  # en tâche de fond pendant les étapes front et reste actif ensuite.
  docker compose run --rm --no-deps front npm install

  echo ""
  echo "--- [5b/8] Frontend : types OpenAPI v2 à jour ---"
  docker compose run --rm --no-deps front npm run generate:api-v2
  git diff --exit-code -- front/src/services/apiV2.generated.ts

  echo "--- [5c/8] Frontend : types TypeScript et composants Vue ---"
  docker compose run --rm --no-deps front npm run typecheck
  docker compose run --rm --no-deps front npm run lint

  echo "--- [6/8] Frontend : npm test ---"
  docker compose run --rm --no-deps front npm test

  echo ""
  echo "--- [7/8] Frontend : build ---"
  docker compose run --rm --no-deps front npx quasar build
fi

echo ""
echo "========================================="
echo "  CI terminée avec succès"
echo "========================================="
