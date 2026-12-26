# S4 · Essai numérique fixé avant calcul

L'objectif est de mesurer l'erreur de la conduction seule après une marche
de température. Aucune mesure, aucun ajustement sur un essai. Les seuils
de ce témoin construit concernent uniquement cette brique et cet échelon.

## Conditions par mètre

Solides et gaz à 285 K, champ lointain maintenu à 285 K sur un cylindre
de rayon 1,5 m. Le gaz passe à 305 K à 0⁺ puis reste imposé. Rayon interne
0,300 m, coefficient de film 8 W/(m² K). La géométrie et les propriétés
de base s'inspirent du [cas C03](../c03/README.md). Le revêtement, les
contacts et le rayon lointain sont propres à ce témoin.

| Couche | Rayon extérieur en m | Conductivité en W/(m K) | Capacité en J/(m³ K) | Contact sur la face externe en m² K/W |
| --- | ---: | ---: | ---: | ---: |
| Acier | 0,312 | 45 | 3 600 000 | 0,001 |
| Revêtement | 0,316 | 0,4 | 1 500 000 | 0,003 |
| Sol | 1,500 | 1,6 | 2 100 000 | 0 |

## Référence et contrôles

- Calcul indépendant en transformée de Laplace, intégration radiale RK4
  puis quadrature du contour. Comparer à 1 h, 1 j, 7 j et 30 j les flux
  instantanés et les énergies cumulées côté gaz et côté champ lointain.
  Contrôler séparément radial et contour. Demander des écarts inférieurs
  à 0,0001 W/m et à 0,000001 de l'énergie entrée à la même date. Contrôler
  aussi l'inversion d'une marche et d'une rampe connues.
- Conduction par volumes finis. Base de pas 30, 300, 1 800 et 3 600 s
  respectivement sur les intervalles s'achevant aux quatre dates. Au
  quart de ces pas, tester 1/1/1 (témoin grossier), 1/1/16 (réduit),
  2/2/32, 4/4/64, 8/8/128 couronnes (paroi/revêtement/sol).
  Sur la grille 8/8/128, tester aussi les pas de base et leurs moitiés.
  Publier les écarts même en cas d'échec. Ne pas exiger une décroissance
  stricte si les erreurs d'espace et de temps se compensent.
- Pour chaque date, rapporter les deux écarts absolus de flux au flux
  de gaz de référence, et les deux écarts absolus d'énergie à l'énergie
  d'entrée de référence. Ces dénominateurs restent positifs, y compris
  lorsque le champ lointain n'a encore presque rien reçu. Cibles sur le
  pire des seize écarts normalisés à pas fin, 3 % en réduit et 0,5 %
  en 8/8/128. Contrôler aussi les bilans de chaque matériau à chaque pas
  et la somme contre les températures stockées aux quatre dates.
- Contrôler séparément le repos uniforme, le signe et la symétrie du
  transfert, la résistance stationnaire exacte, la reprise après
  sérialisation, le refus d'une histoire incompatible et des données
  invalides ou hors budget. Conserver le contre-exemple grossier.
- En sensibilité, déplacer séparément de ±20 % le film, la conductivité
  du sol, puis les deux résistances de contact ensemble. Garder la grille
  8/8/128 et le quart du pas. Les bornes sont illustratives, sans densité
  de probabilité ni prétention de représentativité d'un site.
