# GazFlow v2 en compression sur les réseaux complets

Les études de service utilisent les réseaux et équipements publics .net/.cs complets et consignent séparément leurs conditions aux limites. Le gaz idéal synthétique utilise la densité normale publiée de 0,785 kg/m³ à 273,15 K et 101 325 Pa, une température de ligne et d’ambiance de 288,15 K et un rapport des capacités thermiques de 1,3. L’étude déclare un PCI massique de 50 MJ/kg pour les entraînements à gaz. Le solveur démarre à froid. Les contrôles portent sur les bornes du réseau, les marges des machines, la commande active et le bilan de masse après consommation de carburant. [Archives publiques GasLib](https://gaslib.zib.de/testData.html) · [Conventions](../../model/00-conventions.md)

## GasLib-11

On conserve les 11 nœuds, huit conduites, deux stations et la vanne `V01_N01_N03`, qui reste ouverte. À partir de points admissibles des deux cartes et des lois de conduite de Weymouth, on choisit les cinq débits terminaux du fichier de conditions, puis on les arrondit au millième de kg/s. L’entrée `entry01` fournit le débit complémentaire calculé à la pression imposée de 6 MPa. Les deux stations utilisent la configuration `1` et leurs vitesses sont imposées à 4 100 et 5 500 tr/min. Les conditions sont une étude synthétique dérivée du réseau public. Le scénario distribué `GasLib_11_scenario`, testé à 5 MPa sur `entry01` et rapport 1,15 pour les deux stations, ferme les équations mais les deux marges de pompage sont négatives, à −38 307 et −30 701 J/kg.

| Station | Aspiration, Pa abs. | Refoulement, Pa abs. | Débit entrant, kg/s | Puissance à l’arbre, W | Combustible, kg/s | Marge au pompage, J/kg |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `CS01_entry03_N01` | 5 700 000,80 | 6 673 847,34 | 113,025191 | 3 018 988 | 0,250949 | +2 782,40 |
| `CS02_N04_N05` | 4 099 981,40 | 5 638 336,17 | 105,387242 | 5 784 840 | 0,389242 | +1 602,56 |

Le pire résidu brut est −27 804,13 Pa² sur la quantité de mouvement de `pipe07_N05_exit02[1]`, soit 7,723e-10 adimensionné après huit itérations. Le bilan massique relatif est de 2,743e-14. Les deux prises de carburant distinctes sont les nœuds de refoulement. Le débit positif net des terminaux est de 0,640191392 kg/s et correspond à la consommation totale. [Entrée reproductible GasLib-11](gaslib11-service.json)

## GasLib-24

Les 24 nœuds, 19 conduites, trois stations, la résistance, le raccord et le régulateur restent dans le réseau. On impose 4 550 000 Pa à `entry01` et on augmente de 21 % les retraits publiés de `exit03` et `exit04`. Les autres débits terminaux nominés restent inchangés à l’exception de l’injection d’`entry01`, calculée. Les commandes de CS1 et CS2 utilisent la configuration `1`. CS1 demande 7 050 tr/min sur Comp11 et fixe Comp13 à 7 050 tr/min pour déterminer la répartition des débits. CS2 demande 3 550 tr/min. CS3 utilise la configuration `4` avec T_CS3_M3 à 3 450 tr/min.

Le régulateur CV01 est réglé à 3 622 000 Pa pour maintenir `exit02` sous sa borne de 35 bar absolus. La prise de perte de charge de référence a le même débit que la nomination de `exit02`, 21,8055556 kg/s. CV01 et L16 constituent l’unique chemin vers ce retrait. Au point calculé, la chute entre les ports de CV01 est de 917 431,16 Pa, sous la borne de 1 MPa, et la pression d’`exit02` vaut 3 494 410,71 Pa. Avec `entry01` à 5 300 000 Pa et CV01 à 3 550 000 Pa, un candidat à 1,32 fois les retraits de `exit03` et `exit04` fermait les équations des stations et mettait CV01 hors limite, avec une chute de 1 918 293 Pa. Les deux seuils publiés sont contrôlés au rejeu.

| Station | Aspiration, Pa abs. | Refoulement, Pa abs. | Débit entrant, kg/s | Puissance à l’arbre totale, W | Combustible, kg/s | Équation active |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `CS1` | 4 526 788,15 | 4 858 790,54 | 130,469767 | 1 991 374 | 0,263960 | Étouffement de Comp13 |
| `CS2` | 4 428 814,20 | 4 625 543,49 | 86,594695 | 1 250 229 | 0,162511 | Consigne de vitesse |
| `CS3` | 4 528 777,18 | 4 856 235,26 | 64,626628 | 996 741 | 0,162420 | Consigne de vitesse |

Comp11 s’établit à 6 636,34 tr/min quand Comp13 atteint sa marge d’étouffement nulle. Le pire résidu brut est +0,01135 Pa² sur `L14[1]`, soit 5,484e-16 adimensionné après huit itérations. Le bilan massique relatif est de 1,010e-16. Les terminaux fournissent un débit net de 0,588891441 kg/s, égal à la consommation totale. [Entrée reproductible GasLib-24](gaslib24-service.json)

```bash
docker compose run --rm --no-deps back cargo test --locked -p gazflow-io \
  --test l5c_gaslib_service -- --nocapture
```
