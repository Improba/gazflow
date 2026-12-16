# H₂-SimNet, évaluation sur deux capteurs masqués

Le [protocole gelé](README.md) et les [empreintes](seal.json) précèdent l’ouverture des valeurs propres. La régression statistique par canal est distincte de l’[estimateur hydraulique sur conduite](../../../../testing/estimation-d02-results.md). Elle exploite quatorze autres capteurs au même instant. On évalue la reconstruction du présent sur le scénario simulé `down`. La référence conserve la mesure bruitée à 3 999 s jusqu’à la fin du test.

| Canal | Effectif | MAE | MAE de la référence | Couverture | Verdict |
|---|---:|---:|---:|---:|---|
| PS2 | 15 000 | 107 649,84 Pa | 39 736,07 Pa | 0 % | Échec des deux critères |
| MFS4 | 15 000 | 0,55868 kg/s | 0,82408 kg/s | 82,01 % | Couverture inférieure à 90 % |

Le [rapport numérique](verdict.json) distingue les 2 979 instants marqués en extrapolation des 12 021 autres. Pour PS2, l’intervalle manque toutes les pressions, même sur ce second groupe. Pour MFS4, il couvre toutes les valeurs du second groupe et seulement 9,40 % du premier. Les deux canaux échouent aux critères conjoints. Conserver cette période pour la non-régression. Toute nouvelle tentative de validation nécessite un jeu indépendant réservé à l’avance.

## Reproduction du verdict

Suivre la [conversion D01](../h2-simnet/README.md) pour créer `$out/down`. Distinguer les entrées visibles du calcul et la référence accessible à l’évaluateur. Les scripts emploient uniquement la bibliothèque standard de Python. La vérification réclame les empreintes exactes du code, des entrées, du modèle et des prédictions avant de contrôler la vérité réservée et les scores.

```sh
case_dir=docs/science/validation/series/h2-simnet-d02
python3 -B "$case_dir/predict.py" "$out/down/calibration.json" "$out/down/observations.json" "$out/predictions"
python3 -B "$case_dir/verify.py" "$out/down" "$out/predictions"
```

Deux exécutions ont reproduit les prédictions à l’octet près et les deux verdicts d’échec.
