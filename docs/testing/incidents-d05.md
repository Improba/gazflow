# D05 · Alarmes sur banc synthétique isolé

Le module `gazflow_study::incidents` traite un rejeu causal à cadence fixe avec une prévision nominale archivée, deux mesures de pression redondantes et, pour chaque section, les débits moyens de l’intervalle écoulé et l’inventaire à son terme. L’exemple `diagnose_d05` lit des fichiers locaux. Les mesures portent une borne d’erreur absolue. La durée d’un pas, les seuils et le nombre de confirmations viennent du [protocole figé](incidents-d05-protocole.json).

Le [témoin R14 de panne et de levée d’ambiguïté](r14-horloge.md) mesure séparément une perte masquée, une fausse alerte et une détection retardée à 300 s. Les 627 créneaux réservés gardent leur score initial.

## Règles de diagnostic

- Une dérive est signalée après deux écarts consécutifs de même signe entre les deux pressions, au-delà de la somme des bornes et de 120 Pa. La prévision nominale situe le désaccord lorsqu’une seule mesure est en dehors de sa bande. Sinon les deux voies restent candidates. Une variation de pression commune aux deux voies est compatible avec un changement de régime.
- Une perte simulée est signalée après deux résidus positifs consécutifs sur une même section. Le résidu est le débit entrant moins le débit sortant moins la variation d’inventaire divisée par la durée du pas. Sa demi-largeur additionne les bornes des deux débits et celles des deux inventaires divisées par la durée du pas. La borne inférieure doit dépasser 0,30 kg/s. Toute section absente ou dont la borne supérieure dépasse le seuil reste candidate. Une localisation unique exige un seul candidat. Ces ensembles décrivent la résolution permise par les signaux du banc.
- Une entrée manquante est visible dès le premier pas. Deux pas consécutifs avec au moins une entrée manquante déclenchent une alarme d’indisponibilité. Les autres diagnostics continuent là où leurs entrées restent suffisantes. Un cycle nominal indisponible rend tous les bilans et la paire de pressions inexploitables. La reprise du bilan exige deux inventaires successifs admissibles. L’observabilité et les alarmes sont publiées à chaque pas. La confirmation horodate l’émission effective.

Le diagnostic refuse une heure non contiguë, un changement de liste de sections, une valeur non finie ou une référence émise au même instant que le point observé ou après lui. Fournir un créneau explicite pendant une lacune avec une référence ou une observation nulle. L’horloge est en millisecondes UTC. Les pressions sont absolues et les débits sont positifs dans le sens de référence de la section.

`CycleEvidence::from_report` accepte un point exact de la variante demandée dans une fenêtre D04 complète. Le cycle doit être frais, éligible, terminé dans son budget et déjà disponible à l’instant du point. Chaque fenêtre conserve ses propres empreintes et bornes de couverture. Le banc principal utilise une référence synthétique calculée séparément. Le test d’interopérabilité rejoue la conduite D04 inchangée et exerce l’adaptateur sur ses rapports.

## Corpus et méthode de notation

Le générateur préfixe chaque trajectoire par son inventaire initial et prescrit ensuite la livraison amont, les incréments de stockage et les soutirages supplémentaires annotés. Sa continuité propage les débits de l’amont vers l’aval. Les pressions redondantes reçoivent des perturbations indépendantes et la dérive annoncée. Les suppressions d’entrées sont fixées à l’avance. Les trois trajectoires de développement et les dix trajectoires réservées emploient des graines distinctes. Les fenêtres corrélées restent dans leur trajectoire d’origine.

Les [empreintes fixées](incidents-d05-empreintes.json) attestent les fichiers d’observations, d’annotations et de seuils avant le premier calcul du diagnostic. Le détecteur ouvre les observations et les seuils. Le scoreur accède ensuite aux annotations et vérifie leur empreinte ainsi que celles déclarées par le diagnostic. Le scoreur exige aussi tous les rejeux d’une même partition et la grille temporelle complète de chaque trajectoire, y compris les périodes normales. Une alarme continue compte une fois. Sa première émission doit appartenir à l’intervalle annoté du même type et du même rejeu. L’appariement est un à un. Les événements intégralement masqués restent comptés dans le rappel. Le taux de faux positifs par créneau utilise les créneaux hors annotation du type considéré. Les délais et la localisation utilisent la première émission des événements appariés.

## Résultats réservés

| Régime | Créneaux | Dérives détectées | Indisponibilités détectées | Pertes détectées | Localisations de pertes uniques justes / ambiguës | Fausses alertes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Stable | 241 | 1/1 | 1/1 | 2/3 | 1 / 1 | 0 |
| Transition | 193 | 1/1 | 2/2 | 1/2 | 1 / 0 | 0 |
| Pointe | 193 | 1/1 | 2/2 | 2/2 | 1 / 1 | 0 |
| Total | 627 | 3/3 | 5/5 | 5/7 | 3 / 2 | 0 |

