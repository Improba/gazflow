# S3. Prédiction de la dernière correction de Newton

Le [noyau Rust](../../../back/crates/gazflow-core/src/transient/mod.rs)
propose la prédiction sans activer `d14-timings`. La référence était le
réglage par défaut de ce lot, avant [Newton Auto](newton60.md). Pour comparer les deux exécutions, partir de la même
configuration hydraulique et du même état initial, puis créer un intégrateur
par configuration.

```rust
use gazflow_core::transient::{NewtonPolicy, TransientConfig};

let mut reference = TransientConfig::new(hydraulic);
reference.newton_policy = NewtonPolicy::Reference;
let mut predicted = reference.clone();
predicted.newton_policy = NewtonPolicy::Predict;
```

Le choix porte sur l'ordre des assemblages. Le modèle, les tolérances, le
contrôleur de pas et l'estampille sérialisée sont communs. Pour reproduire
une mesure de coût, enregistrer le choix en plus de l'estampille. Les études HTTP
et le rejeu standard utilisent le [réglage courant du moteur](newton60.md).

## Conditions et repli

La [politique](../../../back/crates/gazflow-core/src/steady/newton/policy.rs)
s'applique aux étages TR-BDF2 avec relaxation thermique développée par
étage, facteur de temps d'échange fini et strictement positif, GERG-2008
tabulé, gaz fixe, frottement de Colebrook-White sans surcharge et sans convection. Les
équations conservées doivent être exclusivement des mailles de conduite.
Une station en dérivation forcée peut être contractée. Une loi active
conservée, le transport de composition ou d'énergie, une table absente,
Euler et les autres lois de stockage restent sur la référence.

Chaque intégrateur dispose de son propre historique. Les étages trapézoïdal
et BDF ainsi que les essais au pas entier et au demi-pas sont séparés.
Un redémarrage explicite vide les historiques et garde la politique de
l'étude. Un étage sans facteurs compatibles utilise la référence et peut
initialiser une nouvelle prédiction après convergence. La compatibilité
dépend de la structure creuse, des dérivations, du modèle, du rapport des
durées implicites (au plus 1,5) et du rapport des échelles de pression et
de débit (au plus 1,25). Euler efface la prédiction du trapèze avec lequel
il partage un emplacement de facteurs.

Le [solveur](../../../back/crates/gazflow-core/src/steady/newton.rs)
mémorise le nombre de corrections du dernier étage de même type. À ce
rang, pour une direction calculée avec les facteurs en cache et une
longueur de recherche égale à un, il calcule le résidu et la jacobienne
ensemble. Si la dérivation échoue, il réévalue le résidu seul au même
point. Une réduction de la longueur d'essai revient au calcul scalaire.
Si la prédiction est précoce, la jacobienne peut coûter un travail inutile.
Si elle est tardive, la vérification habituelle a déjà lieu. La recherche
d'Armijo, les critères sur le résidu, le bilan et la correction, puis la
vérification de la jacobienne au point accepté restent en vigueur. La
perte de contraction invalide les facteurs selon les mêmes règles.

## Preuves et limites

* **Comparaison interne**. Le [test du solveur](../../../back/crates/gazflow-core/src/steady/newton/policy/tests.rs)
  intercale deux caches sur une conduite de 2 km en quatre mailles.
  Il compare états, rapports, factorisations et jacobiennes aux deux
  étages, compte les essais scalaires et force des prédictions de rang 1
  et de rang maximal. Le passage de 30 à 60 s impose une nouvelle
  factorisation. Le test vérifie aussi la reprise de l'intégrateur et
  les exclusions de modèle.
* **Bilan analytique et comparaison interne**. Le [cas court de 48 s](../../../back/crates/gazflow-core/tests/transient_newton57.rs)
  conserve le contrôle de masse à 10⁻⁷ kg et le saut à 40 s. Il compare
  les séries sérialisées à l'octet pour les deux estimateurs, aux plafonds
  de 4 et 1 s et avec des temps d'échange initiaux visés de 40 et 0,4 s.
  L'accord des séries ne borne pas l'erreur de pression.
