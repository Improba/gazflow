# GazFlow v2 en compression sur les réseaux complets

Les études de service utilisent les réseaux et équipements publics .net/.cs complets et consignent séparément leurs conditions aux limites. Le gaz idéal synthétique utilise la densité normale publiée de 0,785 kg/m³ à 273,15 K et 101 325 Pa, une température de ligne et d’ambiance de 288,15 K et un rapport des capacités thermiques de 1,3. L’étude déclare un PCI massique de 50 MJ/kg pour les entraînements à gaz. Le solveur démarre à froid. Les contrôles portent sur les bornes du réseau, les marges des machines, la commande active et le bilan de masse après consommation de carburant. [Archives publiques GasLib](https://gaslib.zib.de/testData.html) · [Conventions](../../model/00-conventions.md)

## GasLib-11

On conserve les 11 nœuds, huit conduites, deux stations et la vanne `V01_N01_N03`, qui reste ouverte. À partir de points admissibles des deux cartes et des lois de conduite de Weymouth, on choisit les cinq débits terminaux du fichier de conditions, puis on les arrondit au millième de kg/s. L’entrée `entry01` fournit le débit complémentaire calculé à la pression imposée de 6 MPa. Les deux stations utilisent la configuration `1` et leurs vitesses sont imposées à 4 100 et 5 500 tr/min. Les conditions sont une étude synthétique dérivée du réseau public. Le scénario distribué `GasLib_11_scenario`, testé à 5 MPa sur `entry01` et rapport 1,15 pour les deux stations, ferme les équations mais les deux marges de pompage sont négatives, à −38 307 et −30 701 J/kg.

| Station | Aspiration, Pa abs. | Refoulement, Pa abs. | Débit entrant, kg/s | Puissance à l’arbre, W | Combustible, kg/s | Marge au pompage, J/kg |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `CS01_entry03_N01` | 5 700 000,80 | 6 673 847,34 | 113,025191 | 3 018 988 | 0,250949 | +2 782,40 |
| `CS02_N04_N05` | 4 099 981,40 | 5 638 336,17 | 105,387242 | 5 784 840 | 0,389242 | +1 602,56 |

Le pire résidu brut est −27 804,13 Pa² sur la quantité de mouvement de `pipe07_N05_exit02[1]`, soit 7,723e-10 adimensionné après huit itérations. Le bilan massique relatif est de 2,743e-14. Les deux prises de carburant distinctes sont les nœuds de refoulement. Le débit positif net des terminaux est de 0,640191392 kg/s et correspond à la consommation totale. [Entrée reproductible GasLib-11](gaslib11-service.json)
