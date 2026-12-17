# R04 · Vérifier les lois d’entraînement après import XML

Le [test de lecture](../../../../back/crates/gazflow-io/tests/drive_catalog_r04.rs) complète les [tests du cœur](../../../../back/crates/gazflow-core/tests/station_drive_l5b.rs). Il vérifie les [empreintes du corpus](../../../testing/references/gaslib-import.sha256), charge les fichiers `.cs` avec `gaslib::load_compressor_catalog`, suit le lien du compresseur vers l’entraînement, puis transmet cet entraînement à `DriveLaw::from_gaslib`. Il ne recopie aucun polynôme de référence pour les machines mesurées.

## Contrôles fixés avant essai

| Catalogue et entraînement | Plafond mécanique | Entrée chimique |
|---|---|---|
| GasLib-4197, station 8, `drive_1`, turbine | 16 mesures, écart strictement inférieur à 1 kW | 5 couples, dont 10 500 kW à l’arbre pour 46 215 kW de combustible |
| GasLib-582, station 5, `drive_2`, moteur à gaz | 3 mesures, écart strictement inférieur à 10⁻⁶ kW | 3 couples avec terme quadratique non nul, dont 7 000 kW à l’arbre pour 20 621 kW de combustible |

Des points témoins exprimés directement en unités SI contrôlent les conversions des mesures. Le test exige pour chaque couple un écart inférieur à 10⁻⁴ W sur la puissance chimique et à 10⁻¹² kg/s sur le débit de combustible. Ce dernier contrôle divise la puissance publiée par le PCI calculé avec les conventions du cœur. Le débit ainsi obtenu ne constitue pas une mesure indépendante. Les couples de consommation ne précisent aucune vitesse. L’évaluation reprend les conditions des témoins du cœur, à 4 778 tr/min et −5 °C pour la turbine, à 330 tr/min pour le moteur. La marge de puissance doit être positive aux deux points témoins du tableau.

Sur GasLib-135, les 29 turbines doivent conserver le triplet de consommation `(0,01, 0, 0)` et l’absence de mesures de combustible. Selon la [convention de calcul](../../model/04a-drives.md), le premier terme est en kW et les deux termes dépendant de la puissance sont nuls. À 5 300 tr/min et 15 °C, la station 2 doit disposer de plus de 1 MW mécanique. Le contrôle exige une puissance d’entrée de 10 W pour 10 W à l’arbre et le refus explicite `InputBelowShaftPower` pour 1 MW demandé. Le PCI déclaré de 50 MJ/kg ne change pas cette comparaison de puissances.

## Relecture et portée

Dans le conteneur de calcul du dépôt, depuis `/app/back`, avec les trois catalogues et le manifeste montés en lecture seule, lancer les tests suivants.

```sh
cargo test --locked --offline -p gazflow-core --test station_drive_l5b -- --test-threads=1
cargo test --locked --offline -p gazflow-io --test drive_catalog_r04 -- --test-threads=1
```

Si le cœur seul passe et que les deux jeux mesurés échouent à l’import ou à l’évaluation, examiner d’abord l’identité des fichiers, le rattachement de la machine, les unités et l’ordre des coefficients. Examiner de même tout écart limité à un seul jeu. Si les trois contrôles réussissent, conserver le refus du témoin public de compression sur le 135. Seule une convention documentée pour cet équipement, une correction traçable du catalogue ou une courbe de consommation justifiée sur sa plage utile permettrait de réexaminer ce refus. Le test ne valide aucune journée transitoire et ne remplace aucune courbe.

Sources locales issues de [GasLib](https://gaslib.zib.de/), sous [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). Voir les [références des lois et jeux de données](../../model/04a-drives.md#points-de-contrôle).
