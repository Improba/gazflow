# C05S · Deux sorties calculées pour comparer les 324 premiers pas

Voir les [mesures du 17 décembre 2026](mesures-c05s.md) pour le verdict de C05S, les bilans et les conditions réelles de calcul.

Le [premier essai de réserve](README.md) C05R a atteint 86 400 s avec 350 pas acceptés et un défaut de masse cumulé de 9,014 × 10⁻⁹ kg. Il reste refusé. Ses 322 premiers enregistrements coïncident avec ceux de la politique à 256 hors durée et mémoire. Depuis 81 000 s la réserve a rejoint directement 81 300 s, tandis que le témoin à 256 s'est arrêté à 81 150 puis 81 225 s. Comparer les lignes de même rang confronte dès lors des états d'instants différents.

## Expérience supplémentaire

Le [protocole C05S](split_protocol.json) porte l'empreinte SHA-256 `7550025ef7ad3a37ca57aeaf96aa3bca279086c61f8a6bbd4504ef710a6b53fb`. Le test `gaslib4197_split_outputs` repart de l'initialisation stationnaire. La politique de réserve, les limites, la loi de gaz, les 25 nœuds du profil hydraulique, le plafond de pas de 300 s, les 24 sorties horaires et les tolérances restent identiques. Deux états acceptés supplémentaires sont exigés et conservés parmi les sorties détaillées, soit 26 états retenus.

Le paramètre `output_times_s` commande la rétention des résultats et ne raccourcit pas un pas. Le [banc de journée](../../../../../../back/crates/gazflow-io/tests/support/day_profile.rs) ajoute aussi les deux instants au calendrier des compositions d'injection avec des tables vides. Dans ce cas sans modification de recette, [next_break](../../../../../../back/crates/gazflow-core/src/transient/schedule.rs) fixe la fin d'intervalle et `jumps_at` ignore les tables vides. Le [contrôleur](../../../../../../back/crates/gazflow-core/src/transient/step_control.rs) conserve les compositions de base et ses règles de choix et de refus de pas. La construction ne subdivise aucune rampe hydraulique et ne réévalue pas ses valeurs aux bornes. Le test du calendrier compare la structure sérialisée avec le calendrier original après retrait des deux seules tables vides. Aucun état de solution n'est interpolé.

Cet ajout contraint le calendrier de calcul. Il ne reproduit pas les tentatives rejetées à 256 et peut donc modifier les états, y compris les derniers chiffres des résidus. Toute différence d'une observation commune refuse la comparaison. Les compteurs de calcul, les ressources et les états ultérieurs peuvent aussi différer de C05R.

## Verdict et rejeu

Le [lecteur](audit_split.py) exige les trois journaux historiques d'origine et le nouveau journal C05S dans quatre dossiers voisins. Chaque dossier contient `proof.log` et le code du processus dans `status`. Les empreintes des fichiers XML, des protocoles et des journaux de référence sont contrôlées. La première réserve doit reproduire son refus au pas 323. Le témoin à 256 doit conserver son refus matériel et le brut sa journée complète.

Les pas 323 et 324 doivent être acceptés, détaillés et datés exactement de 81 150 et 81 225 s. Le lecteur réutilise tous les contrôles de C05R, notamment l'égalité exacte des champs communs des 324 pas sauf durée et mémoire, les bilans hydraulique, massique et des 21 emplacements de constituants, les inventaires et la capacité effectivement utilisée sur `pipe_1213` après 81 225 s. Les 24 heures sont confrontées au brut sans interpolation. L'égalité des observations enregistrées ne prouve pas l'égalité des champs complets.

Depuis le conteneur backend, exécuter d'abord les deux tests courts, puis la mesure séparée selon les [ressources C05](../README.md#reproduction). Conserver le journal et le code de cette dernière dans le nouveau dossier `split`.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_4197_reserve -- --test-threads=1
cargo test --locked --release -p gazflow-io --test transient_day_4197_reserve gaslib4197_split_outputs -- --ignored --exact --nocapture
```

Depuis la racine du dépôt, définir `DAT` sur le corpus et `RESULTS` sur le dossier contenant `raw`, `reduced`, `reserve` et `split`.

```sh
a=docs/science/validation/transient/c05/reserve
python3 -B -m unittest discover -s "$a"
python3 -B "$a/audit_split.py" "$DAT" "$RESULTS"
```

Le code 0 atteste uniquement `split_pass`. Le code 1 signale un refus ou une preuve incomplète. Aucun résultat de C05S ne valide rétroactivement C05R ou la politique à 256. Le verdict sur les pressions reste indépendant et toute violation observée écarte la faisabilité en pression.
