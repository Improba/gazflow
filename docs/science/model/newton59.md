# Newton adaptatif sur les conduites à gaz fixe

Pour cette campagne, la bibliothèque utilisait `NewtonPolicy::Reference`
par défaut. Voir le [réglage actuel et le test du constructeur](newton60.md). La politique
[`Predict`](newton58.md) reste disponible avec son périmètre initial.
[`Auto`](../../../back/crates/gazflow-core/src/steady/newton/policy.rs) apprend
à quel rang de la recherche linéaire un calcul conjoint du résidu et de la
jacobienne peut économiser un assemblage scalaire. Le choix reste local à
l'intégrateur. Il faut le consigner séparément de l'estampille du modèle.

```rust
use gazflow_core::transient::{NewtonPolicy, TransientConfig};

let mut reference = TransientConfig::new(hydraulic);
reference.newton_policy = NewtonPolicy::Reference;
let mut adaptive = reference.clone();
adaptive.newton_policy = NewtonPolicy::Auto;
```

## Décision et coût

Pour chaque étage, Auto conserve le nombre de corrections de la dernière
résolution admissible et un score entier borné entre −2 et 2. Le premier
rang observé initialise le score à zéro. Un score strictement positif
autorise la prédiction de ce rang sur le prochain étage de même type.
Seul un essai entier avec une direction issue des facteurs en cache peut
déclencher la dérivation anticipée.

| Observation | Variation du score |
|---|---:|
| La jacobienne anticipée sert à vérifier les critères de résidu et de bilan déjà atteints | +1 |
| La jacobienne anticipée arrive avant satisfaction de ces critères | −2 |
| Sans dérivation anticipée, le nombre de corrections se répète | +1 |
| Sans dérivation anticipée, le nombre de corrections change | −1 |

Cette pondération est une hypothèse de coût. Une anticipation inutile
suspend la suivante même au score maximal. Le temps mural ne participe à
aucune décision. Une résolution sans correction remet l'historique de
l'étage à zéro. Chaque historique est consommé avant la résolution et
réécrit seulement après succès.

## Domaine et protection de la trajectoire

Les deux étages TR-BDF2 ont des historiques séparés. En stockage
isotherme, ils conservent les mêmes facteurs numériques communs que la
référence. En relaxation thermique développée par étage, leurs pentes de
stockage peuvent différer et leurs facteurs restent distincts. Chaque
nouvelle factorisation réinitialise les historiques avant d'enregistrer
l'éventuel rang du nouvel étage. Une remise à zéro explicite de
l'intégrateur conserve la politique.

