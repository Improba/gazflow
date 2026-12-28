# Délais expérimentaux et données manquantes

## Comparaison sur vingt tés

**Un décalage d'horloge commun ne suffirait pas à réconcilier les neuf
délais au petit orifice.** Sur les quatre variantes du banc autonome E06,
les désaccords à cette ouverture résistent au changement de grille et à
un déplacement d'un pixel des marques lues.

Il s'agit d'une réanalyse des [mesures de Hasegawa, Kawaguchi et Tanaka](https://doi.org/10.1299/kikaib.54.1602)
sur une décharge d'air, figures 7 et 8. Elles ont déjà servi à l'évaluation
des [branches](../e06/branches50/README.md), des [échanges thermiques](../e06/branches50/thermique.md)
et de la [contraction](../e06/branches51/README.md). La référence est le
temps de chute de 17 % de la pression initiale. La [méthode de lecture](../e06/branches50/methode.md)
donne 24 temps sur une conduite de 443,2 m avec ou sans bras latéraux.
Le banc E06 emploie son propre solveur d'Euler compressible. Ce contrôle
exploratoire ne constitue ni une nouvelle expérience réservée à la
validation ni une comparaison directe de GazFlow aux mesures.

Le [script de contrôle](laboratoire.py) réutilise les traces du dépôt et
vérifie leurs bilans. Pour chaque délai, il croise les simulations sur
440 et 880 mailles avec les lectures centrale, haute et basse à un pixel.
La bande de lecture conserve sa largeur de ±0,20 s. Un accord exige les
six résidus dans cette bande. Un temps précoce ou tardif exige les six
résidus hors bande du même côté. Tout autre cas est classé sensible.
Ce test de sensibilité ne donne pas une incertitude statistique.

| Calcul autonome | Accord | Précoce | Tardif | Sensible |
|---|---:|---:|---:|---:|
| Adiabatique, Cc = 0,80 | 12 | 10 | 0 | 2 |
| h = 25 W/(m² K), Cc = 0,80 | 0 | 0 | 23 | 1 |
| h = 100 W/(m² K), Cc = 0,80 | 0 | 0 | 24 | 0 |
| Adiabatique, Cc = 0,62 | 12 | 0 | 11 | 1 |

À la plus petite ouverture, N = 0,07, les neuf temps sont précoces
dans la première variante et tardifs dans chacune des trois autres.
Pour vérifier l'hypothèse d'un décalage identique d de l'origine des
temps, on reprend les neuf résidus e = calcul fin − lecture centrale.
Chaque mesure impose −0,20 − e ≤ d ≤ 0,20 − e. L'intersection est vide
dans chacune des variantes. Dans la première, il faudrait à la fois
d ≥ 1,027 s et d ≤ 0,671 s à l'arrondi près. L'essai ne permet pas
de départager les autres causes possibles, dont la cinématique
d'ouverture, l'échange avec la paroi et la loi de décharge.

## Recherche ciblée de séries synchronisées

Les pistes examinées le 28 décembre 2026 laissent ouverte la comparaison
sur réseau de transport de gaz instrumenté.

| Source consultée | Données pertinentes | Limite pour le rejet ou l'acceptation d'un calcul |
|---|---|---|
| [Étude en conduite de transport en exploitation](https://www.mdpi.com/2311-5521/8/2/45) | Schéma à deux lignes sur 176,9 km, mesures de pression à la minute pendant cinq à dix jours. | Les auteurs indiquent que les températures mesurées n'ont pas été traitées. Aucune série complète et synchronisée de débits et de commandes identifiée dans cette publication. |
| [Arrêt de compresseur, PSIG](https://www.atmosi.com/media/1389/modelling-of-rapid-transients-in-natural-gas-pipelines.pdf) | Pression à 0,1 s à la vanne automatique. | Les limites à 10 s ont été interpolées pour le calcul. Pas de jeu brut complet identifié pour un rejeu indépendant avec commandes horodatées. |
| [Essais d'étanchéité sur PE, Zenodo](https://zenodo.org/records/20582921) | Chute de pression, température ambiante et température du gaz pendant 900 s. | La liste des voies ne fournit ni débits synchronisés ni commandes de compression. |
| [Deltares, remplissage et vidange](https://pmc.ncbi.nlm.nih.gov/articles/PMC11161508/), [données](https://doi.org/10.57760/sciencedb.13651) | Acquisition simultanée de pressions, débits et températures avec description du montage. | Écoulement diphasique eau et air, hors du modèle de transport gazeux monophasique. |

Sur un prochain jeu admissible, réserver avant réglage une séquence
complète de manœuvres, y compris les délais de réaction et les retours
d'onde. Conserver les horodatages natifs, la position des capteurs et
leurs incertitudes. Distinguer les conditions aux limites des mesures
intérieures utilisées pour juger la trajectoire. Les témoins analytiques
et les lectures de laboratoire ci-dessus ne démontrent pas la parité
industrielle.
