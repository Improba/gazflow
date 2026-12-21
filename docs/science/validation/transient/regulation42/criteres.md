# R03 et R05, protocole de commande à course finie

Critères écrits le 21 décembre 2026 avant les calculs des deux scénarios.
Ce témoin synthétique prolonge le [banc sans frottement](../manoeuvres40/README.md).
Il n'en modifie ni les données ni les décisions.

## Données et commandes

Conduite horizontale de 1 600 m, section A = 0,25 m², diamètre D = √(1/π) m.
Gaz parfait isotherme à 320 K, R = 500 J/(kg K), cp = 1 750 J/(kg K),
c = √(RT) = 400 m/s. Sans convection. Frottement de Darcy constant λ.
Cuve idéale de 400 m³, pression absolue p = 400 M en Pa pour M en kg,
départ M = 11 250, domaine [11 238, 12 000], deux ports de 10 kg/s.
Départ en régime permanent à 3 kg/s. À la distance x depuis l'amont,
p²(x) = (4 500 000)² + λ c² 3² (1 600 − x)/(D A²).

Une source à 6 MPa alimente une vanne Cv avant la conduite. Diamètre
nominal 100 mm, xT = xTP = 0,20, Fp = 1, Cv proportionnel à la position u.
Choisir le Cv nominal tel que le débit critique à u = 1 soit 5 kg/s.
Le coefficient multiplicatif du Cv vaut (27,3/3 600) × (2/3) × √(60 × 37,5 × 0,20)
en kg/s. Vérifier le régime critique sur le calcul réel à chaque pas.
La commande lit la pression de cuve au dernier instant accepté.
À 4 498 000 Pa ou moins, viser 100 %. À 4 498 800 Pa ou plus, revenir
à 60 %, position initiale. Conserver la cible entre les deux seuils.
À chaque pas, approcher la cible sans la dépasser, à vitesse constante
de 40 points de pourcentage par durée de course. Prescrire le Cv de fin
du pas à la vanne. Les dates de commande désignent la lecture du seuil,
celles de fin de course la première position atteinte.

| Essai | λ | Course de 60 à 100 % | Pointe dès zéro | Décision | Masse due à 16 s |
|---|---:|---:|---:|---:|---:|
| A, mise au point | 0,020 | 2 s | 7 kg/s | 5 s | 68 kg |
| B, réservé | 0,030 | 4 s | 7,5 kg/s | 4 s | 66 kg |

Exécuter et contrôler A avant d'ouvrir B, sans ajustement sur B.
Relancer depuis l'état complet à la décision, y compris la position et la cible.

* Maintenir la pointe jusqu'à 6 s. Exiger un refus au minimum de cuve,
  une quantité manquante positive et une date intérieure au premier pas
  refusé. Ne rien créditer sur ce pas et conserver le dernier état servi.
* Revenir à 3 kg/s jusqu'à 16 s. Exiger la livraison entière, sans butée
  de stock. Vérifier ouverture, pleine course, rappel et retour à 60 %
  dans cet ordre. Une nouvelle sollicitation doit rester visible.

## Référence séparée et critères

Intégrer les caractéristiques q ± pA/c de vitesse ±c sur une autre grille
à nombre de Courant 1. Leur dérivée le long du trajet vaut
−λ c² q |q|/(2 D A p). Utiliser la source explicite au départ de chaque
trajet. À gauche, imposer le débit critique calculé par la position.
À droite, fermer par le bilan implicite de la cuve. Résoudre directement
l'équation scalaire sans utiliser le solveur ni le modèle B07. Interpoler le
premier contact du scénario maintenu entre les masses de part et d'autre
du seuil. Tester sur 1 024 et 2 048 cellules, exiger entre les deux
références, aux dates communes en reprise, au plus 0,10 kg en cuve,
0,04 kg/s au débouché, 100 Pa en tête et 0,03 s pour les événements
et le contact. Comparer le noyau à la référence fine.

| Cellules Euler implicite | Pas (s) | Masse en cuve (kg) | Débit en sortie de conduite (kg/s) | Pression après vanne (Pa) | Dates (s) |
|---:|---:|---:|---:|---:|---:|
| 64 | 1/16 | 1,20 | 1,00 | 2 000 | 0,60 |
| 128 | 1/32 | 0,80 | 0,75 | 1 500 | 0,40 |
| 256 | 1/64 | 0,50 | 0,55 | 1 100 | 0,25 |

Appliquer les plafonds aux écarts absolus maximaux sur tous les pas de
la branche de reprise, y compris la pointe commune. Exiger aussi une
diminution stricte de l'écart maximal de masse. Comparer les commandes,
fins de course et contact au minimum. La largeur du crochet de refus est
un pas. Pour chaque branche acceptée, plafonner les écarts de débit aux
raccords à 10⁻⁸ kg/s, de pression cuve à 0,001 Pa et les manques ou rejets
de masse à 10⁻⁹ kg. Plafonner le défaut de bilan de conduite à 10⁻⁸ kg
par pas et 10⁻⁷ kg en cumul. Exiger au plus 10⁻⁶ kg de défaut global
par pas et en cumul, sur la somme des deux stocks face aux apports
mesurés et aux demandes. Conserver toute décision négative.
