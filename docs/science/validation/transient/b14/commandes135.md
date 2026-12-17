# B14 · Recherche de commandes sur GasLib-135

## Point de départ et critères

Les trois essais [B14 initiaux](journee.md), nominal, pointe et indisponibilité, échouent à l’initialisation stationnaire sur 135 nœuds. La recherche linéaire ne réduit plus le résidu dans le domaine de pression et la continuation pseudo-transitoire échoue également. Aucun pas de ces journées n’a été accepté. Cet échec ne prouve pas l’impossibilité d’une compression sur ce réseau.

Le banc de recherche conserve le réseau complet, le gaz idéal synthétique, les limites de machine, les profils et les critères de B14. Aucun réglage d’équipement ne provient d’une installation en service. Les 135 nœuds, 141 conduites et 29 stations ainsi que les cartes de compression proviennent de [GasLib](https://gaslib.zib.de/), données publiques des auteurs du projet, sous licence [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). Voir [Pfetsch et al., ZIB Report 12-41, 2012](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf). Les empreintes des fichiers `.net`, `.cs` et `.scn` sont celles de la [comparaison stationnaire](../../stations/v4_gasmodels_gaslib135/case.json).

## Sens du transfert et choix du gaz

Le retrait de la station `compressorStation_2` isole `source_4` et `sink_71`. Le lien de compression est orienté de `sink_71` vers `innode_1`. À l’équilibre, le débit exportable par cette branche est l’injection de `source_4` diminuée du retrait de `sink_71` et du combustible prélevé à ce nœud. Sur la base initiale, avant combustible, le débit vaut `0,4 × (143,916667 − 8,722222) ≈ 54,077778 kg/s`. Ce signe est compatible avec la compression active. Il ne garantit pas la faisabilité du point machine. En transitoire, la variation de stock de la conduite de la branche intervient également.

Le [cas passif indépendant pandapipes](../../cases/v4_pandapipes_gaslib135/README.md) fournit une autre distribution des injections pour les retraits publiés avec les six sources à pression imposée. Sur ce cas, la [coupe signée](../../cases/v4_pandapipes_gaslib135/reduction.json) donne +42,444075 kg/s pour la station 2 et −23,309693 kg/s pour la station 27. Un débit négatif en by-pass reste possible. Conserver une station en compression exige au contraire un débit livré strictement positif, une puissance à l’arbre et un prélèvement de combustible positifs, les marges et le bilan de la machine. Les 28 autres stations restent en by-pass. Les pressions de l’essai passif et ses débits de by-pass ne constituent aucune référence de compression active.

La densité normale de 0,785 kg/m³ à 273,15 K et 101 325 Pa fixe la constante spécifique du gaz idéal. Le rapport des capacités thermiques reste de 1,3. Températures de ligne et ambiante de 288,15 K, PCI de 50 MJ/kg, frottement de Nikuradse. Le gaz, le modèle et les tolérances du moteur restent identiques pour tous les candidats.

## Recherche bornée

Le [module Rust](../../../../../back/crates/gazflow-io/tests/support/active135.rs) définit dix candidats avant calcul. Le tableau `CANDIDATES` donne dans l’ordre le facteur global, la pression absolue en bar à `source_1`, la vitesse en tr/min de `compressor_2` dans `config_1` et la base non multipliée de `source_4` en kg/s. Les identifiants vont de 0 à 9. L’identifiant 10 reproduit les conditions initiales de la première tentative.

Les bases d’injection des sources 2 à 6 sont arrondies à partir du cas passif puis modifiées pour tester la branche de compression. Elles valent respectivement 124, 70, la valeur du candidat, 199 et 299 kg/s. En indisponibilité, la source 2 fournit zéro et la source 5, reliée directement par `pipe_7`, prend une base de 323 kg/s. Le transfert de cette alimentation est une hypothèse synthétique explicite. Le facteur global multiplie ces cinq injections et les retraits de la nomination. La source 1 à pression imposée assure le complément. Les bornes de chaque source restent contrôlées.

Le premier tri stationnaire utilise une maille par conduite et un départ à froid. Pour chaque régime initial, les trois premiers succès à froid confirmés avec des mailles de 2 km au plus suffisent à arrêter les confirmations, en poursuivant le tri grossier. Après un échec au maillage fin, un départ depuis la solution toutes stations en by-pass est essayé à titre diagnostique. Le témoin initial fait systématiquement l’objet des trois essais. Les variantes nominale et de pointe commencent par le même équilibre. La validation journalière exige ensuite les trois intégrations séparées, sur le maillage fin et à froid.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_active active135::search -- --ignored --nocapture --test-threads=1
```

Lancer la commande depuis `/app/back` dans le conteneur de calcul du banc. Chaque ligne `B14-SCREEN` donne la variante, le candidat, le maillage, la présence d’un état de départ et le résultat du contrôle initial. Un succès à ce stade ne qualifie pas les 24 h. Les exigences de la [journée B14](journee.md) restent intégralement applicables.

La règle de sélection, fixée avant les intégrations journalières, retient le premier candidat par identifiant croissant accepté à froid sur les deux maillages en nominal et indisponibilité. Une réussite limitée au départ en by-pass reste un diagnostic. Le [lecteur du tri initial](check_screen135.py) exige aussi la présence des essais originaux. Depuis la racine du dépôt, avec le chemin du journal dans `JOURNAL`, lancer la vérification suivante.

```sh
python3 -B docs/science/validation/transient/b14/check_screen135.py "$JOURNAL"
```

## Première série et seconde hypothèse

Sur les 26 résolutions de la première série, aucun équilibre initial n’a été retenu. Parmi les pires résidus signalés, 19 concernent l’équation de vitesse de la machine, six la commande de la station et un le bilan à `source_4`. Ces diagnostics ne suffisent pas à isoler une cause unique. Les deux départs du témoin initial à mailles fines, à froid et depuis le by-pass, échouent dans les deux variantes. Ce résultat reste enregistré même si une seconde commande réussit.

La seconde série exploite le fait que la station 2 sépare deux composantes. Pour imposer la pression de refoulement, on place la référence de pression du réseau du côté de l’aspiration à `source_4`. Dans le sens opposé, on garde la référence à `source_1` et on impose la consigne d’aspiration. Ces hypothèses évitent de prescrire les deux pressions dans la même composante. Le premier groupe laisse donc varier l’approvisionnement de la branche avec la demande. Les bases d’injection des autres sources sont conservées et celle de `source_1` vaut `863,5 − (323 + 70 + 299 + base_4)` kg/s avant multiplication par le facteur. Les 863,5 kg/s correspondent à la somme des retraits publiés.

Le tableau `PRESSURE_CASES` fixe douze candidats. Chaque ligne cite l’identifiant de la première série dont elle reprend la répartition des soutirages et les injections de base. Les candidats 11 à 16 font varier la pression à `source_4` de 48 à 50 bar absolus et la consigne de refoulement de 61 à 63 bar absolus. Les candidats 17 à 20 gardent `source_1` à pression fixée et visent 46 ou 48 bar absolus à l’aspiration. Les candidats 21 et 22 servent de témoins avec `source_4` à 47 bar absolus et vitesse nominale catalogue de 7 000 tr/min. Dans ce tableau, zéro signale une grandeur non imposée. Aucune pression physique ne prend cette valeur.

Les deux maillages et la règle de sélection à froid restent inchangés. Pour le candidat 11, une vérification à 2 km est systématique, même en cas d’échec du tri. Les commandes de reproduction utilisent le format `B14-PRESSURE` distinct du premier journal.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_active active135::pressure_screen -- --ignored --nocapture --test-threads=1
python3 -B docs/science/validation/transient/b14/check_screen135.py "$JOURNAL_PRESSION" --pressure
```

Le catalogue public `.cs` donne pour `drive_2` un premier coefficient de consommation de 0,01 et deux coefficients nuls. En appliquant la [convention de lecture du moteur](../../../model/04a-drives.md), la puissance chimique nominalement calculée est indépendante de la charge mécanique. Ces coefficients ne permettent aucune interprétation énergétique industrielle. Les contrôles de signe, de bilan et de puissance du banc restent exigés.

Pour contrôler l’ordre de grandeur indépendamment de Newton, le candidat 11 donne à l’instant initial une alimentation nette avant combustible de `0,4 × (100 − 40 × 0,785 / 3,6) = 36,5111 kg/s` vers la station. En négligeant seulement pour cette estimation la chute de pression de la courte conduite d’alimentation, l’aspiration vaut 50 bar absolus et le débit volumique vaut environ 0,9943 m³/s. Pour une pression de refoulement de 61 bar absolus, la hauteur isentropique `γ RT [(61/50)^((γ−1)/γ) − 1] / (γ−1)` vaut environ 27,707 kJ/kg. L’inversion du [polynôme de hauteur](../../../model/turbo-gaslib.md) donne 5 329 tr/min, dans la plage déclarée de 3 419 à 11 999 tr/min. Le calcul du réseau conserve la perte de charge de la conduite, l’alimentation du moteur et toutes les limites de fonctionnement. L’estimation de vitesse n’en remplace aucun contrôle.

## Diagnostic de puissance sur le réseau public

Sur 28 initialisations de la seconde série, 19 s’arrêtent sur une puissance d’entrée inférieure à la puissance demandée à l’arbre. Les neuf autres signalent une stagnation de Newton. Les 28 restent refusées. Sur ces neuf derniers essais, la stagnation ne prouve ni l’impossibilité du point recherché ni un défaut du solveur. Un changement de départ ou de recherche linéaire ne corrige en aucun cas une violation réelle du bilan d’énergie.

Le [calcul des entraînements](../../../../../back/crates/gazflow-core/src/elements/station/drive.rs) applique la loi suivante pour une machine en marche. La vitesse interne en tours par seconde est convertie en tr/min. La température ambiante en kelvins est convertie en degrés Celsius. Ces deux variables interviennent dans la puissance mécanique maximale de la turbine. Séparément, la puissance chimique en watts vaut `1 000 × (b₁ + b₂ P + b₃ P²)` avec `P` en kW mécaniques. Le débit de combustible en kg/s est cette puissance chimique divisée par le PCI en J/kg. Voir également le [modèle des entraînements](../../../model/04a-drives.md) et la [documentation des fichiers de stations GasLib](https://gaslib.zib.de/documentation.html).

Pour les 29 entraînements importés dans cette version du réseau, ces trois coefficients valent `(0,01, 0, 0)`. La puissance chimique calculée vaut donc 10 W pour toute puissance à l’arbre. Au point estimé précédemment, le seul produit hauteur isentropique par débit vaut environ 1,01 MW. Le témoin unitaire `drive_energy_counterexample` vérifie directement à 5 300 tr/min la consommation de 10 W à 10 W mécaniques et les refus à 11 W puis 1 MW mécaniques. Ce seuil est une conséquence de la loi interprétée par GazFlow, distincte de la capacité mécanique maximale de la turbine. Ces essais ne concluent ni à une erreur dans la publication GasLib, ni à une impossible exploitation physique du réseau.

Le témoin public `135-11` reste figé pour les trois études de la seconde matrice. Il prescrit 50 bar absolus à `source_4`, 61 bar absolus au refoulement et 40 % des retraits, avec la compensation d’indisponibilité décrite plus haut. La demande journalière nominale et celle en indisponibilité varient de ±1 %. En pointe, le maximum atteint +3 % à 6 h et le minimum −1 % à 18 h. Le refus attendu concerne l’équilibre avant le premier pas. La première matrice, le témoin public et le profil d’export V2 conservent les 29 lois de consommation importées.

## Copie dérivée pour isoler l’effet de la loi de consommation

On conserve les douze commandes de la seconde série et toutes les tolérances. On remplace dans une copie en mémoire la seule courbe de consommation de `compressorStation_2/drive_2` par `(0, 3, 0)`. Cette hypothèse de rendement constant de 1/3, sans consommation à vide, fournit un cas de test numérique. Elle ne s’appuie sur aucun relevé constructeur. Le débit de combustible attendu à 1 MW mécanique vaut `3 000 000 / 50 000 000 = 0,06 kg/s`. Le test unitaire l’exige, conserve la courbe de puissance maximale, vérifie les 29 courbes avant transformation et exige des empreintes SHA-256 distinctes des deux réseaux convertis en débits massiques. Les fichiers d’origine restent intacts.

Pour reproduire le contrôle unitaire et le troisième tri dans un même journal, lancer le test suivant depuis `/app/back` dans le conteneur de calcul du banc. Le lecteur se lance depuis la racine du dépôt. Le flux `B14-ENERGY` identifie les deux réseaux et chaque ligne `B14-DRIVE` doit identifier la copie dérivée. L’absence de candidat admissible sur les deux maillages donne le code 1. Un journal incohérent donne le code 2.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_active active135::drive -- --include-ignored --nocapture --test-threads=1
python3 -B docs/science/validation/transient/b14/check_screen135.py "$JOURNAL_DERIVE" --drive
```

## Vérification statique indépendante du calcul Rust

Le [calcul Python](estimation135.py) lit les polynômes directement dans le catalogue dont il vérifie l’empreinte. Il reprend les consignes 50 et 61 bar absolus du candidat 11. Pour chaque facteur de retrait, il équilibre toutes les injections avant combustible, suppose le gaz sans variation de stock et néglige la perte de charge de `pipe_125`. La hauteur isentropique est alors constante. La carte de hauteur est affine en vitesse à débit fixé, ce qui donne directement la vitesse puis le rendement et la puissance mécanique. Le débit de combustible calculé pour la loi synthétique est un retrait supplémentaire à `sink_71`. Le solveur complet reste seul chargé de l’équilibre effectif et des contraintes sur tous les pas.

```sh
python3 -B docs/science/validation/transient/b14/estimation135.py back/dat/GasLib-135.cs
```

| Facteur de retrait | Débit livré (kg/s) | Vitesse (tr/min) | Rendement de compression | Arbre demandé (kW) | Capacité à 15 °C (kW) | Entrée chimique publique calculée (W) | Combustible synthétique (kg/s) |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1,00 | 36,511 | 5 329 | 0,8595 | 1 176,98 | 8 660,62 | 10 | 0,07062 |
| 1,01 | 39,930 | 5 471 | 0,8552 | 1 293,61 | 8 845,07 | 10 | 0,07762 |
| 1,03 | 46,768 | 5 789 | 0,8442 | 1 534,91 | 9 244,90 | 10 | 0,09209 |
| 0,99 | 33,092 | 5 199 | 0,8628 | 1 062,73 | 8 488,20 | 10 | 0,06376 |

Ces estimations donnent un contrôle d’ordre de grandeur des puissances et du combustible. Elles ne prédisent ni les extrema transitoires ni le régime hydraulique exact. Elles s’appuient sur les mêmes données publiques et la même hypothèse d’unités que le moteur.

## Preuves et rejeu

Les journaux locaux des deux tris précédents conservent les diagnostics bruts des 26 premières tentatives et des 28 suivantes. On peut les relire avec `check_screen135.py`, une première fois sans option puis avec `--pressure`. Les deux lectures doivent rendre le code 1. Le tri d’un nouveau journal dérivé contrôle en plus le débit de la machine unique, la relation entre débit, hauteur, rendement et puissance à l’arbre, et le débit de combustible calculé à partir du PCI. Les écarts de débit sont limités à 10⁻⁶ kg/s. Pour le calcul de puissance, le contrôle utilise une tolérance relative de 10⁻⁹ ou absolue de 10⁻⁶ W, selon la plus grande.

Toute journée dérivée demande d’abord un équilibre initial admissible à froid sur les deux maillages, pour le même candidat, en nominal et en indisponibilité. Une journée nominale avec son rejeu précède les autres variantes. La copie dérivée reste distincte de la matrice publique, y compris si elle satisfait les critères de la [journée B14](journee.md).

Le [contrôle indépendant des retraits](nomination135.md) rapproche les 7 425 valeurs horaires du fichier de journées des unités et des débits de la nomination XML.
