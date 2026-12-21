# R05, la cuve assure-t-elle le service après réduction de la pointe ?

**Oui, sur les seize secondes du banc.** Avec le retour à 3 kg/s
à 5 s pour A et à 4 s pour B, les équations continues permettent
de livrer respectivement 68 et 66 kg. La marge de stock reste au-dessus
de 471 g pour A et de 515 g pour B, y compris entre les instants de
calcul. Le [maintien de la pointe](../regulation46/README.md) reste
refusé dans les deux cas.

La réflexion du signal de repli peut revenir à la cuve dès 13 s pour A
et 12 s pour B. La deuxième ouverture, en revanche, ne peut contribuer
à ces livraisons. Son onde arrive au plus tôt à 17,845911 s pour A et
à 19,379575 s pour B. Ces bornes utilisent les ordres continus calculés
ici, sans imposer ceux du [banc Rust](../regulation42/README.md).

## Commandes et service

Les intervalles ci-dessous proviennent de la grille à 40 subdivisions
par seconde de coordonnée caractéristique. Les masses sont exprimées
au-dessus du seuil de 11 238 kg. Le débit est positif vers la cuve.

| Grandeur | A, pointe de 7 kg/s | B, pointe de 7,5 kg/s |
|---|---:|---:|
| Premier ordre (s) | 1,497257 à 1,497461 | 1,300249 à 1,300416 |
| Rappel (s) | 7,533535 à 7,534401 | 7,600033 à 7,601185 |
| Deuxième ouverture (s) | 13,845911 à 13,849004 | 15,379575 à 15,387196 |
| Marge minimale (kg) | 0,471892 à 0,473394 | 0,515078 à 0,516214 |
| Marge à 16 s (kg) | 0,986294 à 0,999713 | 5,935102 à 5,949474 |
| Débit minimal au raccordement (kg/s) | −0,832325 à −0,800435 | 1,150170 à 1,176399 |

Le débit s'inverse dans A. La cuve doit à la fois servir la demande
et renvoyer du gaz à la conduite. Ces deux sorties restent ensemble
sous la limite de 10 kg/s. Dans B, le débit reste strictement positif.
La deuxième course s'achève entre 15,845911 et 15,849004 s dans A.
Dans B, elle est encore en cours à 16 s. Sa durée nominale est de
quatre secondes, une consigne ultérieure pourrait l'interrompre.

## Écarts du banc au modèle continu

On soustrait la valeur continue de la valeur [publiée](../regulation42/README.md).
Les dates Euler à 256 mailles sont des multiples exacts de 1/64 s.
Pour les caractéristiques historiques et les stocks, les calculs
incluent les demi-unités du dernier chiffre affiché.

| Ordre | Euler 256 A (ms) | Euler 256 B (ms) | Caractéristiques 2 048 A (ms) | Caractéristiques 2 048 B (ms) |
|---|---:|---:|---:|---:|
| Ouverture | 18,164 à 18,368 | 12,084 à 12,251 | 0,586 à 0,791 | 0,365 à 0,533 |
| Rappel | 12,474 à 13,340 | 8,190 à 9,342 | 0,754 à 1,621 | 0,378 à 1,530 |
| Deuxième ouverture | 10,371 à 13,464 | 34,679 à 42,300 | 0,605 à 3,699 | −0,477 à 7,145 |

Dans B, le signe de l'écart de la référence historique reste indécidable
pour la deuxième ouverture. Les six ordres Euler sont tardifs. Ces
écarts cumulent les effets de la discrétisation hydraulique et ceux
de la commande échantillonnée.

| Écart de stock final | A (g) | B (g) |
|---|---:|---:|
| Euler 64 | 1 022,787 à 1 037,206 | 482,026 à 497,398 |
| Euler 128 | 535,787 à 550,206 | 292,026 à 307,398 |
| Euler 256 | 283,787 à 298,206 | 146,026 à 161,398 |
| Caractéristiques 2 048 | −2,213 à 12,206 | Valeur finale absente du tableau historique |

Les trois grilles Euler surestiment le stock final des deux essais.
Le signe de l'écart de la référence historique de A reste indécidable.

À 256 mailles, le débit minimal publié vaut −0,779 kg/s dans A
et 1,280 kg/s dans B. Avec un demi-gramme par seconde d'arrondi,
le minimum de grille dépasse le minimum continu de 20,935 à
53,825 g/s dans A et de 103,101 à 130,330 g/s dans B. La grille
retrouve le sens du débit dans les deux cas, mais sous-estime
l'intensité du retour vers la conduite dans A.

## Portée et reproduction

Le [protocole](criteres.md) a été fixé avant les calculs, sur deux
essais dont les résultats historiques étaient connus. Les deux grilles
se recouvrent pour les trois ordres, la marge minimale, la marge finale
et le débit minimal. La largeur de l'encadrement de la deuxième ouverture
passe de 13,042 à 3,093 ms dans A et de 33,444 à 7,621 ms dans B.
La [preuve](preuve.md) détaille les erreurs d'intégration, les contrôles
entre nœuds et le témoin analytique sans frottement.

Sans frottement, les trois ordres et les 320 valeurs de perte de masse
de la solution analytique de B sont inclus dans les intervalles à 20
subdivisions. Pour A privé de frottement, cette même grille refuse de
garantir la livraison sur le critère de stock. Ce refus signifie que
l'intervalle de contrôle touche la limite. À lui seul, il ne prouve
aucun franchissement physique.

La conclusion concerne la conduite isotherme synthétique sans convection,
la cuve idéale, le frottement de Darcy constant et les courses linéaires
du banc. La lecture des seuils est instantanée, le repli aussi. Aucun
délai de capteur ou de communication, aucune incertitude sur les données
physiques et aucun service après 16 s ne sont couverts. Le contrôle
porte sur les équations du banc et réutilise ses sorties publiées.
Il ne change ni l'intégrateur ni la commande du moteur.

Depuis la racine, dans l'enveloppe du [budget CPU](../../../../testing/cpu-budget.md),
avec Python 3.11 ou plus récent et sa bibliothèque standard, exécuter
l'une de ces commandes de vérification. Les tests reproduisent le rapport
complet en plus des témoins et des refus.

~~~sh
d=docs/science/validation/transient/regulation47
python3 -B "$d/service.py" | cmp - "$d/resultats.json"
python3 -B -m unittest discover -s "$d" -v
~~~

Les [résultats](resultats.json) sont arrondis vers l'extérieur en
microsecondes, milligrammes et milligrammes par seconde. Les tableaux
d'ordres suivent l'ordre chronologique, ceux des stocks Euler les
résolutions croissantes. Le champ `end_stroke_us` donne l'échéance
nominale de la deuxième course si elle se poursuit. Le champ
`first_possible_effect_us` ajoute le temps de trajet à l'ordre,
sans modéliser la suite du service.
