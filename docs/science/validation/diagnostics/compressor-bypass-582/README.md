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

## Étude stationnaire v2 à commandes fixées

Le [rapport v2](v2-fixed-commands.json) porte sur les 582 nœuds, les 609 branches et les débits de `nomination_mild_618` à l'échelle 1. La source 14 fixe la pression à sa borne supérieure de 86,01325 bar absolus. Sa nomination de 0 kg/s est conservée pour comparaison et son débit d'ancrage est libre. L'étude déclare le mélange Gaz H, GERG-2008 à 288,15 K et la masse volumique normale de la source 14 (0,82 kg/m³) pour les terminaux sans donnée propre. La probabilité du scénario est une métadonnée statistique. Elle ne pondère aucun débit.

Les cinq stations reçoivent une consigne de refoulement de 55 bar absolus. Les stations 1 à 4 utilisent `config_1`, la station 5 utilise `config_2`. Les détendeurs disposant d'un by-pass déclaré sont placés en by-pass, les autres en service à 35 bar absolus. Les commandes choisies ici ne constituent pas une recherche de faisabilité de la nomination.

| Variante | Statut | Diagnostic |
|---|---|---|
| Chemins externes ouverts | `ill_posed` | Les deux ports de la station 1 appartiennent au même groupe de pression contracté. |
| Même étude, détendeur 1 fermé | `ill_posed` | Même conflit à la station 1. |
| Détendeur 1 et cinq vannes externes fermés | `not_converged` | Pivot numérique nul. Rang structurel 574/575 dans la Jacobienne du mode courant, avec bilans et pressions à `innode_10`, `sink_1` et `source_21`. Après la continuation, pire bilan à `innode_10`, −8,388144 kg/s. Déséquilibre relatif 1 et résidu hydraulique adimensionné maximal 0,88894. |

Le backend faer 0.22.6 signale un pivot exactement nul par un message de panique sur stderr. Le noyau intercepte cet arrêt de la factorisation et renvoie le diagnostic. Ce rang est celui d'un mode courant et ne tranche pas la faisabilité de la nomination. Aucun point de fonctionnement ni limite active n'est certifié dans ces trois essais. Pour reproduire le relevé, monter les fichiers GasLib-582 et le répertoire `Nominations-582-v2-20211129`, puis exécuter `cargo run --locked -p gazflow-io --example diagnose_gaslib582` dans le conteneur backend. Chaque variante porte ses propres empreintes de conditions.
