# R21 · Rupture sur un réseau de recherche à deux sorties

**À stock initial égal, le côté ramifié rejette 108 g de moins en
449,36 ms** dans le calcul sans frottement à 512 cellules par L. Une
branche courte renvoie l'onde plus tôt. Le classement des pressions aux
deux lèvres change en cours de décharge. Ce résultat porte sur une
géométrie de recherche et un gaz parfait. Les mesures d'azote ne
couvrent que le tube droit au premier passage. Le [refus E06](../README.md)
reste nécessaire.

[Protocole avant calcul](protocole.md) · [Complément exploratoire](complement.md)
· [Modèle et dérivation](methode.md) · [Résultats détaillés](resultats.json)

## Quand les deux décharges se séparent-elles ?

Le réseau est au repos à 5,13 MPa absolus. La rupture crée deux sorties
instantanées de pleine section. La conduite G est droite avec un fond
fermé à L = 61,654 m. La conduite D se sépare à L/2 en deux branches de
demi-section. Leurs fonds sont à 0,75 L et 1,25 L de la coupure.
Les deux côtés contiennent initialement 4,92044 kg chacun. Le tableau
porte sur le cas sans frottement. Les pressions sont en MPa absolus.

| Temps (ms) | Lèvre G | Lèvre D | Perte G (kg) | Perte D (kg) |
|---:|---:|---:|---:|---:|
| 112,34 | 1,432 | 1,432 | 1,0286 | 1,0286 |
| 224,68 | 1,432 | 1,432 | 2,0585 | 2,0585 |
| 235,91 | 1,432 | 1,396 | 2,1615 | 2,1609 |
| 269,62 | 1,432 | 1,171 | 2,4705 | 2,4403 |
| 314,55 | 1,369 | 1,019 | 2,8813 | 2,7651 |
| 359,49 | 0,944 | 0,941 | 3,2199 | 3,0617 |
| 404,42 | 0,686 | 0,827 | 3,4712 | 3,3368 |
| 449,36 | 0,520 | 0,614 | 3,6658 | 3,5581 |

![Pressions simulées aux deux lèvres de 11,23 à 449,36 ms](courbes.svg)

Les premiers retours vers les lèvres sont attendus vers 233 ms côté D
et 311 ms côté G, sous l'hypothèse d'une transmission sans retard au
séparateur. À la fin du calcul, les cellules voisines des fonds de la
branche courte et de la branche longue sont à 0,530 et 1,176 MPa.
Si les deux branches ont la même longueur L/2, les pressions retrouvent
celles du tube droit à chaque pas sur N = 128, à 10⁻¹⁰ p₀ près.

## Que vérifie le raffinement ?

N désigne le nombre de cellules par L. Le pas est divisé par deux avec
la largeur de maille. Avant réflexion, la référence est la détente
analytique intégrée par cellule. Après réflexion à 449,36 ms, la
solution par hodographe ne sert que sur les trois derniers quarts de G.
Sur l'ensemble du réseau, on compare aussi les grilles successives à
la même date. Les deux dernières colonnes comparent N à 2N.

| N | Erreur moyenne avant réflexion G et D (Pa) | Erreur sur masse émise par côté (g) | Après réflexion G, hodographe (Pa) | Écart G (Pa) | Écart D (Pa) |
|---:|---:|---:|---:|---:|---:|
| 64 | 48 523 et 48 522 | 9,775 | 15 745 | 8 170 | 7 023 |
| 128 | 24 449 | 5,051 | 7 648 | 4 074 | 3 401 |
| 256 | 12 273 | 2,566 | 3 790 | 2 070 | 1 695 |
| 512 | 6 148 | 1,293 | 1 895 |  |  |

