# Points de fonctionnement et rapport de station dans 45037d4

Le [patch de reproduction](45037d4.patch) ajoute deux tests et une trace en lecture seule. La trace enregistre le taux utilisé pendant le calcul hydraulique, les pressions calculées et le résidu de chaque itération de la boucle externe.

| Témoin | Calcul hydraulique | Valeur publiée |
|---|---|---|
| A-M17, débit brut supérieur à 250 Nm³/s | 300 Nm³/s | 12 Nm³/s, débit estimé à partir de la demande aval |
| A-M18, sortie avec minimum de 65 bar | Taux du réseau à l’itération retenue 1,1718843038210514 | Taux de consigne du réseau initial 1,08 |

A-M17 utilise un état injecté afin d’isoler la fonction de publication. Le [rejeu historique du réseau complet](../compressor-bypass-582/README.md) fournit en plus un exemple calculé du remplacement de débit.

Pour A-M18, le catalogue de la station `CS01_entry03_N01` de GasLib-11 est associé à une petite ligne d’essai. À l’itération zéro, le taux vaut 1,08 et les pressions valent 48,3717382654 et 52,2414731191 bar. À l’itération suivante, le taux vaut 1,1718843038210514 et les pressions valent 48,3717382654 et 56,6860769609 bar. Le rapport reproduit le taux atteint 1,1718842240041838 et le résidu de cette deuxième itération (3,5121537678 × 10⁻⁸). Son champ `ratio_setting` conserve néanmoins 1,08. Le petit écart entre le taux atteint et la consigne effectivement utilisée correspond à deux champs distincts. Avec la commande de décision désactivée sur la ligne de base, le premier essai conservait le taux 1,08 et ne reproduisait pas ce défaut.

Sur une copie de `45037d4`, appliquer le patch, préparer le corpus GasLib-11 et exécuter dans le conteneur backend :

```sh
GAZFLOW_COMPRESSOR_DECISION_VARIABLES=1 GAZFLOW_COMPRESSOR_OUTER_MAX_ITERS=16 \
  cargo test --release --locked --lib audit_l5c_ -- --nocapture
```

En v2, les pressions et débits de port proviennent du même état que le point machine. La consigne demandée et l’équation active possèdent deux champs distincts. Les essais `machine_candidate_enforces_discharge_setpoint_and_both_nodal_balances` et `drive_power_limit_replaces_unreachable_discharge_setpoint` contrôlent ces correspondances et le cas d’une saturation de puissance.
