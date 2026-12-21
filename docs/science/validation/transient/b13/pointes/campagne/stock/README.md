# Restauration du stock à 24 h, GasLib-135

[Rejouer les grilles fixes en CLI](grilles.md) · [Ajuster les injections sur sept jours](pilotage/README.md) · [Prolonger à quatorze jours](quinzaine.md)

La modulation triangulaire porte sur `source_2`, `source_4`, `source_5` et
`source_6`. Elle part de zéro, atteint **+23,188916463 kg/s par source à 18 h**
et revient à zéro à 24 h. Le débit maximal imposé est de 154,720357 kg/s à
chacune de ces sources. `source_3` reste à 131,531441 kg/s et la source libre
`source_1` conserve la consigne de 53 bar absolus. Le témoin à +10 % perd
2 619,046 t sur la journée. Cette modulation ramène l'écart de stock à
**−10,366 kg à 75 s fixes**, confirmé avec **−7,576 kg en adaptatif à 900 s**.
Avec les mêmes profils, le rejeu continu perd **345,528 t le deuxième jour**
et **1 719,014 t au total après sept jours**.

[Consigne à 53 bar](../consigne.md) · [Protocole fixé avant les calculs](protocole.md) · [Programme de recherche et de rejeu](stock.py)

## Première journée

| Calcul | Pas acceptés | Stock final moins initial (kg) | Variation au minimum observé (t) | Bilan signé (kg) | Temps CLI (s) |
|---|---:|---:|---:|---:|---:|
| Adaptatif 1 800/15 s | 94 | +0,002 | −519,788 | −7,31 × 10⁻⁸ | 15,846 |
| Adaptatif 900/15 s | 123 | −7,576 | −519,787 | −6,35 × 10⁻⁶ | 19,759 |
| Fixe 150 s | 576 | −10,167 | −519,787 | +9,14 × 10⁻⁶ | 27,372 |
| Fixe 75 s | 1 152 | −10,366 | −519,787 | +2,69 × 10⁻⁵ | 46,969 |

Le stock initial est de 157 584,924 t. Le creux observé est à 14 h sur les
quatre grilles. Les deux pas fixes tiennent les seuils de raffinement B13 aux
24 dates communes. Face à 75 s, le calcul adaptatif à 1 800 s atteint
10,369 kg d'écart de stock à 24 h, pour un seuil de 10 kg. Le contrôle
complémentaire à 900 s garde la même amplitude, les mêmes tolérances et les
mêmes profils. Les maxima horaires passent à 3,104 kg, 5,184 Pa et
0,000948 kg/s, en deçà des seuils B13. Son minimum de stock diffère de
−0,508 kg de celui à 75 s aux dates propres à chaque grille.

Les 99 demandes représentent 71 595,194 t livrées sur chacune des journées
calculées. La recomposition nodale retrouve les débits imposés à mieux que
10⁻¹² kg/s sur les quatre grilles. Le triangle ajoute 4 007,045 t aux
injections imposées. Par bilan, `source_1` injecte environ 1 387,999 t de
moins que dans le témoin. Les valeurs d'injection à `source_1` cumulent le
service et la variation de stock, corrigés du résidu du moteur et déduction
faite des injections imposées, sans quadrature des débits publiés.

La marge de pression nodale minimale reste de +0,24844 bar à `source_3`.
Sur la grille de 75 s, la plus petite marge de débit des 105 nœuds munis
d'une borne est 2 025,84 kg/s. La source libre injecte entre 114,071 et
131,600 kg/s, pour une borne supérieure catalogue de 2 180,556 kg/s.
Les 170 ouvrages respectent leurs bornes de débit à leurs deux extrémités.
Les extrema internes fournis par le moteur sur les 141 conduites gardent
au moins 119,235 bar sous le plafond commun de 200 bar et 1 991,217 kg/s
face aux bornes de débit communes. Les 29 stations restent en dérivation,
avec combustible nul et zéro franchissement des limites signalées dans
ce mode. Ces constats portent sur les instants et points publiés. Les
extrema continus, les machines actives et les coûts F2 restent hors de ce
cas.

## État terminal et lendemain

Après une heure à conditions initiales maintenues, les pressions et débits
publiés sont identiques aux fins de pas et le stock varie de moins de
3 × 10⁻⁸ kg. Ce témoin fournit une observation de l'équilibre de départ.
À 24 h sur la grille de 75 s, la pression à `sink_95` a baissé de
2,509 bar et le débit à l'extrémité aval de `pipe_140` a augmenté de
11,416 kg/s, les plus grands écarts de leurs champs. Le stock global est
retrouvé à 10,366 kg près et l'état hydraulique a changé.

Le rejeu continu à 1 800/15 s conserve la première journée à l'identique.
Les demandes et les injections imposées reprennent à la même phase. Le
deuxième jour, `source_1` injecte 345,528 t de moins que le premier jour et
le stock baisse d'autant. La plus petite marge reste positive, +0,20093 bar,
observée à `source_3` à 2 h 30 le deuxième jour. Entre 24 et 48 h,
`sink_95` perd encore 1,234 bar et les débits aux extrémités varient de
1,573 kg/s au plus. Les bilans signés restent sous 0,028 g en valeur absolue
pour chacune des deux journées. Le carnet de résultats donne les
localisations des écarts. La comparaison d'état porte sur les pressions
nodales et les débits de bout d'ouvrage. Elle laisse ouverte la distribution
terminale cellule par cellule.

