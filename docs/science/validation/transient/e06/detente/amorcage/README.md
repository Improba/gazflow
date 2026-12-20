# R21 · Le creux de pression au démarrage de la détente sonique

Pour l’azote HEOS sans frottement à 5,13 MPa, le schéma historique produit à la face de sortie un minimum inférieur d’environ 42 kPa à la pression sonique de la solution exacte. Doubler puis quadrupler le nombre de cellules avance le minimum dans le temps sans réduire son amplitude. L’amorçage par l’onde centrée réduit l’écart à environ 0,36 kPa, mais cette erreur résiduelle varie peu entre 512 et 2 048 cellules. Certains temps de passage à faible baisse de pression se dégradent. L’essai ne justifie donc pas de retenir cet amorçage comme correctif. [Protocole](protocole.md) · [Méthode](methode.md)

Le [complément à durée variable](raffinement-heos.md) teste une amorce
plus longue en nombre de cellules sur les grilles fines. L’erreur maximale
sur les états acceptés diminue. La baisse de 2 bar reste moins bien datée.
La [dérivation analytique du premier pas](ideal.md) explique pourquoi le
départ immédiat peut donner une pression trop basse malgré un bilan exact.

## Minimum de pression à la face sonique

La pression sonique de référence obtenue par quadrature est de 1 397 151,479 Pa en HEOS et de 1 398 757,401 Pa en Peng-Robinson (PR). La référence est constante avant réflexion. Chaque minimum est recherché sur les deux étages de Heun de la trajectoire effectivement calculée. L’amorce prescrit la pression sonique pendant l’intervalle précédant le relais. Les minima observés avec l’amorce se produisent tous après le relais.

| Loi | Cellules | Relais (ms) | Minimum historique (MPa) | Écart à l’exact (kPa) | Date (ms) | Minimum avec amorce (MPa) | Écart à l’exact (kPa) | Date (ms) |
|:---|---:|---:|---:|---:|---:|---:|---:|---:|
| HEOS | 512 | 2,762 | 1,355183 | −41,969 | 0,174 | 1,396784 | −0,368 | 3,032 |
| HEOS | 1 024 | 1,377 | 1,355106 | −42,046 | 0,087 | 1,396790 | −0,362 | 1,512 |
| HEOS | 2 048 | 0,687 | 1,355068 | −42,084 | 0,043 | 1,396793 | −0,359 | 0,755 |
| PR | 1 024 | 1,388 | 1,356938 | −41,819 | 0,087 | 1,398399 | −0,358 | 1,524 |

Sur les trois grilles HEOS, le temps du minimum rapporté au temps de traversée de la première cellule vaut environ 2,02 dans le schéma historique et 35,32 avec l’amorce. Le relais intervient vers 32 dans ces unités. La proximité des trois minima résiduels est compatible avec un relais à résolution fixe dans ces unités. Le déficit diminue strictement de 368 à 362 puis 359 Pa. Il y a donc rapprochement sur ces trois grilles au sens littéral du protocole. Cette faible diminution ne démontre pas une convergence vers zéro. Le contrôle de non-dégradation des temps de passage échoue. À partir du même temps de relais, le déficit maximal du départ historique décroît de 1,372 à 1,303 kPa de la grille grossière à la fine. À partir de 10 ms, il passe de 231 à 22 Pa. Après amorce, les déficits maximaux au-delà de 10 ms sont de 171, 65 et 28 Pa. Sur la grille fine, le déficit à partir de 10 ms augmente donc de 5 Pa environ. [Relevé de la face](resultats.json)

## Erreurs aux temps physiques et passages

La référence résulte d’une quadrature de Simpson de 1/(ρc) en pression avec les propriétés directes de CoolProp. L’inversion du rayon donne le profil autosimilaire. Les états conservatifs sont intégrés dans chaque cellule par quadrature de Gauss-Legendre, avec découpe à la tête de la détente. L’erreur de pression compare les pressions évaluées sur ces moyennes conservatives. Entre les références à 8 192 et 16 384 panneaux en pression, avec respectivement quatre et huit points de Gauss-Legendre, le changement de pression sonique est de 0,004 Pa environ en HEOS et 0,015 Pa en PR. Le plus grand changement des pressions de référence par cellule est inférieur à 0,02 Pa dans les profils comparés. Ces écarts mesurent la sensibilité à la quadrature.

