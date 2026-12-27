# Newton Auto par défaut en transitoire

Le [constructeur de l'étude](../../../back/crates/gazflow-core/src/transient/study.rs)
et `NewtonPolicy::default()` demandent désormais `Auto`. Le moteur choisit
à chaque étage s'il peut anticiper le calcul de la jacobienne. En Rust,
pour retrouver le chemin de référence sur tous les étages d'une étude,
fixer la politique avant de construire l'intégrateur.

```rust
use gazflow_core::transient::{NewtonPolicy, TransientConfig};

let automatic = TransientConfig::new(hydraulic);
let mut reference = automatic.clone();
reference.newton_policy = NewtonPolicy::Reference;
```

Les [études locales, HTTP et en flux](../../../back/crates/gazflow-study/src/transient.rs)
utilisent le même constructeur. Le réglage `gerg_isothermal_table` reste
facultatif et désactivé par défaut. Les calculs directs restent donc en
référence. L'estampille du modèle et le contrat JSON ne changent pas.
Pour reproduire un chronométrage, consigner la version du moteur, la
politique demandée et les paramètres de l'étude.

## Conditions d'activation

1. **Configuration.** Un cache interne sans configuration garde
   `Reference`. Le constructeur l'utilise en l'absence de table, en présence
   de transport de composition ou d'énergie, d'un gaz décrit par grandeurs
   globales, d'une surcharge de frottement ou de viscosité, d'un réglage
   par conduite ou d'une session de reprise C12. La relaxation exacte et
   les facteurs de durée d'échange nuls, négatifs ou non finis excluent
   aussi l'anticipation. Les contrôles de validité ordinaires s'appliquent.
2. **Étage.** Le [sélecteur](../../../back/crates/gazflow-core/src/steady/newton/policy.rs)
   exige TR-BDF2, GERG-2008 tabulé à gaz fixe, Colebrook-White, sans
   convection, en stockage isotherme ou en relaxation développée par
   étage. Le [système assemblé](../../../back/crates/gazflow-core/src/assembly/system.rs)
   doit contenir au moins une maille, exclusivement des mailles de conduite,
   sans gaz locaux, avec interpolation de pression. Les stations en
   dérivation forcée contractées du banc D14 satisfont cette condition.
   Une loi de régulation conservée ou un pas de reprise Euler efface
   les deux historiques Auto.
3. **Essai de Newton.** Les [règles de crédit et d'interruption](newton59.md)
   restent en vigueur. Sans facteurs compatibles, l'étage apprend à froid.
   Une prédiction ne s'applique qu'à un essai entier avec direction issue
   du cache. Si la dérivation échoue, le solveur réessaie au même point
   avec le résidu seul. Une perte de contraction suspend l'anticipation
   et invalide les facteurs. La recherche d'Armijo, les seuils de
   convergence, les bilans et le contrôle de pas restent communs.

## Portée des contrôles

| Preuve | Témoin | Contrôle |
|---|---|---|
| Comparaison interne | [Quatre mailles à gaz fixe](../../../back/crates/gazflow-core/src/steady/newton/policy/tests.rs) | Résultats sérialisés et nombre d'essais scalaires avant et après remise à zéro. Le défaut doit économiser des essais après apprentissage avec chacune des deux lois de stockage. |
| Repli déterministe | [Sélection et solveur](../../../back/crates/gazflow-core/src/steady/newton/policy/tests.rs) | Exclusions, régulateur conservé, reprise Euler et perte de contraction imposée. Sur les surcharges testées, les essais scalaires doivent rester identiques à la référence même après six passages. |
| Bilan analytique et comparaison interne | [Conduite de 20 m](../../../back/crates/gazflow-core/tests/transient_newton57.rs) | Stock et intégrale des débits à 10⁻⁷ kg, deux estimateurs, saut à 40 s. Identité des séries et contrôle séparé des masses livrées aux sorties, absentes du JSON. |
| Non-régression des études | [Table GERG](../../../back/crates/gazflow-server/tests/offline_transient.rs) et [reprise C12](../../../back/crates/gazflow-study/tests/multi_period_planning.rs) | Sélection explicite de la table, compatibilité du calcul direct et du rejeu C12 à gaz parfait. |
| Comparaison interne sur géométrie publique | [D14](../validation/benchmarks/d14-full-networks/paires59.py) | GasLib-135, 29 stations en dérivation forcée, rampe construite de 0,01 %, 86 400 s à deux fils. Chaque loi et chaque estimateur disposent de leur propre référence. |

L'identité entre les deux chemins de Newton ne borne ni l'erreur de
pression ni l'erreur de phase. Le contrôle D14 porte sur un cas passif.
Il ne mesure ni les performances de stations en régulation, ni l'accord
avec un réseau instrumenté.

## Comparaison du 27 décembre 2026

Le [rapport non instrumenté](../validation/benchmarks/d14-full-networks/paires60.json)
réunit 168 simulations de la même journée, à deux fils sur un poste partagé.
Pour chaque ligne, la paire de chauffe précède vingt paires mesurées.
Le défaut passe en premier dans les paires impaires. Le [contrôle des
archives](../validation/benchmarks/d14-full-networks/test_paires59.py)
retrouve les entrées, les réglages, les empreintes des séries et des états
terminaux, les bilans et les compteurs du [lot précédent](newton59.md).
Chaque passage comporte 288 pas acceptés sans rejet. Le doublement résout
1 728 étages et l'embarqué 580. Les trajectoires peuvent différer entre
lignes.

| Stockage | Estimateur | Référence médiane (s) | Défaut médian (s) | Défaut p95 (s) | Variation médiane par paire | Variation CPU médiane par paire |
|---|---|---:|---:|---:|---:|---:|
| Relaxation | Doublement | 13,900 | 12,062 | 12,251 | −13,30 % | −14,13 % |
| Relaxation | Embarqué | 4,587 | 3,980 | 4,092 | −13,27 % | −12,96 % |
| Isotherme | Doublement | 9,674 | 8,218 | 8,353 | −14,77 % | −16,43 % |
| Isotherme | Embarqué | 3,207 | 2,725 | 2,844 | −14,81 % | −14,50 % |

Chaque variation vaut `100 × (défaut / référence − 1)` dans une même paire.
Le p95 est la 19e valeur sur 20 après tri croissant. Les 80 paires
mesurées favorisent le défaut en durée de simulation et en temps CPU.
L'ordre de passage a un effet possible sur l'amplitude mesurée. En
relaxation avec l'estimateur embarqué, la baisse médiane vaut 11,94 %
lorsque le défaut passe en premier et 14,51 % lorsqu'il passe en second.
Les quatre configurations conservent le même sens de variation dans
les deux ordres. Aucun des 168 passages ne descend sous 2 s. Les mesures
ne permettent pas de garantir ces gains sur un autre matériel ou un
autre régime.

## Reproduction du contrôle D14

Dans le conteneur, depuis `back`, reprendre la [compilation D14 sans
instrumentation](newton59.md#reproduction) pour obtenir l'exécutable
`$b`. Utiliser un répertoire neuf et le [budget CPU](../../testing/cpu-budget.md).

```bash
D=../docs/science/validation/benchmarks/d14-full-networks
python3 -B -m unittest discover -s "$D" -p test_paires59.py
python3 -B "$D/paires59.py" "$b" /results/d14 --pairs 20 --default
python3 -B "$D/paires59.py" /results/d14 --pairs 20 --default
```

Le [banc](../../../back/crates/gazflow-io/benches/d14_full_networks.rs)
lit `GAZFLOW_D14_NEWTON=reference` pour la référence. Le contrôleur retire
cette variable de l'environnement du second bras. Il vérifie alors
`proof.newton_default = true` et `requested_newton_policy = auto` à chaque
passage, y compris à la chauffe. Le journal `paires60.jsonl` et la section
`policies` du rapport conservent ces deux indicateurs. L'empreinte SHA-256
de la série est calculée après le chronométrage de la simulation. Les durées
CPU et de processus incluent le calcul de cette empreinte. Les deux appels
contrôlent la même séquence et produisent le rapport `paires60.json`.
Pour un contrôle court d'identité, remplacer `--pairs 20` par `--pairs 1`
dans les deux commandes. Le rapport maintient `performance_qualified: false`.
