# F1 · Limite de puissance de la compression active sur GasLib-135

**Les 29 stations du catalogue de novembre 2021 exigent chacune plus de 88 072 W à l'arbre pour tout point actif admissible sous les hypothèses du banc B14.** Leur loi de consommation fournit 10 W. Cette contradiction est indépendante du choix des consignes, du profil de nomination et de la méthode de recherche. Elle concerne la compression active du modèle. La dérivation, l'arrêt et l'exploitation réelle sont hors du champ de cette conclusion.

## Vérification de l'interprétation

Les trois coefficients de consommation valent 0,01, 0 et 0 pour chaque turbine, sans mesure de combustible jointe. Le [schéma GasLib, driveType, lignes 416 à 434](https://gaslib.zib.de/schema/CompressorStations.xsd) spécifie un polynôme d'ordre croissant dont l'entrée et la sortie sont en kW. La conversion de sa constante donne 10 W. Une erreur sur les unités de l'abscisse n'aurait aucun effet sur les deux termes nuls. La puissance maximale disponible à l'arbre suit une autre loi. Le [témoin R04](../../stations/entrainements-r04.md) contrôle déjà les unités après import avec des couples mesurés sur d'autres machines.

Une ambiguïté subsiste dans le [schéma, lignes 230 à 233](https://gaslib.zib.de/schema/CompressorStations.xsd). Les commentaires des limites de pompage et d'étouffement évoquent une abscisse en tr/min. [Schmidt et al., §2.2.2, pages 12 et 13](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=12) utilisent le débit volumique à l'aspiration. Le [lecteur](power135.py) confronte ces deux lectures aux neuf points de pompage et aux neuf points de l'isoligne d'étouffement. Avec le débit, l'erreur maximale sur la hauteur est inférieure à 4 × 10⁻¹⁴ kJ/kg. Avec la vitesse, même la plus petite erreur dépasse 25 841 kJ/kg. Le [choix du moteur](../../../model/turbo-gaslib.md) est donc cohérent avec ces fichiers.

## Preuve continue

Le lecteur vérifie les empreintes des fichiers `.cs` et `.net`, les 29 liaisons entre stations, machines et turbines et l'identité des données utilisées. Chaque station a une machine unique, une perte d'entrée nulle et une pression minimale d'entrée de 3 101 325 Pa absolus. Le [banc B14](../../../../../back/crates/gazflow-io/tests/transient_day_active.rs) emploie le gaz idéal isotherme à 288,15 K avec 0,785 kg/m³ à 101 325 Pa et 273,15 K. L'importeur désactive le recyclage. Ces hypothèses donnent une masse volumique à l'aspiration d'au moins 22,77628 kg/m³.

Soit Q le débit réel à l'aspiration en m³/s, n la vitesse en tr/min et H la hauteur en kJ/kg. Les coefficients publiés donnent H = bn + (g + hn)Q². La hauteur croît avec n. À la vitesse minimale de 3 419 tr/min, la fonction H₀(Q) est décroissante pour Q positif. Les limites S de pompage et C d'étouffement sont affines croissantes. Un point admissible vérifie C(Q) ≤ H ≤ S(Q).

1. Jusqu'à Q = 0,1889 inclus, H₀ dépasse S, ce que suffit à prouver la comparaison à cette extrémité.
2. Entre 0,1889 et 1,8, QH ≥ QH₀. Ce dernier produit est concave, donc son minimum est atteint à l'une des extrémités.
3. À partir de 1,8, QH ≥ QC. Les deux facteurs Q et C sont positifs et croissants sur cette plage.

Les deux coupures servent uniquement à la démonstration. Les comparaisons rationnelles exactes donnent QH ≥ 3,8668301085. Tout rendement admissible η vérifie 0 < η ≤ 1. La puissance mécanique 1 000 ρ QH / η dépasse donc 88 072 W. Pour permettre seulement 10 W, il faudrait déjà ρ ≤ 0,002587 kg/m³. Le calcul n'utilise ni le PCI ni les retraits de la nomination. Il ne repose sur aucun point de départ du solveur.

En contrôle ponctuel, les 72 triplets de débit, hauteur et rendement de la carte commune donnent au même plancher de densité un minimum calculé de 195 812 W à l'arbre. Il s'agit de puissances déduites des coordonnées publiées, sans mesure de puissance ou de combustible sur cette turbine. Les mêmes points sont répétés d'une station à l'autre.

## Rejeu et décision

Depuis la racine du dépôt avec `DAT` désignant le corpus externe, exécuter les deux commandes.

```sh
A=docs/science/validation/transient/b14
python3 -B "$A/test_power135.py"
python3 -B "$A/power135.py" "$DAT"
```

Le code 0 confirme l'exclusion, 2 signifie que la borne ne tranche pas et 1 signale un contrôle impossible ou incohérent. Le lecteur ne lance aucun solveur. Un changement de fichier impose une nouvelle revue des données et des hypothèses.

Conserver le refus du témoin public. Une correction traçable demande une loi documentée de puissance d'entrée pour l'entraînement concerné, avec identité, unités, domaine, points de contrôle et empreinte distincte. Un rendement choisi ou la capacité maximale d'un entraînement ne permettent pas de reconstruire cette loi. Le [cas dérivé](commandes135.md) reste une étude de sensibilité. Aucun changement de seuil n'est proposé.

Données [GasLib-135](https://gaslib.zib.de/download/testData/GasLib-135-v1-20211130.zip), projet BMWi 0328006, © 2013 FAU Erlangen-Nuremberg, HU Berlin, LU Hannover, TU Darmstadt, University Duisburg-Essen, WIAS Berlin, Zuse Institute Berlin. [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). Pfetsch et al. (2012), *Validation of Nominations in Gas Network Optimization: Models, Methods, and Solutions*, ZIB-Report 12-41.
