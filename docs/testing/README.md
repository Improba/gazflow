# Vérifier GazFlow

[Rétablir les 62 actions transférées](reprise50/README.md) · [Vérifier la continuité sur plusieurs réseaux](../science/validation/planning/newton50/README.md) · [Tester une autre nomination](../science/validation/transient/c05/nomination50/README.md)

[Restaurer un journal GFS2](reprise49/README.md) · [Contrôler la détente d’azote depuis la CLI](../science/validation/transient/e06/tube49/mesures/README.md) · [Mesurer l’effet des retards sur le stock](../science/validation/transient/regulation49/README.md)

[Écart persistant en l’absence d’index](surveillance47/README.md) · [Recalage horaire](prevoir47.md) · [Repli sur retard observé](prevoir47b.md) · [Cuve en CLI et dans l’interface](../science/validation/transient/e06/cuve/etude/README.md)

[Repérer une interruption de bilan par tronçon](surveillance46/README.md) · [Secours pendant une coupure de mesures](prevoir46.md)

[Interpréter les index de masse](surveillance45/README.md) · [Comparer les prévisions en cas de panne](prevoir45.md)

[Reprendre une surveillance après interruption](surveillance42/README.md) · [Tester une prévision horaire sur ODRÉ](prevoir42.md)

[Suivre estimation, prévision, pertes et publication minute par minute](surveillance40.md) · [Rejouer les six chantiers](../plans/six-chantiers.md)

[Relire trois dossiers sur un serveur vierge](passation40/rejeu.md) · [Tester les alarmes sans prévision de pression](r14-inventaires.md) · [Suivre les 23 usages](../plans/parite-donnees-publiques.md)

Les tests s’exécutent dans Docker. La [suite automatique](../../scripts/ci.sh)
contrôle aussi les bilans de compression, les calendriers de stock, les tests
d’hydrates sans archives et le prototype ramifié. Les essais exigeant des
mesures ou un corpus local se rejouent selon chaque fiche scientifique.
La [matrice scientifique](../science/validation/README.md) indique la donnée d’entrée, la référence indépendante et la tolérance de chaque cas.

Pour rejouer une tâche précise, partir des [écarts par usage](../plans/ecarts-simone.md).
La [recette R12](observation-prevision-r12.md) suit une pression cachée et
une prévision horaire. La [recette C10](transport-plan-c10.md) vérifie que
deux plans rendent le même service avant de comparer leurs coûts.

## Vérifier le formulaire et le calcul local

Les [trois exemples](../quickstart.md#calculer-en-ligne-de-commande) utilisent GasLib-11. La suite `cargo test --locked -p gazflow-server --features nlp-ipopt --test stationary_service --test offline_transient` dans le conteneur `back` vérifie notamment que le rejeu d’une nomination correspond à l’archive HTTP après normalisation des identifiants d’exécution.

Sur un serveur jetable local sans authentification avec IPOPT, GasLib-11, le front relié à cette API et Chromium installé pour Playwright, exécuter `node scripts/test-calculation-browser.cjs DOSSIER_NEUF` depuis la racine. Créer le dossier au préalable. `GAZFLOW_FRONT_URL` désigne l’adresse locale sur `127.0.0.1` et `PLAYWRIGHT_MODULE` permet de préciser le chemin de Playwright. Le test écrit les entrées, les réponses, les CSV et les captures. Il contrôle les six points, le changement de demande, l’absence de commande implicite, le formulaire stationnaire et la concordance des entrées avec les requêtes HTTP. Deux contre-exemples vérifient aussi la présence des diagnostics bruts derrière l’explication en français. Depuis `back/`, avec le moteur installé et `DOSSIER` désignant le chemin absolu du dossier de mesures, exécuter les sept études, dont le creux de pression transitoire et la variante avec table GERG.

```bash
for nom in jour pointe steady not_found infeasible transient table; do
  code=0
  gazflow-back run "$DOSSIER/$nom.json" > "$DOSSIER/$nom.cli.json" || code=$?
  case "$nom" in
    not_found) attendu=3 ;;
    infeasible) attendu=4 ;;
    *) attendu=0 ;;
  esac
  test "$code" = "$attendu" || exit 1
done
```

Revenir à la racine du dépôt. Lancer `node scripts/test-calculation-browser.cjs DOSSIER_NEUF --compare` pour comparer chaque résultat à sa réponse HTTP, hors `run_id` et `outcome.replay_run_id`.

Puis lancer `node scripts/test-calculation-browser.cjs DOSSIER_NEUF --reopen`. La relecture du transitoire local vérifie le résultat complet et affiche le premier dépassement. La recette `node scripts/test-b10-browser.cjs` ajoute un retour en pression dans les limites à 400 s. Elle vérifie la navigation vers un instant non publié et le creux de stock. Pour enregistrer la capture, définir `GAZFLOW_UX_CAPTURES` vers un répertoire existant.

## Préparer les données

```bash
./scripts/fetch-import-corpus.sh
./scripts/fetch_test_corpus.sh
./scripts/verify_test_corpus.sh
```

Le téléchargement du corpus réessaie jusqu’à trois fois les erreurs
transitoires. Si une source obligatoire reste indisponible, la commande
échoue avant de remplacer les fichiers existants. Un [test HTTP local](../../scripts/test_fetch_test_corpus.py)
simule une réponse 504 suivie d’une réussite, puis une réponse 404.
La vérification sémantique et celle des empreintes restent nécessaires.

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

La [campagne n° 152](../science/validation/benchmarks/performances-22-decembre.md)
documente les deux révisions comparées, le périmètre des douze essais
stationnaires GasLib et l’arrondi des 54 médianes de chaque révision.
Pour reproduire la comparaison, exécuter `./scripts/bench-ci.sh` sur les
deux révisions, sur la même machine et dans deux répertoires de résultats
distincts. Si ces répertoires sont `bench-results/base` et
`bench-results/candidat`, lancer depuis la racine du dépôt

```bash
python3 scripts/compare-bench.py bench-results/candidat --base bench-results/base
```

Le [comparateur Criterion](../../scripts/compare-bench.py) échoue si une mesure suivie manque ou si une médiane dépasse de plus de 20 % la médiane de référence. Ce seuil relatif est indépendant des objectifs de durée pour une simulation transitoire de 24 h. Le [bilan de la vérification n° 135](../science/validation/benchmarks/d14-full-networks/bilan-20-decembre.md) conserve les deux passages et les contrôles locaux à binaire constant.

La CI contrôle les types générés depuis OpenAPI puis vérifie les fichiers TypeScript et les composants Vue avec `vue-tsc`. Elle s’exécute pour chaque mise à jour de `main`. Sur cette branche, le banc Criterion compare les médianes au commit qui précédait le push. Si ce commit ne contient pas encore le banc, la CI enregistre les premières mesures. Les [archives du noyau 0.2.x](../archive/v1/README.md) conservent le protocole et les résultats antérieurs à la bascule.
