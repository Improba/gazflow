# R11 · Première reprise sur 49 h du GasLib-40

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

Le témoin reprend le réseau, le gaz isotherme, le maillage, la nomination GasLib à 40 % et les deux vitesses de station du [banc GasLib-40 de 24 h](../transient/b14/choix40.md). Les empreintes publiées du réseau et des fichiers GasLib restent la référence de provenance. La première partie de cette note fixe les entrées avant mesure.

| Repère | Heure Europe/Paris | UTC | Temps physique |
|---|---|---|---:|
| Début de J | 25 octobre 2025, 6 h UTC+02 | 25 octobre, 04:00Z | 0 s |
| Première occurrence de 2 h | 26 octobre, 2 h UTC+02 | 26 octobre, 00:00Z | 72 000 s |
| Seconde occurrence de 2 h | 26 octobre, 2 h UTC+01 | 26 octobre, 01:00Z | 75 600 s |
| Début de J+1 et coupure | 26 octobre, 6 h UTC+01 | 26 octobre, 05:00Z | 90 000 s |
| Fin de la rampe B | 26 octobre, 7 h UTC+01 | 26 octobre, 06:00Z | 93 600 s |
| Fin de J+1 | 27 octobre, 6 h UTC+01 | 27 octobre, 05:00Z | 176 400 s |

Les 29 soutirages utilisent les mêmes consignes dans les deux conduites. Pour chaque journée gazière, le banc calcule aux nœuds horaires `q_base × (1 + 0,01 sin(2π × temps physique dans la journée / durée physique de la journée))`, puis interpole linéairement entre ces nœuds. Les deux expressions donnent la consigne de base à la jonction. Les deux heures locales de même nom conservent chacune leur instant et leur créneau physique. Les injections imposées, l’ancre `source_1` à 60 bar absolus et les cinq dérivations sont communes. A commande 7 000 tr/min sur toute la période. B passe de 7 000 à 6 500 tr/min entre la coupure et l’heure suivante et maintient cette consigne jusqu’à la fin.

Le banc calcule un seul état stationnaire initial, puis lance chaque conduite depuis cet état sur toute la chronologie. Il contrôle le passé accepté jusqu’à la coupure, la pression, les limites de fonctionnement, les débits aux 588 fins de pas de 300 s, les 1 421 masses horaires par conduite, les bilans et un stock final au moins égal au stock initial. Les seuils de la comparaison à 24 h restent applicables. Une valeur manquante ou un arrêt donnent un refus de preuve. Le combustible est donné selon les trois intégrations de sensibilité du banc à 24 h. Les chiffres mesurent le banc, sans déclaration de préférence à 49 h.

## Rapport au plan C10 et au coût

La date et les durées reprennent le [témoin civil C10](../../../testing/transport-plan-c10.md). Cette tranche emploie les profils linéaires et les commandes de vitesse du banc détaillé. Les nominations de l’interface C10 sont en paliers. Leur transposition exacte et le parcours de renomination commerciale sur le GasLib-40 restent à vérifier.