* **Mesure antérieure sur un réseau public**. Les [vingt paires par
  estimateur](newton57.md#vingt-paires-par-estimateur) sur GasLib-135
  concernent une rampe de 0,01 % et 29 dérivations. Les médianes des
  réductions de durée appariées étaient de 12,92 % en doublement et
  13,47 % en embarqué. Le poste était partagé. Ces valeurs ne
  caractérisent ni les régulations actives, ni les conditions de terrain,
  ni le temps d'exécution de la version actuelle. La cible de 5 s puis
  de 2 s et le bénéfice sur d'autres régimes restent à démontrer.

## Mesures du 27 décembre 2026

Le [nouveau banc apparié](../validation/benchmarks/d14-full-networks/paires58.json)
utilise la révision `d2e6ba1a` sur GasLib-135, deux CPU, deux fils Rayon,
une rampe de 0,01 % et 29 dérivations. Il mesure le temps du calcul
transitoire rapporté par D14. Pour chaque estimateur, une paire de chauffe
précède vingt paires dont l'ordre alterne. Le binaire instrumenté est
commun aux deux choix. Le poste est partagé.

| Estimateur | Référence, médiane (s) | Prédiction, médiane (s) | Prédiction, p95 (s) | Variation médiane par paire |
|---|---:|---:|---:|---:|
| Doublement | 12,010 | 10,460 | 10,584 | −13,37 % |
| Embarqué | 3,978 | 3,441 | 3,599 | −13,03 % |

Pour un estimateur donné, les 42 passages concordent sur les empreintes des
échantillons et de l'état terminal, les bilans, les pas, les étages, les
factorisations, les résolutions et les évaluations GERG directes. Les
deux bras donnent 288 pas acceptés, sans rejet. Les deux estimateurs ne
produisent pas la même trajectoire. Les 40 différences de durée appariées
sont favorables à la prédiction. Seul l'embarqué reste ici sous 5 s en
médiane et au 95e centile. Aucun bras n'atteint 2 s en médiane. Le verdict
`performance_qualified: false` reste en vigueur, faute de mesures sur
hôte dédié. La prédiction est optionnelle et l'activation par défaut
reste à instruire sur d'autres régimes.

## Reproduction

Dans le conteneur depuis `back`, avec le [budget CPU](../../testing/cpu-budget.md),
exécuter les contrôles sans instrumentation.

```bash
cargo test --locked --profile validation -j 1 -p gazflow-core --lib -- \
    steady::newton assembly::system::reuse_tests --test-threads=1
cargo test --locked --profile validation -j 1 -p gazflow-core \
    --test transient_newton57 --test transient_reference --test transient_estimator \
    --test transient_thermal_relaxation --test architecture -- --test-threads=1
cargo check --locked -j 1 -p gazflow-io --bench d14_full_networks --features nlp-ipopt
```

Pour les mesures, construire avec les sondes puis exécuter le
[lanceur apparié](../validation/benchmarks/d14-full-networks/paires57.py)
avec un répertoire de résultats neuf. Le fichier `paires57.json` produit
par le lanceur est publié ici sous le nom `paires58.json`.

```bash
cargo build --locked --release -j 1 -p gazflow-io --bench d14_full_networks \
    --features nlp-ipopt,d14-timings --message-format=json > /tmp/d14build.jsonl
b=$(python3 -B -c 'import json; print(next(o["executable"] for o in map(json.loads, open("/tmp/d14build.jsonl")) if o.get("executable") and o["target"]["name"] == "d14_full_networks"))')
mkdir -p /results/d14
python3 -B ../docs/science/validation/benchmarks/d14-full-networks/paires57.py "$b" /results/d14
```

Le [banc D14](../../../back/crates/gazflow-io/benches/d14_full_networks.rs)
lit `GAZFLOW_D14_NEWTON`. Les valeurs `reference` et `base` sélectionnent
la référence. Sans variable, le banc hérite du constructeur, actuellement
équivalent à une demande `auto`. `predict` et l'ancien nom `candidate`
demandent la prédiction. Le champ `detail.requested_newton_policy` indique
la demande. Pour vérifier le travail effectivement anticipé, suivre la
[procédure instrumentée](newton57.md#reproduction) et le compteur
`newton_predicted_trial`. Le renouvellement `refresh`, qui peut modifier les
directions, reste réservé au banc compilé avec `d14-timings`. Le banc refuse
toute autre valeur.
