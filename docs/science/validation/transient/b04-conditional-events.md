# B04 · Événements et franchissements

Le banc utilise un réseau maillé construit de cinq nœuds, quatre conduites et deux vannes. Les manœuvres de la journée sont la fermeture de `w` à 02:00, sa réouverture à 06:00, puis la fermeture conditionnelle de `v` durant la montée de soutirage de 08:00 à 10:00. Le test vérifie les débits de part et d'autre des manœuvres, l'encadrement de la troisième, l'ordre et le bilan de masse, aux pas imposés de 150 s et 300 s.

## Résolution des signaux courts

| Cas construit | Attente fixée par le scénario |
|---|---|
| Pression imposée à `a` de 5,00 à 4,94 MPa entre 120 et 150 s, puis retour à 5,00 MPa à 180 s | Pour le seuil de 4,95 MPa, le signal passe sous le seuil à 145 s et redevient sûr à 155 s. Un pas nominal de 100 s doit retrouver un déclenchement dans cet intervalle avec la tolérance de 10 s. |
| Même signal, tolérance de 1 s | Le plancher instantané du schéma boîte empêche de ramener l'intervalle à 1 s. Le résultat doit garder le franchissement constaté, déclarer `tolerance_met: false` et rattacher l'intervalle `time_tolerance` à l'événement. |
| Soutirage à `c` de 6 à 40 kg/s en 60 s puis retour à 6 kg/s en 60 s, pas strict de 60 s | Dans la trajectoire numérique obtenue avec le stockage par défaut (relaxation thermique), pour le seuil de 4 965 000 Pa à `b`, l'étage vers 95,147 s lit environ 4 963 500 Pa. Les deux états acceptés à 60 et 120 s sont du côté sûr, à environ 4 966 216 et 4 981 031 Pa. Avec ce pas imposé, il faut signaler `interior_witness` sur [60 s, 120 s] et garder la vanne ouverte. Pour mémoire, en stockage isotherme, avant le 25 décembre 2026 : pointe de 22 kg/s, seuil de 4 978 000 Pa, étage à 4 977 337 Pa, états acceptés à 4 979 582 et 4 986 247 Pa ; la pointe a été relevée pour que l'étage franchisse encore le seuil. |

Le premier signal fournit un instant de franchissement exact par interpolation de la commande. Le troisième cas éprouve uniquement le comportement du diagnostic sur des états d'étage, dont la valeur peut dépendre de la discrétisation.

L'hystérésis est vérifiée sur trois excursions successives. Le seuil distinct de réarmement conserve le premier déclenchement. Quand les deux seuils coïncident, les trois déclenchements sont retrouvés. Pour deux actions contradictoires simultanées, le test inverse les déclarations, compare les temps et valeurs des déclenchements, puis vérifie l'organe dans l'état qui suit. Un test du calendrier couvre deux commandes arrivées au même instant après des déclenchements enregistrés dans l'ordre inverse de leurs déclarations.

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core --lib --test transient_events
docker compose run --rm --no-deps back cargo test --locked -p gazflow-server \
  --test api_v2 transient_conditional_events_publish_their_trigger_and_action_instants
```

## Reprise après un saut

Les [tests de reprise](../../../../back/crates/gazflow-core/tests/transient_events.rs)
imposent à 12 s un saut de 5,00 à 4,94 MPa au nœud `a`. La pression franchit
le seuil de 4,95 MPa, avec une tolérance demandée de 1 s. Avec le stockage par
défaut, les planchers de CFL inverse des mailles de 1 000 m suivent la célérité
adiabatique `c_s = 458,3 m/s` : environ 1,09 s pour la reprise Euler et 7,45 s
pour le pas TR-BDF2 adaptatif qui la suit.

`restart_cannot_bisect_when_the_next_tr_step_would_not_fit` finit à 20 s. Les
8 s restantes contiennent une reprise Euler, mais pas cette reprise suivie de
la réserve du pas TR-BDF2 (8,54 s). Le test exige un franchissement unique sur
[12 s, 20 s], `tolerance_met: false` et le signalement `time_tolerance`. La
détection à 20 s ne donne pas une localisation à la seconde.

`a_restart_bisection_leaves_a_tail_that_the_next_tr_step_reaches` finit à
21,5 s. Une bissection arrêtée au plancher Euler laisserait 8,41 s, hors de
portée du pas suivant (quatre fois 1,09 s, relevé à son plancher de 7,45 s) et
plus court que deux tels pas. Le pas de reprise est allongé à 9,5/5 = 1,9 s,
et le franchissement est daté à 13,9 s, toujours avec `tolerance_met: false`.

Pour mémoire, en stockage isotherme, avant le 25 décembre 2026 : horizon de
21,5 s, retour à TR-BDF2 exigeant environ 8,82 s et pas Euler minimal
d'environ 1,29 s ; le franchissement était daté à 21,5 s.

## Résultat v2

`conditional_monitoring` est transmis par la réponse de calcul et par les trames terminales directes et rejouées. Le champ reste disponible en sortie réduite et lors d'un arrêt après calcul d'un préfixe. Il est absent des anciens résultats et des études sans événement conditionnel surveillé. Chaque intervalle non résolu contient l'identifiant de l'événement, les instants de début et de fin en secondes et sa raison. L’absence de la grandeur suivie à une extrémité est explicitement signalée par `missing_observation`. Le test efface le débit d'entrée à l'état initial, comme dans un profil maillé fourni, et vérifie que le premier débit observé du côté déclenché ne commande pas la vanne.

`sampled` qualifie la seule observation numérique disponible. La couverture des extrema dans `summary` s'applique aux pas acceptés et reste distincte. Un franchissement hors des états examinés demeure possible. Même sur un horizon convergé, la réponse ne fournit pas de verdict de respect continu des limites. [Règles de déclenchement](../../model/07-numerics.md#événements-conditionnels-étape-4b) · [Contrat OpenAPI v2](../../../contracts/openapi-v2.yaml)