## Sept jours sans réinitialisation

| Jour | Variation de stock du jour (t) | Variation cumulée (t) | Marge minimale du jour (bar) | Marge à minuit (bar) | Écart de pression à minuit (bar) | Écart de débit à minuit (kg/s) |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | +0,000002 | +0,000002 | 0,24844 | 0,25630 | 2,50889 | 11,41645 |
| 2 | −345,528 | −345,528 | 0,20093 | 0,26221 | 1,23400 | 1,57332 |
| 3 | −376,102 | −721,630 | 0,21253 | 0,30063 | 0,84885 | 0,78556 |
| 4 | −329,695 | −1 051,325 | 0,25144 | 0,34095 | 0,64829 | 0,66386 |
| 5 | −271,780 | −1 323,106 | 0,29122 | 0,37584 | 0,51792 | 0,65263 |
| 6 | −219,589 | −1 542,695 | 0,32525 | 0,40439 | 0,42147 | 0,55516 |
| 7 | −176,320 | −1 719,014 | 0,35299 | 0,42733 | 0,34518 | 0,45192 |

Les écarts à minuit comparent chaque fin de journée à la précédente,
ou à l'équilibre initial pour le jour 1. Le rejeu à 1 800/15 s retrouve
exactement les deux premières journées. Les 580 pas respectent la pression
nodale, les débits aux extrémités, les marges des conduites observées et
les limites de dérivation signalées. Les 99 demandes sont servies chaque jour.
Le bilan signé atteint +0,186 g au total. La perte quotidienne s'atténue
du jour 3 au jour 7. À phase horaire égale, les écarts entre les jours 6
et 7 restent de 0,41642 bar, 0,55034 kg/s et 217,599 t au plus. À minuit
le jour 7, `sink_95` a perdu 6,525 bar par rapport à l'état initial et
l'écart de débit maximal est de 10,197 kg/s à l'aval de `pipe_140`.
Un cycle journalier à stock constant n'est pas atteint sur ces sept jours.
Le calcul renseigne sur la dérive observée et laisse ouverte la limite
à plus long terme. [Relevé des sept journées](cycle7.json)

Une [variante de pilotage sur sept jours](pilotage/README.md) choisit un
sommet différent chaque jour et vérifie l'écart de stock à chaque minuit.

## Temps de l'étude

Les 11 appels de recherche prennent 164,506 s, contrôles inclus, au départ
du témoin déjà calculé. Le calcul à amplitude choisie répète à l'identique
le dernier essai, hors identifiant de résultat. Cette répétition prend
15,846 s. L'ensemble initial prend 285,562 s jusqu'à la constitution du
relevé, avec les deux grilles fixes, le rejeu de 48 h et le témoin
d'équilibre. La relecture des trajectoires prend ensuite 2,881 s et le
contrôle à 900 s 20,554 s, vérification comprise. Le rejeu de sept jours
prend 90,830 s pour la CLI et 91,530 s avec les contrôles. Les temps CLI comprennent
le chargement du catalogue et l'écriture JSON. Ces mesures isolées sur un
poste partagé excluent le démarrage du conteneur et la préparation du
témoin à 53 bar.

[Relevé de la recherche et des grilles](resultats.json) · [Contrôle des bilans et des marges](controle.json) · [Contrôle à 900 s](plafond900.json)

## Reproduction

Utiliser la CLI release de la révision `64264ff` et un catalogue local
GasLib-135 de même empreinte que le témoin. Les fichiers `r10-53.json`,
`r10-53-out.json` et `net135.json` proviennent de la [campagne à 53 bar](../consigne.md#reproduire-les-variantes).
Le relevé conserve les empreintes des trois fichiers et de l'exécutable.
Les entrées et les trajectoires brutes restent hors dépôt.

Dans le conteneur de [reproduction CLI](../cli.md#reproduire-sur-une-installation-locale),
monter les preuves du témoin et `fast` en lecture seule sous `/cli`. Monter
un répertoire vide et accessible en écriture sous `/stock`. Utiliser un
quota de deux CPU sans affinité. Les programmes s'exécutent depuis
le même conteneur.

```sh
support=/app/docs/science/validation/transient/b13/pointes/campagne/stock
python3 -B "$support/stock.py" /cli /stock /cli/fast
python3 -B "$support/test_stock.py"
python3 -B "$support/relire.py" /cli /stock
python3 -B "$support/plafond900.py" /cli /stock /cli/fast
python3 -B "$support/cycle.py" /cli /stock /cli/fast
```

Les programmes créent les fichiers en mode exclusif pour protéger les
relevés d'origine. Le contrôle reconstruit les entrées à partir de
l'amplitude et vérifie que la modulation et le changement de grille
agissent sur les seuls paramètres prévus.

`python3 -B test_stock.py` vérifie les transformations de profils, les
raccords, la conservation des tolérances et la recherche avec des données
synthétiques, depuis ce répertoire sans fichier GasLib ni export brut.