La moyenne spatiale pondère chaque cellule par sa largeur. En HEOS, elle diminue aux quatre dates sur les trois maillages, de même que l’erreur maximale par cellule. Sur 2 048 cellules, l’amorce réduit également l’écart absolu à la face aux quatre dates indiquées. Sur 1 024 cellules, il augmente à 10, 50 et 171 ms en HEOS, et à 10 et 100 ms en PR. La face et le profil évoluent donc différemment après le relais. [Profils](resultats.json)

| Date cible (ms) | Erreur moyenne historique → amorce (Pa) | Erreur maximale historique → amorce (Pa) | Écart signé à la face historique → amorce (Pa) |
|---:|---:|---:|---:|
| 10 | 377,8 → 177,0 | 59 637 → 42 291 | −21,4 → +8,6 |
| 50 | 378,0 → 227,0 | 25 862 → 22 335 | −2,5 → +1,7 |
| 100 | 380,7 → 257,4 | 19 086 → 17 368 | +2,5 → −2,0 |
| 171 | 397,3 → 287,1 | 15 465 → 14 491 | −0,4 → −0,3 |

À 2 048 cellules, l’erreur absolue moyenne des temps de passage mesurés depuis l’ouverture, comparés à la solution exacte aux capteurs aval, passe de 21,33 à 31,15 µs pour 2 bar et de 12,44 à 14,40 µs pour 5 bar. Elle tombe respectivement à 1,94, 0,016 et 0,017 µs pour 10, 15 et 20 bar, contre 3,16, 1,84 et 8,56 µs. Les 46 passages communs par comparaison restent identiques en effectif et aucune censure ne change entre les deux trajectoires. Sur 1 024 cellules, les erreurs moyennes des baisses de 2, 5 et 10 bar augmentent avec l’amorce pour les deux lois. À 512 cellules en HEOS, l’erreur moyenne à 2 bar diminue légèrement et l’erreur maximale à ce seuil augmente de 199 à 309 µs. Ces délais excluent PT201. Ils décrivent la comparaison numérique avec la solution exacte et partent d’une ouverture instantanée commune. [Résultats des passages](resultats.json)

## Bilans sur la durée totale

Les neuf trajectoires ferment leurs bilans de masse, de quantité de mouvement et d’énergie. Les résidus absolus restent sous 1,7 × 10⁻¹³ kg, 3,4 × 10⁻¹² N·s et 3,7 × 10⁻⁸ J. L’amorce comprend l’intégrale des flux de frontière pendant sa durée. Les cinq départs uniformes reproduisent les pas, minima et bilans archivés. Le contrôle HEOS avec Darcy 0,010 conserve le départ historique, avec un minimum de 0,925 MPa à la fin de la fenêtre. L’amorçage par similitude est refusé avec frottement. [Archive historique](../paroi_reelle/resultats.json)

Sur la grille fine HEOS sans frottement, les erreurs absolues sur les intégrales des frontières diminuent toutes avec l’amorce, de 0,0834 à 0,0058 g pour la masse, de 0,0228 à 0,0016 N·s pour la quantité de mouvement et de 2,972 à 0,271 J pour l’énergie. La fermeture discrète et la comparaison à la référence peuvent être vérifiées séparément à partir des contributions signées. [Bilans](resultats.json)

## Périmètre et rejeu

Le banc teste l’effet d’une ouverture mathématique instantanée sans frottement. La durée du relais découle du maillage et ne représente pas une durée d’ouverture mesurée. La comparaison porte sur la pression initiale de 5,13 MPa absolus. La dynamique du disque, le jet, les efforts de paroi et la réponse réelle des sondes restent hors de ce calcul. Le refus E06 reste en vigueur. [Périmètre E06](../../README.md) · [Témoin en gaz parfait](ideal.md) · [Raffinement en gaz parfait](raffinement-ideal.md)

Depuis ce dossier, utiliser Python 3.12, CoolProp 8.1.0, NumPy 2.4.3 et un compilateur C++17. La première commande de test contrôle le banc d’amorçage et le témoin analytique. La deuxième rejoue les dix tests du banc de gaz réel avec frottement. Le script de campagne donne le rapport JSON sur la sortie standard. Il utilise deux fils d’exécution au plus. Les derniers chiffres peuvent dépendre de la plateforme.

```sh
export OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 MKL_NUM_THREADS=1
python3 -B -m unittest -v test_amorce.py test_initial.py
(cd ../paroi_reelle && python3 -B -m unittest -v test_reel.py)
python3 -B campagne.py > resultat-rejoue.json
cmp resultats.json resultat-rejoue.json
```