Les derniers ordres en pression valent 0,997 avant réflexion et 1,000
sur la portion comparée à l'hodographe. Sur les grilles successives,
ils valent 0,977 côté G et 1,005 côté D. La masse émise avant réflexion,
à 112,34 ms, converge avec un dernier ordre de 0,989. En revanche,
**le défaut du minimum de pression à l'ouverture atteint 44,23 kPa
sur les quatre maillages**. Ce défaut local de démarrage subsiste,
comme dans le [banc d'amorçage](../detente/amorcage/README.md).

## Sensibilité au frottement

La variante applique le facteur de Darcy constant 0,010 du
[banc à paroi adiabatique](../detente/paroi/README.md). À 449,36 ms,
le total émis passe de **7,224 à 5,112 kg**. L'ordre des pressions de
lèvre s'inverse sur les quatre grilles. Sans frottement, G est en
dessous de D de 93,55 à 93,63 kPa. Avec frottement, G est au-dessus de
D de 10,57 à 11,15 kPa. La comparaison porte sur cet instant précis.

| Variante à N = 512 | Côté | Perte (kg) | Stock restant (kg) | Énergie émise (kJ) | Pression à la lèvre (MPa) |
|---|---|---:|---:|---:|---:|
| Sans frottement | G | 3,66582 | 1,25462 | 873,84 | 0,5201 |
| Sans frottement | D | 3,55810 | 1,36234 | 841,91 | 0,6137 |
| Darcy 0,010 | G | 2,58796 | 2,33248 | 647,86 | 0,5606 |
| Darcy 0,010 | D | 2,52378 | 2,39666 | 625,09 | 0,5500 |

Avec frottement, les derniers écarts de pression entre grilles à
449,36 ms sont de 2 236 Pa sur G et 2 193 Pa sur D. Les ordres
correspondants sont de 1,133 et 1,121. La paroi exerce une impulsion
de +869,10 N·s sur G et +882,00 N·s sur D, à ajouter aux impulsions
de frontière de −992,24 et −1 012,90 N·s. Le modèle maintient l'énergie
totale lors de ce freinage.

Sur les onze trajectoires, les résidus maximaux aux instants contrôlés
restent sous 1,14 × 10⁻¹³ kg, 3,98 × 10⁻¹⁰ N·s et 5,15 × 10⁻⁹ J,
avec un CFL maximal de 0,340. Le vérificateur contrôle chaque tronçon,
le raccord et chaque côté complet. Des tests introduisent des erreurs
qui se compensent dans le bilan global. Ces contrôles ne valident pas
le coefficient de frottement, l'ouverture instantanée, le mélange dans
la maille de jonction ou l'absence de transfert de chaleur.

## Confrontation aux premiers passages sur azote

Sur le tube droit sans frottement à N = 1 024 et 2 048, on réemploie
les [55 délais archivés](../detente/trajet/delais.json) à partir de
PT201, les baisses de 2, 5, 10, 15 et 20 bar et le même arrêt à
169,999 ms sur l'horloge de mesure. Chaque pression simulée est interpolée
entre centres et chaque passage entre instants successifs. Le [classement
E06](../detente/trajet/delais.py) conserve les observations censurées.

Aux deux résolutions, **42 passages appariés, 9 absences communes et
4 prédictions de passage sans observation dans la fenêtre**. Ces quatre
écarts concernent PT213 et PT214 à 15 bar, PT212 et PT213 à 20 bar.
L'erreur absolue moyenne des 42 délais appariés passe de 1,994 à
2,015 ms. Sur les 55 délais bornés à la fenêtre, elle passe de 4,187
à 4,200 ms. L'affinement du calcul ne résout pas ce désaccord.
Cette comparaison réutilise un essai connu, sans ajustement de loi.
Aucun capteur ne contrôle les pressions du cas ramifié.

Données dérivées de S. T. Munkejord, A. Austegard, H. Deng, M. Hammer,
H. G. J. Stang et S. W. Løvseth, [SINTEF, 2020](https://doi.org/10.5281/zenodo.3928227),
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Le
[traitement E06](../detente/trajet/README.md) décrit les horloges et
l'extraction des positions et des premiers passages.

## Rejeu

Depuis la racine du dépôt. Le [programme Rust](../../../../../../back/crates/gazflow-core/examples/rupture40.rs)
est autonome. Le rejeu emploie Rust 1.88 dans le conteneur backend. Le [vérificateur](verifier.py) utilise la bibliothèque
standard Python et les références E06 versionnées. Il contrôle les
bilans et les ordres observés, puis produit le JSON. Les derniers
chiffres peuvent varier selon la plateforme.

```sh
set -eu
d=docs/science/validation/transient/e06/rupture40
tmp=$(mktemp -d)
docker compose run --rm --no-deps -T back sh -ec '
  p=crates/gazflow-core/examples/rupture40.rs
  rustc --edition 2024 --test -O "$p" -o /tmp/tests
  /tmp/tests >&2
  rustc --edition 2024 -O "$p" -o /tmp/run
  /tmp/run
' > "$tmp/trace"
(cd "$d" && python3 -B -m unittest -v test_retour.py test_verifier.py)
python3 -B "$d/verifier.py" < "$tmp/trace" > "$tmp/rejeu.json"
cmp "$d/resultats.json" "$tmp/rejeu.json"
python3 -B "$d/courbes.py" | cmp "$d/courbes.svg" -
```

Le JSON donne les deux côtés dans l'ordre G, D. Les pressions intermédiaires
sont prises au milieu de G et du tronc D. Les quatre dernières cellules
correspondent à G, au tronc D, à la branche courte et à la branche longue.
Les impulsions de frontière et de freinage s'ajoutent, selon les
[conventions de signe locales](methode.md). Les courbes à N = 512
contiennent 40 instants espacés de L/(16c₀).