Le domaine comprend les seules mailles de conduite, avec GERG-2008
tabulé, gaz fixe, Colebrook-White sans surcharge, sans convection et
facteur de durée d'échange fini strictement positif. Les dérivations
contractées sont admises. Euler, l'isentrope, la relaxation exacte,
les lois actives conservées et les transports de composition ou d'énergie
gardent la référence. Les tests de compatibilité des facteurs
[restent ceux du noyau](newton58.md#conditions-et-repli).

Le [solveur](../../../back/crates/gazflow-core/src/steady/newton.rs)
conserve la positivité des pressions, la recherche d'Armijo, les limites
d'itérations, le contrôle du résidu, du bilan et du pas de Newton. Il
recalcule le résidu seul au même point si la dérivation échoue. Cette
situation, un échec de la direction en cache, un refus de cette direction,
un essai accepté avec longueur réduite ou une norme résiduelle qui reste
strictement supérieure à la moitié de la précédente suspendent Auto
pour la fin de la résolution et effacent le rang de cet étage. La perte
de contraction invalide aussi les facteurs selon la règle de référence.
Aucun renouvellement préventif des facteurs n'est ajouté.

## Nature des preuves

* **Comparaison interne.** Les [essais du solveur](../../../back/crates/gazflow-core/src/steady/newton/policy/tests.rs)
  contrôlent les rangs récurrents, tardifs et prématurés, les exclusions,
  la reprise et le nombre d'essais scalaires. Sur quatre mailles, un
  facteur construit avec quatre fois la jacobienne donne une correction
  proche du quart de la correction usuelle. Ce témoin force la perte de
  contraction. Le contrôle porte sur l'état, le rapport de convergence,
  la jacobienne finale et les factorisations face à la même perturbation
  en référence.
* **Bilan analytique et comparaison interne.** Sur la [conduite de 20 m](../../../back/crates/gazflow-core/tests/transient_newton57.rs),
  la masse est imposée par les débits aux deux extrémités. Le contrôle à
  10⁻⁷ kg et la comparaison octet par octet des séries adaptatives couvrent
  les deux estimateurs, la reprise Euler et les deux durées d'échange.
  [La limite de ces estimateurs sur la pression](newton57.md#limite-des-deux-estimateurs-sur-une-conduite-courte)
  subsiste même en cas d'identité des séries.
* **Comparaison sur réseau public.** Le [contrôleur D14](../validation/benchmarks/d14-full-networks/paires59.py)
  croise deux lois de stockage et deux estimateurs sur GasLib-135.
  La rampe de soutirage de 0,01 % est construite et les 29 stations sont
  en dérivation forcée. Chaque combinaison a sa propre référence.
  L'accord avec le même solveur sur cette journée ne mesure aucune
  erreur par rapport au terrain ou à des stations en régulation.

## Mesures du 27 décembre 2026

Sur [GasLib-135, scénario publié](../validation/benchmarks/d14-full-networks/paires59.json),
les quatre séries de vingt paires donnent les résultats suivants.
La pression imposée vaut 6 MPa. Les 29 stations sont en dérivation.
Les 168 simulations, chauffe incluse, couvrent chacune 86 400 s.
Au sein de chaque ligne, toutes les séries sérialisées ont la même
empreinte, les mêmes bilans, les mêmes pas et les mêmes compteurs contrôlés.

| Stockage | Estimation | Référence médiane (s) | Auto médiane (s) | Auto p95 (s) | Variation médiane par paire | Variation CPU par paire, médiane |
|---|---|---:|---:|---:|---:|---:|
| Relaxation | Doublement | 14,555 | 12,749 | 12,965 | −12,79 % | −14,28 % |
| Relaxation | Embarquée | 4,898 | 4,264 | 4,540 | −12,74 % | −13,07 % |
| Isotherme | Doublement | 10,346 | 8,609 | 8,861 | −16,58 % | −17,49 % |
| Isotherme | Embarquée | 3,332 | 2,831 | 3,045 | −14,52 % | −14,14 % |

Sur cette machine partagée, les 80 paires mesurées favorisent Auto.
Les deux estimateurs suivent des trajectoires distinctes. Les résultats
restent propres à ce réseau passif à gaz fixe avec deux fils de calcul.
Ni le seuil de 2 s ni une généralisation à des stations actives ou à
GasLib-4197 avec transport ne sont établis.

## Reproduction

Dans le conteneur, depuis `back`, avec le [budget CPU](../../testing/cpu-budget.md),
les données du corpus et un répertoire de résultats neuf, compiler sans
`d14-timings`.

```bash
set -eu
D=../docs/science/validation/benchmarks/d14-full-networks
cargo test --locked --profile validation -j 1 -p gazflow-core --lib -- \
    steady::newton assembly::system::reuse_tests --test-threads=1
cargo test --locked --profile validation -j 1 -p gazflow-core \
    --test transient_newton57 --test transient_reference --test transient_estimator \
    --test transient_thermal_relaxation --test architecture -- --test-threads=1
python3 -B -m unittest discover -s "$D" -p test_paires59.py
cargo build --locked --release -j 1 -p gazflow-io --bench d14_full_networks \
    --features nlp-ipopt --message-format=json > /tmp/d14build59.jsonl
b=$(python3 -B -c 'import json; print(next(o["executable"] for o in map(json.loads, open("/tmp/d14build59.jsonl")) if o.get("executable") and o["target"]["name"] == "d14_full_networks"))')
python3 -B "$D/paires59.py" "$b" /results/d14 --pairs 20
python3 -B "$D/paires59.py" /results/d14 --pairs 20
```

Le premier appel au contrôleur crée le journal `paires59.jsonl` et le
bilan `paires59.json`. Le second relit le journal. Pour un contrôle court,
utiliser `--pairs 1` dans les deux commandes. Chaque combinaison commence
par une paire de chauffe, puis l'ordre alterne en commençant par Auto.
Le [banc](../../../back/crates/gazflow-io/benches/d14_full_networks.rs)
lit `GAZFLOW_D14_NEWTON=auto` ou `reference`. Avec `GAZFLOW_D14_PROOF=1`,
il calcule l'empreinte de la série sérialisée complète après le
chronométrage de la simulation. Les temps CPU, les durées de processus
et les pics résidents incluent cette opération. Le contrôleur vérifie
les entrées, le binaire, les choix effectifs du modèle et du pas,
l'empreinte, les bilans et les compteurs disponibles à chaque passage,
chauffe comprise. Pour le temps de simulation et le temps CPU, les
variations sont calculées par paire selon `100 × (Auto / Reference − 1)`.
Le 95e centile est la valeur de rang `ceil(0,95 × n)` après tri croissant.

Le rapport conserve `performance_qualified: false`. Une paire isolée
contrôle la reproductibilité. Une décision sur la vitesse appelle vingt
paires sur une machine dédiée et des sollicitations plus diverses.
