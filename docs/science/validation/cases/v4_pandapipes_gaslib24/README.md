# GasLib-24 passif avec pandapipes

Le calcul de référence conserve les débits de `GasLib_24_scenario` sauf à `entry01`, où la pression est fixée à 40 bar absolus et le débit est calculé. Le modèle complet utilise des compresseurs idéaux à rapport 1,03 et le régulateur `CV01` à pression aval de 35 bar absolus. Le datum commun de 200 m est ramené à zéro pour les deux solveurs. [Fichiers publics GasLib](https://gaslib.zib.de/testData.html) · [Méthode et régénération](../../../../../back/oracles/pandapipes/README.md)

| Organe retiré | Retrait ajouté en amont (kg/s) | Pression imposée en aval (bar abs.) |
| --- | ---: | ---: |
| `CS1` | 118,69287 | 41,02259 |
| `CS2` | 75,08176 | 37,99452 |
| `CS3` | 53,27621 | 38,23064 |
| `CV01` | 21,80556 | 35,00000 |

Le modèle réduit conserve 24 nœuds, 19 conduites, le raccord sans perte `Conn01` et la résistance `re01` avec `ζ = 5,40999984741211` et `D = 0,9 m`. Les valeurs de coupe de pleine précision sont dans [`reduction.json`](reduction.json). GazFlow et pandapipes satisfont les 45 comparaisons, avec des écarts absolus maximaux de 0,039073 Pa et `1,57e-13 kg/s`.
