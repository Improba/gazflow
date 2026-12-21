# Pilotage de sept nuits à stock comparable

Sept amplitudes journalières ramènent le stock à **346,416 kg au plus
de l'inventaire initial** à chaque minuit dans le rejeu de 900 s, pour
un seuil de 2 619 kg. La plus petite marge nodale reste de **0,06745 bar**.

Le [rejeu à amplitude identique](../README.md#sept-jours-sans-réinitialisation)
laisse un déficit de 1 719 tonnes après sept jours. Cette extension cherche
un programme en boucle ouverte avec une amplitude commune aux quatre sources
pilotées à l'intérieur d'une journée, et une amplitude distincte d'un jour
au suivant. Le critère est un stock à chaque minuit dans une bande de
±2 619 kg autour du stock initial. Les mêmes 99 demandes, la pression fixe de
53 bar absolus, les 29 dérivations, le réseau, le maillage et les tolérances
s'appliquent sur les sept jours continus. L'état complet peut évoluer d'une
journée à la suivante.

## Méthode

1. Ajouter 2 kg/s aux quatre sources au sommet du premier triangle, en
   conservant les six suivants. La différence de stock à chaque minuit,
   divisée par 2 kg/s, fournit sept coefficients de réponse.
2. Prédire la réponse à une correction appliquée au jour J par la même suite
   décalée de J−1 jours. La somme des réponses donne un système triangulaire,
   résolu à partir du premier minuit. Cette approximation sert uniquement
   à choisir les amplitudes. Rejouer le programme complet et corriger les
   résidus observés si nécessaire, avec le même système.
3. Accepter le premier programme qui tient la bande de stock à chaque minuit
   et respecte les contrôles d'admissibilité. Vérifier le même programme à
   plafond adaptatif de 900 s, avec les mêmes amplitudes et tolérances. Le
   budget maximal correspond à une impulsion, trois tirs et un rejeu.

## Programme obtenu

| Jour | Sommet par source (kg/s) | Stock à minuit moins initial, 1 800 s (kg) | Stock à minuit moins initial, 900 s (kg) | Marge minimale à 900 s (bar) |
|---:|---:|---:|---:|---:|
| 1 | 23,188916442 | +0,000 | −7,578 | 0,24844 |
| 2 | 26,280280922 | −6,432 | −18,084 | 0,18771 |
| 3 | 27,902932512 | −41,154 | −47,755 | 0,13685 |
| 4 | 28,772504781 | −109,764 | −116,630 | 0,10226 |
| 5 | 29,240707291 | −194,515 | −201,902 | 0,08332 |
| 6 | 29,493531034 | −274,500 | −283,275 | 0,07303 |
| 7 | 29,630332171 | −338,198 | −346,416 | 0,06745 |

L'impulsion a gardé une marge minimale de 0,15230 bar. Le premier tir a
laissé un déficit de 15 391 kg la septième nuit, contre 1 719 014 kg pour
la répétition d'une amplitude identique. Le deuxième tir tient la bande
de stock aux sept minuits. Les 603 pas de ce calcul gardent des marges
positives et servent les 99 demandes dans l'enveloppe de continuité du
protocole. Le rejeu à 900 s, avec les mêmes amplitudes, réalise 900 pas.
La marge de 0,06745 bar est observée à `source_3` à 2 h le septième jour
aux deux plafonds. Le calcul à 900 s garde au moins 1 983,633 kg/s aux
bouts des ouvrages face aux bornes de débit déclarées, ainsi que zéro
franchissement des limites signalées pour les stations en dérivation.
Les 99 demandes représentent 71 595,194 t livrées sur chacune des sept
journées. Le bilan signé à 168 h est de +0,00000869 kg.

Les écarts maximaux entre 1 800 et 900 s, aux heures communes des sept
journées, atteignent 7,979 Pa, 0,001313 kg/s et 11,652 kg. À 168 h sur
la grille à 900 s, la pression à `sink_95` a baissé de 5,117 bar depuis
l'équilibre initial et le débit à l'aval de `pipe_140` a augmenté de
21,142 kg/s. Ce programme restaure la masse globale à chaque minuit sur
l'horizon calculé. La trajectoire hydraulique continue d'évoluer selon
la phase et la journée.

Les temps CLI de l'impulsion, du premier tir, du deuxième tir et du
rejeu à 900 s sont respectivement de 85,367 s, 91,917 s, 97,392 s et
114,826 s. Les quatre calculs et leurs contrôles ont pris 391,976 s,
à partir du rejeu fixe en amplitude déjà calculé. La relecture
indépendante prend ensuite 1,773 s.

[Amplitudes et résultats des quatre calculs](pilotage.json) · [Bilans, marges et états terminaux](controle-pilotage.json)

## Reproduction

Après les [calculs de première journée et de sept jours](../README.md#reproduction),
exécuter les commandes suivantes dans le même environnement Docker.

```sh
support=/app/docs/science/validation/transient/b13/pointes/campagne/stock/pilotage
mkdir -p /stock/pilotage
python3 -B "$support/test_piloter.py"
python3 -B "$support/piloter.py" /cli /stock /stock/pilotage /cli/fast
python3 -B "$support/relire_pilotage.py" /cli /stock /stock/pilotage
```
