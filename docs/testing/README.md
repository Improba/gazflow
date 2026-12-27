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

La commande `./scripts/ci.sh` exécute les deux configurations en série.
Sur GitHub, [le workflow](../../.github/workflows/ci.yml) les répartit
sur deux machines avec le même corpus et une limite de 60 minutes chacune.
Pour cibler un job, `./scripts/ci.sh --standard` exécute les contrôles
scientifiques, Clippy, la suite standard Rust, le pilotage C12 et le
frontend. `./scripts/ci.sh --ipopt` exécute la suite Rust avec IPOPT,
les nominations, les rejeux de connecteurs et le contrat HTTP. Les deux
commandes supposent que le corpus est déjà préparé.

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
stationnaires GasLib et l’arrondi des 54 médianes de chaque révision, avec
l’ancien protocole (une mesure par révision, seuil de 20 % par médiane).

Pour comparer deux révisions comme la CI, extraire la base dans un dossier
à part (par exemple `git worktree add ../gazflow-base <commit>`), puis lancer
depuis la racine de la révision candidate

```bash
./scripts/bench-ci.sh ab ../gazflow-base bench-results
python3 scripts/compare-bench.py bench-results/tete --base bench-results/base
```

Le script compile d’abord les deux révisions, puis les mesure en tours
alternés (A B, B A, A B, B A ; `BENCH_ROUNDS`, 4 par défaut) dans
`bench-results/base/tour-N` et `bench-results/tete/tour-N`. Les deux révisions
suivent le protocole du script de la candidate : mêmes bancs, Rayon limité à
deux fils (`BENCH_THREADS`), Criterion à 1 s de chauffe, 2 s de mesure et
50 échantillons (`BENCH_CRITERION_ARGS`). `./scripts/bench-ci.sh bench-results`
mesure une seule fois la révision courante ; deux tels répertoires restent
comparables avec la même commande `compare-bench.py … --base …`.

Le [comparateur Criterion](../../scripts/compare-bench.py) apparie les tours
de même numéro et calcule, pour chaque banc, le rapport candidat/base de
chaque tour. Un banc régresse si la médiane de ces rapports dépasse 1,25,
si au moins trois tours sur quatre dépassent 1,10 et si l’écart médian
dépasse 10 ns : un banc de quelques nanosecondes, sensible à la fréquence
du processeur, ne décide pas seul. Une garde globale échoue aussi si la
moyenne géométrique des rapports médians dépasse 1,10. Un banc mesuré d’un
seul côté (ajouté, renommé ou retiré) et une base absente donnent un
avertissement, pas un échec. Les seuils se règlent par options (`--help`).
Les [tests de la règle](../../scripts/test_compare_bench.py) se lancent avec
`python3 -B scripts/test_compare_bench.py`. Ces seuils relatifs sont
indépendants des objectifs de durée pour une simulation transitoire de 24 h.
Le [bilan de la vérification n° 135](../science/validation/benchmarks/d14-full-networks/bilan-20-decembre.md)
conserve les deux passages et les contrôles locaux à binaire constant.

La CI contrôle les types générés depuis OpenAPI puis vérifie les fichiers
TypeScript et les composants Vue avec `vue-tsc`. Elle s’exécute pour chaque
mise à jour de `main` et chaque pull request. Le banc Criterion compare la
pull request à sa base, ou le push sur `main` au commit qui le précédait.
Il est **bloquant sur les pull requests** ; sur `main`, il publie le même
tableau dans le résumé de la tâche et un avertissement, sans échouer. Si la
base ne compile pas avec les bancs actuels, ou en lancement manuel, la CI
enregistre seulement les mesures de la tête. Quatre tours tiennent dans la
limite de 90 min de la tâche : deux compilations release d’environ 20 à
25 min au total, puis huit mesures de 4 à 5 min ; un cinquième tour
laisserait trop peu de marge.
Les [archives du noyau 0.2.x](../archive/v1/README.md) conservent le protocole et les résultats antérieurs à la bascule.
