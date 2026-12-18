# R08 · Reprendre les commandes de C avec l’état hydraulique de B

**Le témoin C reste refusé.** Le test Rust s’est terminé normalement avec un refus explicite du solveur. Le [lecteur groupé](group.py) rend le code 2 et `group_effect=false`. L’empreinte SHA-256 du journal est `86277c8b7a8c061ecf9691f5bdd663d5ebc43b1a40ce711cd799891e4a5d3dc1`.

## Ce que le refus identifie

- **Structure.** La seule liaison de `sink_178` est `controlValve_28`, de `sink_112` vers `sink_178`, sans dérivation. La nomination exige 855,740463203 m³ normaux/h. Aucun des quatre appareils commandés dans C n’est sur ce départ. Le [solveur](../../back/crates/gazflow-core/src/steady/mod.rs) a franchi la construction structurelle puis échoué pendant la résolution de Newton. La nomination positive à livrer exclut ici une zone flottante à débit nul.
- **État atteint.** Le [diagnostic](../../back/crates/gazflow-core/src/steady/isolation.rs) réexamine les dépendances en pression sur l’itération en échec. La [connexion active](../../back/crates/gazflow-core/src/assembly/system.rs) ne relie alors plus la sortie à la référence et ne fixe pas sa pression. Ce diagnostic remplace le motif et le bilan de l’échec initial de Newton. Le journal ne donne ni l’itération fautive, ni ses pressions ou débits, ni la première cause de stagnation. Il ne prouve aucune impossibilité structurelle.
- **Limites.** En A et B, le débit est direct, 0,197610 kg/s. Les pressions amont et aval sont de 9 717 895,78 et 9 567 895,78 Pa absolus. La différence vaut exactement les deux pertes de 75 000 Pa. Le débit est entre 0 et 15 000 000 m³ normaux/h, la bride amont dépasse son minimum de 1 101 325 Pa et le différentiel interne vaut 0 dans la plage de 0 à 12 MPa. L’aval excède le plafond technique de 2 101 325 Pa de 7 466 570,78 Pa et le plafond nodal de 4 701 325 Pa de 4 866 570,78 Pa. Le mode publié est `outside_technical_limits`. Ces bornes techniques ne pilotent pas la [loi de commande](../../back/crates/gazflow-core/src/elements/regulator.rs). Elles sont déjà enfreintes sur deux états qui convergent.

Sans consigne ni borne active de débit sur cet appareil, la branche du minimum compare le débit normalisé à l’écart de pression normalisé, aval moins amont plus les deux pertes. Quand le débit normalisé est strictement inférieur à cet écart, l’équation locale sélectionne le débit et perd sa dépendance en pression. Ce mécanisme est compatible avec le diagnostic. Un débit nul à l’itération en échec ne s’en déduit pas.

## Essai additionnel D

Le [test](../../back/crates/gazflow-io/tests/r08_4197_restart.rs) propose au solveur les 4 197 pressions nodales, 4 466 débits et 755 pressions intérieures de B, relus dans le journal A/B archivé. L’empreinte des commandes reste celle de C, `59ab1729896164e4c7273a02569ab8305f6dae8822568d990b7060fe124b0001`. Les débits imposés, les commandes, les tolérances, la référence et les limites restent inchangés. La qualité est recalculée. La [stratégie de Newton](../../back/crates/gazflow-core/src/steady/newton.rs) peut essayer le pseudo-temps puis revenir à une initialisation froide. L’essai discrimine le parcours de résolution avec ou sans amorce disponible. Il n’isole pas la première itération ni un effet exclusif de la pression initiale.

Un succès de D montrerait qu’une solution numérique existe pour ces commandes malgré le refus de C. Le lecteur impose les critères de [l’essai groupé](group.md), contrôle aussi le service et la perte d’ouverture sur le départ 28 et publie séparément ses marges. Un dépassement de pression existant demeure un échec de faisabilité. Un nouvel échec de résolution laisserait le diagnostic ouvert. Arrêt après ce seul essai.

## Exécution

Monter le journal A/B d’origine en lecture seule sous `/evidence/r08.log`. Utiliser les témoins historiques `AB`, `C/c.log` et `C/c.status`, le corpus externe `DAT` et un dossier neuf `OUT` hors dépôt.

```sh
a=scripts/r08-4197
python3 -B "$a/test_restart.py" "$DAT" "$AB" "$C/c.log"
rc=0
docker compose run --rm --no-deps -T -v "$AB:/evidence/r08.log:ro" back \
  cargo test --locked --release -p gazflow-io --test r08_4197_restart d_from_b \
  -- --ignored --exact --nocapture > "$OUT/d.log" 2>&1 || rc=$?
printf '%s\n' "$rc" > "$OUT/d.status"
python3 -B "$a/restart.py" "$DAT" "$AB" "$C/c.log" "$C/c.status" \
  "$OUT/d.log" "$OUT/d.status" > "$OUT/restart.json"
```

Sans les deux fichiers de D, le lecteur vérifie seulement les témoins. Avec eux, le code 0 exige `restart_effect=true`, le code 2 signifie refus ou effet non démontré et le code 1 preuve invalide. Les deux verdicts restent séparés. Données et attribution dans la [fiche A/B](README.md).

L’[essai de trois commandes isolées](isolated.md) conserve les deux refus de C et D et repart de la seule commande validée de B.
