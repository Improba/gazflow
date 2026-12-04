# GasLib-40 passif avec pandapipes

Le calcul de référence garde les retraits de `nomination_1`. Les trois sources imposent leur borne de pression absolue publiée, 81,01325 bar, et pandapipes calcule leurs injections. Les six stations déclarent un bypass interne et sont modélisées sans hausse de pression. Le convertisseur remplace chaque station par la pression oracle en aval et un retrait oracle en amont en tenant compte du signe et des conditions déjà imposées. [Fichiers publics GasLib](https://gaslib.zib.de/testData.html) · [Méthode et régénération](../../../../../back/oracles/pandapipes/README.md)

| Station retirée | Retrait de coupe amont (kg/s) | Pression imposée en aval (bar abs.) |
| --- | ---: | ---: |
| `compressorStation_1` | 46,77020 | 76,75471 |
| `compressorStation_2` | 16,35417 | 78,58817 |
| `compressorStation_3` | 65,04250 | 79,90056 |
| `compressorStation_4` | 161,24936 | 81,01325 |
| `compressorStation_5` | 150,49355 | 81,01325 |
| `compressorStation_6` | 129,81959 | 80,51594 |

Les coupes 4 et 5 laissent leurs sources amont isolées, avec la pression source déjà prescrite. La coupe 1 remplace également le retrait initial à `sink_25` par une pression. [`reduction.json`](reduction.json) conserve les débits de contrôle, dont les retraits de coupe aux deux sources. Le modèle réduit conserve 40 nœuds et 39 conduites. Les 79 comparaisons passent, avec des écarts absolus maximaux de 0,009962 Pa et `3,27e-13 kg/s`.

La pression aval du bypass idéal peut dépasser le plafond déclaré pour les stations en compression. Ici les six valeurs aval dépassent le champ `pressureOutMax` de 71,01325 bar et restent dans les bornes nodales. La comparaison porte sur les composantes passives après retrait de ces stations. [Pfetsch et al., §2.3 sur les modes des stations](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=6)

Le candidat à `source_1` seule à 65 bar absolus, en conservant les injections nominées ailleurs, échoue avec le rapport 1,03 et en bypass. En bypass à 65 bar, l'itération 100 a encore un résidu de 1,029 et des pressions d'itéré négatives à `sink_12`, `sink_21` et `sink_24`. Le candidat en bypass à 75 bar reste non résolu. À 81,01325 bar, ce candidat converge mais excède la borne publiée à quatre nœuds, dont `source_2` à 81,74461 bar. Reproduire ces trois configurations en ajoutant respectivement `--diagnostic-source-pressure-pa 6500000`, `7500000` ou `8101325` à la commande de conversion pour la taille `40`. Ajouter `--diagnostic-compressor-ratio 1.03` pour le premier essai hors bypass. Les tolérances restent identiques. Le cas retenu change les conditions aux trois sources et conserve les retraits de la nomination.
