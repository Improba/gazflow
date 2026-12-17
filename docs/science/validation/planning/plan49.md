# R11 · Première reprise sur 49 h du GasLib-40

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

La dépense reste `unavailable`. L’ancre de pression fournit le gaz physiquement requis, et le témoin ne fournit ni tarif d’achat ni suivi de provenance du gaz compatible avec le compte C09. Le gabarit d’optimisation C11 attend des frontières massiques auditées. Le dossier gèle cette déclaration avec les entrées. Il conserve les mesures de combustible en kg et ne les convertit pas en euros. Les tarifs des exemples synthétiques C09 ne s’appliquent pas à cette étude.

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
