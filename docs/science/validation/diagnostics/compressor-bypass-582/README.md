# GasLib-582, hypothèse A-H1

Au commit audité `45037d4`, le graphe GasLib-582 possède un chemin constitué uniquement de vannes et de raccords courts entre les ports de quatre de ses cinq stations. Les chemins retenus et les débits signés sont dans le [relevé des deux calculs](raw-comparison.json). Les chemins sont recherchés dans le graphe non orienté des seules vannes ouvertes et conduites courtes. Fermer les cinq vannes 1, 9, 10, 20 et 25 coupe tous ces chemins en conservant les stations et les conduites du réseau.

Le script historique `scripts/bench-gaslib-582.sh nominal` est rejoué en mode mesure et préréglage robuste avec `nomination_mild_618.scn`. Le [patch d'instrumentation](historical-probe.patch) exporte le dernier itéré et permet d'appliquer les cinq fermetures. Les débits ci-dessous sont ceux de l'itéré du solveur avant remplacement éventuel du débit utilisé dans les cartes. L'unité historique est le volume normal par seconde.

| Station | By-pass externes ouverts, Nm³/s | Cinq vannes fermées, Nm³/s |
|---|---:|---:|
| 1 | 18 869,20 | −21 053,64 |
| 2 | 18 236,78 | 20 303,55 |
| 3 | 17 856,73 | 19 037,38 |
| 4 | 8 842,29 | 0,032 |
| 5 | 259,67 | 259,61 |

Les deux calculs atteignent l'échelle de demande 1, avec un déséquilibre maximal à `sink_88` de 7,17939 et 7,17933 Nm³/s, pour une tolérance de 0,003. La grande circulation disparaît dans la quatrième station. Les trois premières conservent des débits de l'ordre de 10⁴ Nm³/s après fermeture des liaisons passives directes. Les états partiels confirment l'ordre de grandeur observé et la présence des chemins. Le test de fermeture n'établit pas le lien causal proposé entre ces chemins et le plancher historique de 2,045 Nm³/s du réglage v17. Les deux itérés restent non convergés et ne démontrent aucune impossibilité physique de la nomination.

Le même relevé distingue le débit brut de station et l'entrée utilisée pour sa carte. Avec les by-pass ouverts, la station 1 porte 18 869,20 Nm³/s dans l'itéré. La carte reçoit 90,13 Nm³/s. Le résultat est conservé comme témoin d'A-M17.

## Reproduction

Dans une copie de `45037d4`, appliquer le patch, préparer le corpus GasLib-582 avec la nomination indiquée et monter un répertoire inscriptible sur `/evidence` dans le conteneur de calcul. Fixer `GAZFLOW_582_BENCH_OUT=/evidence/report.json`. Exécuter le bench nominal une première fois puis dans un second répertoire de résultats avec `AUDIT_EXTERNAL_BYPASSES=closed`. Le patch enregistre les attributs des branches, leurs pressions et leurs débits bruts dans `/evidence/iterate.json`. Les deux comparaisons utilisent la même compilation release.
