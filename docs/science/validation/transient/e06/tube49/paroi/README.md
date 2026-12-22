# Comment le frottement et l’acier changent-ils les pressions après réflexion ?

Sur les **189 couples capteur et date après le retour théorique idéal**,
l’erreur absolue moyenne de baisse passe de **11,089 bar** en azote réel
sans frottement à **2,625 bar** avec frottement, puis **0,464 bar** en
ajoutant les échanges avec l’acier. Le calcul reste un banc autonome.
La [CLI du tube idéal](../mesures/README.md) conserve ses hypothèses
et son erreur de 10,129 bar sur les mêmes couples.

À PT215, à 49,970 m de la lèvre, le calcul idéal prévoit une baisse de
35,56 bar à 310,60 ms, pour 20,13 bar mesurés. Les trois calculs HEOS
donnent successivement 36,25, 23,90 et 20,82 bar. Changer la seule loi
de gaz ne résout donc pas le désaccord. La comparaison HEOS sans source
au témoin idéal inclut aussi le changement de méthode numérique.

[Erreurs par capteur](../mesures/README.md#influence-du-nombre-de-points-par-capteur) · [Résultats et bilans](resultats.json) · [Plan de comparaison](protocole.md) · [Mesures](../mesures/README.md)

## Une seule moitié, trois variantes

Le [témoin analytique](../README.md) comporte deux moitiés identiques.
La campagne ci-dessous simule uniquement celle de l’essai 11 du SINTEF,
longue de 61,654 m et de diamètre intérieur 40,8 mm. La lèvre gauche
s’ouvre instantanément sur une contre-pression de 1 bar absolu, le fond
droit reste fermé. L’azote initialement au repos est à 51,3 bar absolus
et 283,15 K. Le [protocole](protocole.md) fixe le calcul sans ajustement
aux écarts de cette fenêtre.

Les trois variantes résolvent les [équations conservatives d’Euler](../../detente/paroi_reelle/README.md)
avec la même loi d’azote réel HEOS. Cette précaution permet de comparer
des changements de paroi à loi de gaz identique.

1. `libre` conserve une paroi sans frottement et adiabatique.
2. `rugueux` ajoute le frottement de Darcy avec la loi de Haaland en
   régime turbulent. La rugosité équivalente de 0,25 µm est supposée.
   Le freinage transforme l’énergie cinétique perdue en énergie interne.
3. `acier` conserve ce frottement et reprend la [paroi de thermique40](../../detente/thermique40/README.md).
   La convection de Colburn avec température de récupération s’applique
   pour Re > 10 000. Le flux vers le gaz refroidit la première couche
   des 3,75 mm d’acier. La conduction radiale conserve l’énergie entre
   couches, la face externe est isolée.

Le [script](simuler.py) vérifie les empreintes des sources historiques.
Dans une copie temporaire, il remplace la borne de durée avant réflexion
par celle de l’étude et reprend les deux demi-pas de source de thermique40.
Le flux miroir du fond faisait déjà partie du solveur. Les flux de
Rusanov, les pentes minmod, les deux étages de Heun, l’intégration de
l’isentrope locale jusqu’à la sortie sonique et le contrôle de stabilité
radiale restent inchangés. Le maillage est resserré à la sortie.
Le pas de temps décroît avec le pas d’espace. L’évaluation des pressions
est linéaire entre centres puis entre instants successifs.

## Mesures et portée

Les [observations scellées](../mesures/mesures.json) sont les baisses
par rapport à la médiane locale précédant l’ouverture, sur 16 voies
et 51 dates de 181,18 à 310,60 ms. Les [règles d’extraction](../mesures/protocole.md)
précisent la médiane à ±100 µs et les translations de ±1 ms. Les données
proviennent de [Munkejord et al., SINTEF, essai 11](https://doi.org/10.5281/zenodo.3928227),
sous licence [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

L’[analyse](analyse.py) définit l’écart signé comme la baisse calculée
depuis 51,3 bar moins la baisse mesurée. Un écart positif indique une
baisse surestimée. Les 816 couples ont le même poids. Pour comparer le
même sous-ensemble dans les trois calculs, on garde les 189 couples où
le front réfléchi du **témoin idéal** a atteint le capteur. Ils incluent
51 dates à PT216 contre une seule à chacune des voies PT201 à PT205.
Le retour physique en gaz réel peut différer de ce repère. La fenêtre
commune ne préjuge pas du régime qui suivrait.

## Accord et désaccord aux capteurs

Résultats à 2 048 cellules, avec 32 couches pour le métal. Toutes les
colonnes sont en bar. EAM désigne l’erreur absolue moyenne. Le pic est
l’écart signé dont la valeur absolue est maximale.

| Variante HEOS | EAM sur 816 | Biais sur 816 | Pic sur 816 | EAM sur 189 | Biais sur 189 | Pic sur 189 |
|---|---:|---:|---:|---:|---:|---:|
| Sans frottement | 6,273 | +4,836 | +16,117 | 11,089 | +10,956 | +16,117 |
| Frottement | 1,516 | +1,516 | +3,770 | 2,625 | +2,625 | +3,770 |
| Frottement et acier | 0,332 | −0,011 | −0,834 | 0,464 | +0,421 | +0,738 |

Le frottement réduit 777 erreurs absolues sur 816. L’échange avec l’acier
en réduit ensuite 671 et en augmente 145 par rapport au frottement seul.
Sur les 189 couples après le retour idéal, chaque ajout en améliore 187
et en dégrade deux. Le biais de +0,421 bar révèle une surestimation
persistante de la baisse dans ce sous-ensemble. Le plus grand écart
avec l’acier y atteint +0,738 bar à PT214 au dernier instant.

Sur les 51 dates par capteur, le transfert thermique dégrade aussi trois
moyennes proches de la sortie. À PT201, PT202 et PT204, l’erreur absolue
moyenne passe respectivement de 0,271 à 0,468, de 0,096 à 0,702 et de
0,431 à 0,476 bar. Le plus grand écart de l’ensemble avec l’acier se
situe à PT202 dès le premier instant comparé.

| Translation des mesures | EAM sur 189 sans frottement (bar) | Frottement (bar) | Frottement et acier (bar) |
|---|---:|---:|---:|
| −1 ms | 11,181 | 2,715 | 0,553 |
| 0 ms | 11,089 | 2,625 | 0,464 |
| +1 ms | 11,000 | 2,539 | 0,394 |

Le classement persiste pour ces deux translations. Elles décrivent une
sensibilité à l’horloge. Les observations sont corrélées et proviennent
du même essai que les comparaisons antérieures. L’accord sur les pressions
ne valide ni le débit de fuite, ni les températures, ni les lois de
transfert. Il ne qualifie pas un accident en réseau.

## Raffinement et conservation

Les écarts ci-dessous comparent les baisses **entre grilles** sur les
816 couples, sans utiliser les mesures. Chaque paire indique la moyenne
des écarts absolus et leur maximum en bar.

| Variable raffinée | Variante | Premier doublement | Second doublement |
|---|---|---:|---:|
| Cellules, 512 → 1 024 → 2 048 | Sans frottement | 0,01753 / 0,16686 | 0,00715 / 0,05968 |
| Cellules, 512 → 1 024 → 2 048 | Frottement | 0,01121 / 0,13945 | 0,00247 / 0,05117 |
| Cellules, 512 → 1 024 → 2 048 | Acier, 32 couches | 0,01142 / 0,12661 | 0,00252 / 0,05392 |
| Couches, 8 → 16 → 32 | Acier, 2 048 cellules | 0,00241 / 0,02128 | 0,00061 / 0,00557 |

Les écarts diminuent dans ces quatre séries. Le raffinement axial
inclut le raffinement en temps. Le dernier doublement radial change
encore le refroidissement maximal de la couche interne de 6,79 à 7,20 K.
Les écarts entre grilles ne bornent pas l’erreur du modèle.

Chaque calcul commence avec 4,97265 kg dans le tube expérimental. Les
vecteurs du rapport sont dans l’ordre masse (kg), quantité de mouvement
(kg·m/s, positive vers le fond) et énergie (J). Le résidu du gaz vaut
`final − initial − boundary − wall`. Le terme `boundary` intègre le
flux à la sortie moins celui du fond, avec le signe de l’axe local.
Le terme `wall` intègre le freinage et le chauffage par la paroi.

| À 2 048 cellules | Masse évacuée (kg) | Impulsion de la paroi (N·s) | Énergie exportée (kJ) | Chaleur reçue (kJ) |
|---|---:|---:|---:|---:|
| Sans frottement | 2,87537 | 0 | 668,653 | 0 |
| Frottement | 2,04797 | 618,325 | 490,318 | 0 |
| Acier, 32 couches | 2,03967 | 603,518 | 543,837 | 101,186 |

Sur les onze calculs, le résidu maximal rapporté à la composante
correspondante de `boundary` reste inférieur à 9 × 10⁻¹⁴. Pour l’acier,
on somme séparément les variations d’énergie des couronnes métalliques.
Le défaut de bilan gaz et métal reste inférieur à 5 × 10⁻⁸ J. Le CFL
maximal reste inférieur à 0,392 et la pression sonique minimale dépasse
8,32 bar absolus. Ces contrôles portent sur le calcul discret.

## Relire les baisses précalculées

À la racine de [resultats.json](resultats.json), `steel_drops_bar`
associe à chaque capteur de PT201 à PT216 une série de 51 baisses
calculées en bar, avec frottement et acier à 2 048 cellules et 32
couches. Les valeurs sont arrondies à neuf décimales pour permettre
le rejeu numérique. Cette précision d’écriture ne décrit pas une
incertitude physique.

L’élément d’indice j, de 0 à 50 inclus, correspond au rang i = 70 + j
et à l’instant i × `horizon_s` / 120 du témoin idéal. Par exemple,
`steel_drops_bar.PT215[50]` donne environ 20,82 bar à 310,60 ms.
Les translations de ±1 ms concernent seulement les mesures. Un test
recalcule à partir de ces séries et des mesures scellées les moyennes,
biais et pics publiés sur les 816 et 189 couples pour les trois
translations, ainsi que par capteur à l’origine nominale.

## Reproduire

Depuis ce dossier, avec Python 3.12, CoolProp 8.1.0, NumPy et g++ C++17.
Les [tests rapides](test_paroi.py) ne demandent que la bibliothèque
standard de Python et les résultats enregistrés. La simulation complète
utilise au plus deux processus de calcul Euler simultanés.

```sh
set -eu
export OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 MKL_NUM_THREADS=1
python3 -B -m unittest -v test_paroi.py
out=$(mktemp -d)
python3 -B tables.py > "$out/tables.bin"
python3 -B simuler.py "$out/tables.bin" > "$out/simulation.json"
python3 -B analyse.py "$out/simulation.json" > "$out/resultats.json"
cmp resultats.json "$out/resultats.json"
```

La [préparation des tables](tables.py) utilise la grille HEOS historique
de 64 × 128 rectangles. Les tableaux binaires de doubles natifs doivent
être produits et lus sur des architectures compatibles. Le contrôle
octet par octet suppose le même environnement numérique. Les derniers
chiffres, surtout ceux des résidus, peuvent varier avec la plateforme.
