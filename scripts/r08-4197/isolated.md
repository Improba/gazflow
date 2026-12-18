# R08 · Isoler trois commandes après les refus de C et D

C à froid et [D avec l’amorce de B](restart.md) ont échoué sur les mêmes objets, `controlValve_28` et `sink_178`, avec le même diagnostic `ill_posed`. L’empreinte SHA-256 du journal D est `0b418f79c02448522c5f70689812b7b88f9db1e9887787ab4eb1204f72e2902c`. Cette répétition exclut une résolution réussie par la seule mise à disposition de B dans cet essai. Elle ne démontre ni l’absence d’une solution ni l’impossibilité de livrer `sink_178`. Les plafonds de sortie du régulateur et du nœud étaient déjà dépassés en A et en B.

Un [test distinct](../../back/crates/gazflow-io/tests/r08_4197_isolated.rs) exécute trois résolutions stationnaires indépendantes à froid, dans l’ordre du tableau. Chacune garde la consigne de 141 825 Pa absolus sur le départ 116 et ajoute une seule commande au réglage de B. Aucune reprise d’un état précédent, modification de la demande, réduction de seuil ou intégration temporelle.

| Cas | Départ ajouté | Sortie | Consigne de bride (Pa abs) |
| --- | --- | --- | ---: |
| E17 | `controlValve_17` | `sink_616` | 476 325 |
| E62 | `controlValve_62` | `sink_349` | 276 325 |
| E120 | `controlValve_120` | `sink_970` | 301 325 |

Le [lecteur](isolated.py) vérifie les journaux historiques, les trois cas distincts, le réseau, le gaz, la commande B reconstruite et les consignes. Pour chaque résolution réussie, il applique les [contrôles de C](group.md) aux deux départs commandés et vérifie aussi le service, le débit direct, la perte d’ouverture à 1 Pa près et les bornes de débit des deux autres départs et du 28. Les pressions, les débits, les marges, les changements de mode, les références flottantes et les dépassements apparus ou corrigés sont comparés à B. Les limites physiques ne reçoivent aucune tolérance. Tout nouveau dépassement de pression, changement d’ensemble de références flottantes ou défaut de service écarte l’effet isolé. Les dépassements subsistants excluent la faisabilité en pression.

Une commande qui reproduirait seule le refus de C et D suffirait à déclencher le même diagnostic dans cette expérience. Elle ne serait pas nécessairement la cause première de la difficulté numérique. Si les trois essais convergent, leur réussite séparée ne démontre aucune réussite simultanée. Arrêt après ces trois essais.

## Observation expérimentale de Newton

Une instrumentation facultative, extérieure à la livraison, observe le départ 28 avant la première étape froide, à son issue puis au dernier itéré en échec avant requalification éventuelle. La sonde enregistre le rapport de Newton, les deux pressions, le débit, l’injection résolue pour cette itération de qualité et les échelles. Elle ne modifie aucune équation. La branche de pression utilisée par le diagnostic de connectivité est celle du minimum. Newton peut employer une autre dérivée pendant sa progression.

L’argument de projection est le débit divisé par son échelle moins l’écart de pression divisé par son échelle. L’écart vaut la pression aval moins la pression amont augmentée des deux pertes, soit 150 000 Pa ajoutés à la différence aval moins amont. Un argument négatif signifie une perte du lien selon cette dérivée, y compris si le débit de l’itéré est encore positif. Le lecteur confronte ce signe à la dépendance observée, sauf à 10⁻¹⁴ près de l’égalité à cause de la conversion aller-retour en unités physiques. Ce contrôle de cohérence d’une trace ne change aucun seuil d’acceptation. Un itéré en échec ne constitue pas un état de service.

## Rejeu

Fournir au lecteur le corpus externe `DAT`, le journal A/B `AB`, les dossiers de C et D contenant `c.log`, `c.status`, `d.log`, `d.status`, et un répertoire neuf `OUT` hors dépôt. Les calculs Rust lisent uniquement le corpus. Dans le conteneur backend, exécuter une seule fois la commande suivante avec les deux flux réunis dans `e.log` et le code du processus dans `e.status`. Avec la sonde expérimentale, ajouter `R08_TRACE=1` dans le conteneur et `--trace` au dernier appel du lecteur.

```sh
cargo test --locked --release -p gazflow-io --test r08_4197_isolated isolated_additions -- --ignored --exact --nocapture
```

Depuis la racine du dépôt, effectuer les contre-tests puis la lecture.

```sh
a=scripts/r08-4197
python3 -B "$a/test_isolated.py" "$DAT" "$AB" "$C" "$D"
python3 -B "$a/isolated.py" "$DAT" "$AB" "$C" "$D" "$OUT" > "$OUT/isolated.json"
```

Le code 0 exige trois effets isolés, le code 2 signale au moins un refus ou effet non démontré et le code 1 une preuve invalide. Chaque verdict reste individuel. Sources et attribution dans la [fiche A/B](README.md).

Les [mesures E17, E62 et E120 et l’essai F120](scaled.md) documentent la sélection des références, le blocage de Newton et une reprise à commandes identiques.