Les événements de perte détectés et les indisponibilités déclenchent à 60 s. Les trois dérives déclenchent à 180, 180 et 300 s. Les deux ensembles de localisation ambigus comptent chacun deux sections et contiennent la section annotée. Les deux pertes manquées sont un faible soutirage supplémentaire de 0,13 kg/s et un événement entièrement masqué par l’indisponibilité du cycle. La paire de pression est non observable sur 0, 29 et 8 créneaux dans les régimes stable, transition et pointe. Pour la section amont, le bilan est non observable sur respectivement 4, 21 et 27 créneaux, amorçage inclus. Le score détaillé conserve les plages pour toutes les sections.

Les neuf critères préfixés sont satisfaits. Les deux rejeux réservés donnent des diagnostics identiques octet pour octet. Le test R14 retrouve 0,5 de précision et 0,5 de rappel sur sa référence de deux événements et d’une fausse alerte. Parmi les 15 cycles D04 réellement rejoués, l’adaptateur admet neuf références nominales à +60 s. À +59,999 s, aucune référence exacte n’existe. Le [résumé machine](incidents-d05-resultats.json) fixe les comptes et les empreintes des preuves.

## Reproduire

Dans le conteneur backend, depuis `/app/back`, le contrôle automatisé compare les deux rejeux à leurs empreintes respectives, puis vérifie la couverture, les neuf critères et les métriques publiées pour chaque régime. Les observations et la vérité réservée sont recréées dans un répertoire temporaire.

```sh
cargo build --locked -p gazflow-study --example diagnose_d05
python3 -B ../scripts/incidents-d05/verify_holdout.py target/debug/examples/diagnose_d05
```

Depuis la racine du miroir, générer les entrées dans un répertoire neuf et comparer leur manifeste aux empreintes versionnées. L’audit Python s’exécute hors ligne.

```bash
export PYTHONDONTWRITEBYTECODE=1
python3 -m unittest discover -s scripts/incidents-d05 -v
python3 scripts/incidents-d05/generate.py docs/testing/incidents-d05-protocole.json preuves-rejeu
cmp preuves-rejeu/manifest.json docs/testing/incidents-d05-empreintes.json
```

Dans l’image locale `gazsim-back:latest` sans réseau, monter le miroir sous `/app`, les caches de dépendances `gazsim_cargo-registry` et `gazsim_cargo-git`, et la cible dédiée `gazsim_d05-target`. Depuis `/app/back`, avec `CARGO_TARGET_DIR=/target` et `OMP_NUM_THREADS=1` :

```bash
cargo test --offline --locked -j 3 -p gazflow-study
cargo build --offline --locked -j 3 -p gazflow-study --example diagnose_d05 --example estimate_d02 --example anticipate_d04
r=/app/preuves-rejeu
"$CARGO_TARGET_DIR/debug/examples/diagnose_d05" replay "$r/holdout-observations.json" "$r/thresholds.json" > "$r/holdout-diagnoses.json"
"$CARGO_TARGET_DIR/debug/examples/estimate_d02" prepare "$r/d02"
"$CARGO_TARGET_DIR/debug/examples/anticipate_d04" "$r/d02/observations.json" "$r/d04" 108600000
"$CARGO_TARGET_DIR/debug/examples/diagnose_d05" project-cycles "$r/d04/cycles" nominal 60000 > "$r/d04-projections.json"
```

Depuis la racine du miroir, noter les diagnostics réservés et consulter le verdict.

```bash
python3 scripts/incidents-d05/score.py docs/testing/incidents-d05-protocole.json \
  preuves-rejeu/holdout-truth.json preuves-rejeu/holdout-diagnoses.json \
  preuves-rejeu/holdout-score.json --holdout docs/testing/incidents-d05-empreintes.json
```

## Domaine

La fuite représentée est un soutirage supplémentaire prescrit dans une chaîne fictive de trois volumes. Le générateur et le détecteur partagent la relation de conservation de masse, avec des bruits bornés et une référence de pression contrôlée. La campagne établit le comportement du diagnostic et du scoreur dans ce cadre. Elle laisse ouvertes l’erreur de modèle, l’incertitude d’inventaire reconstruite, les longues corrélations, les événements simultanés du même type et les preuves sur mesures synchronisées. Les ensembles de localisation sont des candidats par section, sans niveau de confiance probabiliste. Pour D10, conserver le découpage par trajectoire et publier séparément les résultats des séries mesurées si des séries compatibles deviennent disponibles. Le verdict s’applique au banc synthétique hors ligne.

Lire la [reconstitution des pertes et des localisations](incidents-d05-pertes.md) sur les 627 créneaux réservés.
