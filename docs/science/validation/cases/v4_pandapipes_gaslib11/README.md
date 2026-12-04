# GasLib-11 passif avec pandapipes

Le calcul de référence conserve les débits de `GasLib_11_scenario` sauf à `entry01`, où la pression est fixée à 60 bar absolus et le débit est calculé. La vanne `V01_N01_N03` est fixée ouverte. Le modèle complet emploie deux compresseurs idéaux à rapport 1,03. [Fichiers publics GasLib](https://gaslib.zib.de/testData.html) · [Méthode et régénération](../../../../../back/oracles/pandapipes/README.md)

| Station retirée | Retrait ajouté en amont (kg/s) | Pression imposée en aval (bar abs.) |
| --- | ---: | ---: |
| `CS01_entry03_N01` | 34,88889 | 55,95211 |
| `CS02_N04_N05` | 43,61111 | 51,83349 |

Le modèle réduit conserve 11 nœuds, huit conduites et une vanne ouverte. Les valeurs de coupe signées et de pleine précision sont dans [`reduction.json`](reduction.json). GazFlow et pandapipes satisfont les 20 comparaisons, avec des écarts absolus maximaux de 0,000303 Pa et `2,84e-12 kg/s`.
