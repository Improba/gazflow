# Vérifier GazFlow

Les tests s’exécutent dans Docker. La [matrice scientifique](../science/validation/README.md) indique la donnée d’entrée, la référence indépendante et la tolérance de chaque cas.

Pour rejouer une tâche précise, partir des [écarts par usage](../plans/ecarts-simone.md).
La [recette R12](observation-prevision-r12.md) suit une pression cachée et
une prévision horaire. La [recette C10](transport-plan-c10.md) vérifie que
deux plans rendent le même service avant de comparer leurs coûts.

## Préparer les données

```bash
./scripts/fetch-import-corpus.sh
./scripts/fetch_test_corpus.sh
./scripts/verify_test_corpus.sh
```

Le [corpus opérationnel](corpus/README.md) rassemble les cas synthétiques versionnés et les jeux externes vérifiés par empreinte. Les données GasLib téléchargées dans `back/dat/` restent locales. Compose monte `docs` dans les deux conteneurs et définit `OMP_NUM_THREADS=1` pour le backend.

## Backend et API

```bash
docker compose build back
docker compose run --rm --no-deps back cargo test --workspace --locked
docker compose run --rm --no-deps back cargo test --workspace --locked \
  --features gazflow-server/nlp-ipopt,gazflow-io/nlp-ipopt
docker compose run --rm --no-deps back cargo clippy --workspace --locked \
  --features gazflow-server/nlp-ipopt,gazflow-io/nlp-ipopt -- -D warnings
```

Pour isoler le contrat de production, cibler `cargo test -p gazflow-server --test api_v2` dans le même conteneur. Le jeu avec `nlp-ipopt` couvre NoVa, la capacité et N-1. Le jeu sans cette fonctionnalité vérifie aussi le diagnostic de fonctionnalité indisponible.

## Validation scientifique et performances

```bash
./scripts/validation.sh rapide
./scripts/validation.sh validation
./scripts/validation.sh nocturne
./scripts/bench-ci.sh bench-results
```

Le profil rapide couvre le noyau. Le profil de validation confronte les résultats aux oracles de la matrice. Le profil nocturne exécute les essais transitoires en release et le banc du solveur creux. Les comparaisons de performance doivent conserver le même cas, la fermeture physique et les conditions de mesure. [Conventions des bancs](../science/model/07-numerics.md)

## Frontend et contrôle complet

```bash
./scripts/front-test.sh
docker compose run --rm --no-deps front npm run typecheck
./scripts/ci.sh
```

La CI vérifie aussi la [cohérence de la documentation scientifique](../science/validation/coherence.md), les réglages Rust et les exemples TransHyDE. Les rejeux sur classeurs externes sont séparés.

Le [comparateur Criterion](../../scripts/compare-bench.py) échoue si une mesure suivie manque ou si une médiane dépasse de plus de 20 % la médiane de référence. Ce seuil relatif diffère du budget de 2 s pour une simulation transitoire de 24 h. Le [bilan de la vérification n° 135](../science/validation/benchmarks/d14-full-networks/bilan-20-decembre.md) conserve les deux passages et les contrôles locaux à binaire constant.

La CI contrôle les types générés depuis OpenAPI puis vérifie les fichiers TypeScript et les composants Vue avec `vue-tsc`. Elle s’exécute pour chaque mise à jour de `main`. Sur cette branche, le banc Criterion compare les médianes au commit qui précédait le push. Si ce commit ne contient pas encore le banc, la CI enregistre les premières mesures. Les [archives du noyau 0.2.x](../archive/v1/README.md) conservent le protocole et les résultats antérieurs à la bascule.