Le coût C09 reste `unavailable` dans le dossier. La provenance du gaz livré et celle du stock final ne sont pas suivies. Le gabarit d’optimisation C11 attend des frontières massiques imposées. Sur le banc, le [compte des achats](#achats-aux-trois-entrées) accepte une alimentation à pression imposée. Il associe chaque entrée physique à son prix fictif et mesure la dépense sur l’horizon, sans allouer la valeur aux clients.

## Exécution dans le banc de recette

Installer les fichiers GasLib déjà requis par `transient_day_active`. Depuis le workspace Rust, dans l’environnement de validation du dépôt, garder les trois sorties complètes dans un répertoire neuf et employer la même révision pour chaque invocation. `PROOFS` désigne ce répertoire.

```bash
cargo test --locked --release -p gazflow-io --test transient_day_active pair40:: -- --test-threads=1
cargo test --locked --release -p gazflow-io --test transient_day_active \
  pair40::plan49::export_inputs -- --exact --nocapture --test-threads=1 > "$PROOFS/entrees.log" 2>&1
for passage in premier second; do
  rc=0
  cargo test --locked --release -p gazflow-io --test transient_day_active \
    pair40::plan49::run_plan49 -- --ignored --exact --nocapture --test-threads=1 \
    > "$PROOFS/$passage.log" 2>&1 || rc=$?
  test "$rc" = 0 || test "$rc" = 101 || exit "$rc"
  grep -q 'PLAN49-RUN {' "$PROOFS/$passage.log" || exit 1
done
```

Depuis la racine du dépôt, relire les entrées préalables et les deux journaux. `B14_V1` désigne le fichier intact des consignes B14 v1. Le lecteur vérifie ses octets, confronte les frontières et les soutirages au nominal du 40, reconstitue les intégrations de combustible, contrôle le service par client et conserve un motif reproduit. Les codes 0, 1 et 2 distinguent une preuve de ce périmètre, un refus reproduit et des pièces incohérentes.

```bash
python3 -B scripts/plan49/verifier.py --b14 "$B14_V1" \
  "$PROOFS/entrees.log" "$PROOFS/premier.log" "$PROOFS/second.log"
python3 -B -m unittest discover -s scripts/plan49 -v
```

## Résultat de décembre 2026

Les deux exécutions indépendantes concordent sur le contenu des mesures. Le premier lecteur acceptait la grille exacte écrite en nombres décimaux puis échouait en indexant la liste des consignes. La relecture des mêmes journaux utilise le rang du pas après contrôle de la grille entière. Un décalage d’une demi-seconde reste refusé.

| Mesure | A | B |
|---|---:|---:|
| Heures physiques | 49 | 49 |
| Fins de pas | 588 | 588 |
| Livraisons horaires contrôlées | 1 421 | 1 421 |
| Débits contrôlés | 17 052 | 17 052 |
| Combustible, trapèzes (kg) | 25 388,75 | 24 495,89 |
| Stock final (kg) | 22 406 531,52 | 22 406 704,99 |

Les 300 pas précédant la coupure de J+1 sont communs. La différence de combustible A moins B va de 891,27 à 894,44 kg selon les trois calculs de l’intégrale. L’écart de 892,86 kg par les trapèzes est une estimation sur ce profil synthétique. Le stock final de B est supérieur de 173,48 kg à celui de A. Ces chiffres ne justifient aucun classement économique.

Empreintes SHA-256 des fichiers utilisés lors de cette lecture, avec les en-têtes et temps d’exécution propres à la campagne.

- Entrées `49df1320af2af61308d019649edff18372d265edcabb8ea2c331e49f78e64d31`
- Premier passage `8df1cfec8e996fe57712b541048845687dfb6c5a34975e2b87ff285c6795cf44`
- Second passage `a52c8fe6a8d641de9c10f4571cde8c78010b280d26b2f259b65e68172321c3f5`

## Achats aux trois entrées

Le [lecteur](../../../../scripts/plan49/achats.py) reprend les deux passages du banc et le même témoin B14. Les trois tests doivent avoir abouti. Le [barème fictif](../../../../scripts/plan49/tarif-synthetique.json) est commun aux deux trajectoires. Son empreinte SHA-256 vaut `a50599b8455a069ac58d18d9c5d01cea2246b277946efedabf5b09922ca9aa45`. Le tableau fixe le scénario avant le rejeu instrumenté.

| Jour | Durée | source_1 (€/kg) | source_2 (€/kg) | source_3 (€/kg) | Électricité (€/MWh) | Exploitation (€) |
|---|---:|---:|---:|---:|---:|---:|
| J | 25 h | 0,43 | 0,40 | 0,47 | 75 | 0 |
| J+1 | 24 h | 0,50 | 0,44 | 0,46 | 80 | 0 |

1. Le [banc](../../../../back/crates/gazflow-io/tests/support/plan49.rs) consigne les injections nettes calculées au départ et aux 588 fins de pas. La première entrée alimente directement `pipe_1`. À chacun des 589 instants, le lecteur vérifie l’accord avec son débit amont et la pression de 6 MPa absolus à 1 Pa près. Les injections des deux autres sources doivent suivre les consignes B14. Les tolérances de débit sont de 10⁻⁸ kg/s. Une injection négative à un instant observé interdit le compte.
2. À `source_3`, l’injection doit correspondre au débit entrant de la station 4. La différence entre ses deux ports doit retrouver le combustible et l’entraînement électrique doit être nul. Le combustible réduit la masse transmise. Son achat figure déjà à l’entrée. Les cinq stations en dérivation ont une consommation nulle contrôlée par le banc.
3. Le lecteur contrôle le calendrier UTC, les bornes tarifaires et le réseau. Les historiques d’achat, de combustible et de stock doivent coïncider jusqu’à 90 000 s inclus, en complément des contrôles de service, d’état initial et de préfixe. Chaque heure physique contient douze pas de 300 s. Les deux occurrences locales de 2 h restent séparées. Le tarif change à la frontière entre deux pas.
4. Les trapèzes utilisent les débits aux bornes de chaque pas, pour les achats et le combustible. Les livraisons restent intégrées par le moteur aux étages hydrauliques. À chaque heure et sur les 49 h, la valeur absolue de `achats − livraisons − combustible − variation du stock` doit rester au plus égale à **1 kg**. Ce seuil de rapprochement externe reprend celui du [témoin C11](c11.md). Il s’ajoute au contrôle du bilan du solveur et du stock à chaque instant.
5. Pour chaque source et chaque heure, le compte multiplie la masse achetée par le prix du jour. Il ajoute les charges communes une fois par jour. Pour chiffrer une baisse avec B, le stock final de B doit atteindre au moins celui de A. La dépense maximale de B sur les trois règles d’intégration (rectangles à gauche, à droite, trapèzes) doit rester strictement sous la dépense minimale de A. Cette sensibilité ne borne pas les fluctuations entre observations. Le compte ignore la valeur du stock de clôture et ne garantit ni qualité livrée ni optimum économique.

Depuis la racine du dépôt, après les deux passages décrits ci-dessus, lancer le contrôle suivant.

```bash
python3 -B scripts/plan49/achats.py --b14 "$B14_V1" \
  --tarif scripts/plan49/tarif-synthetique.json \
  "$PROOFS/entrees.log" "$PROOFS/premier.log" "$PROOFS/second.log" > "$PROOFS/achats.json"
```

Le code 0 signale une baisse estimée dans ce scénario. Le code 1 laisse l’écart indisponible. Le code 2 signale un contrôle en échec ou des pièces invalides. Conserver les journaux, le barème et le rapport `gazflow-plan49-purchases/v1` ensemble. Les empreintes identifient les fichiers relus. Elles ne certifient pas leur origine opérationnelle.

### Rejeu instrumenté du 20 décembre 2026

Sur les journaux historiques, le lecteur renvoie le code 1. Il manque 589 relevés par trajectoire. Les livraisons plus le combustible et la variation du stock, diminuées des deux injections imposées, donnent 11 194 331,954 kg pour A et 11 193 612,575 kg pour B. Ce calcul par différence ne permet pas de vérifier les débits de l’ancre ni de les répartir entre les deux tarifs.

Les deux nouveaux passages concordent. Après retrait du champ `supply_samples`, les données de preuve retrouvent celles de la première campagne. Les débits observés de `source_1` vont de 62,108 à 64,753 kg/s. Chaque trajectoire livre 33 464 550 kg.

| Mesure | A | B |
|---|---:|---:|
| Achat à source_1 (kg) | 11 194 332,192 | 11 193 612,813 |
| Achat à source_2 (kg) | 11 154 850 | 11 154 850 |
| Achat à source_3 (kg) | 11 154 850 | 11 154 850 |
| Écart absolu maximal du bilan externe sur une heure (kg) | 0,11537 | 0,11537 |
| Écart du bilan externe sur 49 h (kg) | +0,23794 | +0,23768 |
| Dépense J, trapèzes (€) | 7 410 262,17 | 7 410 262,17 |
| Dépense J+1, trapèzes (€) | 7 655 249,51 | 7 654 889,82 |
| Dépense totale avant arrondi des journées (€) | 15 065 511,67 | 15 065 151,98 |

Avec B, la réduction du combustible de 892,856 kg et le stock final supérieur de 173,477 kg donnent une baisse des achats estimée à 719,379 kg. Elle porte uniquement sur J+1 à `source_1`. À 0,50 €/kg, la dépense estimée baisse de **359,69 €**. Le calcul décimal direct sur les paires de débits bruts retrouve 359,689438626 € à 10⁻⁸ € près. Les neuf combinaisons des trois intégrations pour A et B donnent des écarts allant de 242,47 à 476,91 €. Cette comparaison vaut pour les hypothèses du banc uniquement.

Empreintes SHA-256 du rejeu instrumenté

- Entrées `04f5dfa5859b9b73debdf1a474d68092b2be42b01e33b5b3e163d6190e21b914`
- Premier passage `3111498ce819198ffda9f6a14e09ee7d0cbed9dc79809c1cac354a7c1b62494c`
- Second passage `380521f65473e225b85f333f530a9ed17561ce6a69623b0fdfbb5d676732d42f`
- Rapport des achats `a8cfd9d074f896ce7ae3dd81313a0da9da368209d996f6dd087d49ebf021962e`

## Relire le rapport dans GazFlow

À partir des trois journaux, produire un fichier neuf dans le dossier de l’étude. Le lecteur crée ce fichier lorsque les deux passages concordent et que les contrôles aboutissent. Il affiche alors son SHA-256 sur la sortie d’erreur standard. Transmettre le fichier et communiquer cette empreinte séparément. Conserver les journaux et le témoin B14 v1 pour la relecture détaillée.

```bash
python3 -B scripts/plan49/verifier.py --b14 "$B14_V1" --export-plan "$PROOFS/rapport-49h.json" \
  "$PROOFS/entrees.log" "$PROOFS/premier.log" "$PROOFS/second.log"
```

Dans **Plan de transport J/J+1**, ouvrir **Comparer deux plans sur 49 h**, joindre le rapport, saisir l’empreinte et cliquer sur **Lire le rapport 49 h**. La comparaison montre les jours civils, les stocks, les trois estimations de combustible, le service contrôlé et la cause du coût indisponible. Le volet lit le rapport localement. Le contrôle de SHA-256 rapproche les octets reçus de l’empreinte communiquée. Le rapprochement de l’identité de l’émetteur et la validation relèvent de la revue humaine.

Tester la lecture complète sur un front de recette. Donner au script le fichier et le SHA-256 affiché par le lecteur. En mode protégé, le scénario utilise le jeton de l’utilisateur au moyen de `GAZFLOW_PLAN49_TOKEN`.

```bash
GAZFLOW_PLAN49_PROOF="$PROOFS/rapport-49h.json" GAZFLOW_PLAN49_SHA256="$REPORT_SHA256" \
  node scripts/test-plan49-browser.cjs
```
