# E08 · Peut-on déduire la rosée de la teneur en eau du méthane ?

**Le calcul donne des écarts trop importants pour remplacer la donnée
d’entrée de [R23](../README.md).** À 283,89 K, les six mesures de Frost
et al. donnent une erreur absolue moyenne de 4,047 K. Une seule température
mesurée appartient à la plage obtenue en perturbant pression et teneur en
eau. L’essai évalue une branche d’équilibre avec de l’eau liquide. Il ne
détermine pas quelle phase apparaît en premier lors du refroidissement.

La [comparaison avec Bukacek](bukacek/README.md) porte sur les mêmes
archives. Les six mesures à 283,89 K sont en dehors du domaine publié
de cette corrélation, qui exclut également toute la plage de R23.

## Données d’équilibre et résultats

Les [résultats agrégés](confrontation.json) proviennent des deux fichiers
publics de l’[archive ThermoML du NIST](https://doi.org/10.18434/mds2-2422).
Les SHA-256 identifient les versions lues par [le programme](confrontation.py).
Aucun réglage sur ces mesures. Le choix du domaine et l’examen des résultats
sont exploratoires.

* [Frost et al., J. Chem. Eng. Data 59, 2014](https://trc.nist.gov/ThermoML/10.1021/je400684k.html).
  Les séries binaires 1 et 2 donnent respectivement 22 pressions et 23
  fractions molaires d’eau vapeur. La clé commune est le couple exact
  (température en K, fraction molaire du méthane dans le liquide). Elle
  identifie 22 paires sans doublon. La ligne 22 de la seconde série reste
  sans pression. Une jointure sur le rang aurait attribué la dernière
  pression à la mauvaise teneur. Les séries contenant du méthanol sont
  exclues. Les points retenus vont de 283,89 à 323,56 K et de 4,78 à
  19,49 MPa.
* [Fonseca et von Solms, Fluid Phase Equilibria 329, 2012](https://trc.nist.gov/ThermoML/10.1016/j.fluid.2012.05.024.html).
  La série 2 donne directement six pressions en fonction de la température
  et de la fraction molaire d’eau dans le gaz, de 298,21 à 303,28 K et de
  5,246 à 12,345 MPa. La série 1 porte sur la composition du liquide.
  Les deux articles ont un auteur commun. Leur indépendance instrumentale
  et l’absence de tout recouvrement avec les sources des paramètres HEOS
  ne sont pas établies.

Les pressions d’équilibre en kPa sont prises comme absolues. L’essai
reconstruit une température à partir de la pression et de la teneur en eau
de la phase gazeuse en équilibre. Ces températures ne proviennent pas de
mesures directes de rosée par refroidissement d’un échantillon de réseau.

<!-- chiffres:rosee -->
| Série | Paires | Biais (K) | Erreur absolue moyenne (K) | Maximum absolu (K) | Températures dans la plage de sensibilité |
|---|---:|---:|---:|---:|---:|
| Frost, ensemble | 22 | −1,221 | 3,746 | 9,140 | 6 |
| dont à 283,89 K | 6 | −3,257 | 4,047 | 5,148 | 1 |
| dont au-dessus de 284,01 K | 16 | −0,457 | 3,634 | 9,140 | 5 |
| Fonseca et von Solms | 6 | −8,693 | 8,693 | 13,523 | 0 |
<!-- fin:rosee -->

Le biais est la moyenne des températures calculées moins les températures
observées. La coupure à 284,01 K reprend la limite haute de température
du [diagnostic existant](../../../model/hydrates-e08.md). Elle n’évalue
ni les incertitudes du diagnostic ni ses exclusions en pression.

Les incertitudes élargies combinées de ThermoML portent la mention 95 %.
À chaque pression, on évalue le nominal et les deux extrémités de son
intervalle. Chez Frost, on croise ces trois valeurs avec le nominal et
les deux extrémités de la fraction d’eau, soit neuf calculs. Chez Fonseca
et von Solms, l’archive ne donne pas cette incertitude sur la fraction
gazeuse, qui reste fixe. Les minimum et maximum des scénarios constituent
la plage du tableau. Les 28 cas ont des scénarios tous calculables.
Ces plages ne sont pas des intervalles de confiance sur la température.
Les erreurs combinées peuvent partager des composantes, les corrélations
sont inconnues et aucune incertitude de température supplémentaire n’est
ajoutée. L’absence de recouvrement ne suffit pas à imputer l’écart à
une seule loi ou à un seul instrument.

## Convention de teneur et calcul

Le [prototype](rosee.py) accepte uniquement le système CH₄ + H₂O,
sans sel ni inhibiteur. La teneur w s’exprime en **mg d’eau par m³ idéal
de méthane sec à 273,15 K et 101 325 Pa**. Ces conditions reprennent
[les conventions du dépôt](../../../model/00-conventions.md) avec le
choix explicite Z = 1 pour cette conversion. Un volume réel, humide ou
à 15 °C demanderait une autre conversion. Le volume de référence sert
à compter les moles de gaz sec. Il ne représente pas un état saturé.

Pour y fraction molaire d’eau du gaz humide, Pᵣ et Tᵣ conditions de
référence, [M = 18 015,3 mg/mol](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7732185&Mask=1)
et [R = 8,31446261815324 J/(mol K)](https://physics.nist.gov/cgi-bin/cuu/Value?r),
on utilise

```text
S = M Pᵣ / (R Tᵣ)
w = S y / (1 − y)
y = w / (S + w)
```

Les archives mesurent y. Le passage par w vérifie la conversion inverse,
sans observation indépendante de la concentration volumique. Le test
d’unité part d’une mole d’eau pour mille moles de méthane sec.

À pression et composition gazeuse fixées, le calcul cherche la température
qui égalise les fugacités de l’eau dans les deux phases, selon la
[condition d’équilibre liquide-gaz, DeVoe §12.8](https://chem.libretexts.org/Bookshelves/Physical_and_Theoretical_Chemistry_Textbook_Maps/DeVoes_Thermodynamics_and_Chemistry/12%3A_Equilibrium_Conditions_in_Multicomponent_Systems/12.08%3A_Liquid-Gas_Equilibria).
Il emploie [CoolProp 8.1.0, HEOS](https://coolprop.org/fluid_properties/Mixtures.html)
pour le mélange gazeux méthane-eau et pour l’eau liquide pure à la même
pression. Cette approximation néglige le méthane dissous, effectivement
présent dans les expériences. Les deux branches sont imposées. Aucune
recherche de stabilité globale, de glace ou d’hydrate n’est effectuée.

La fenêtre de calcul est de 4 à 23 MPa absolus, de 0,0001 à 0,005 en y
et de 273,49 à 340 K. Elle sert à encadrer les inversions et les scénarios
de sensibilité. Elle ne constitue pas un domaine validé. Le programme
contrôle la compressibilité locale et vérifie que le logarithme du rapport
des fugacités gaz/liquide décroît sur 17 températures. Ce sondage ne
prouve pas l’unicité continue. Si le zéro est encadré, 34 dichotomies
doivent ramener le résidu logarithmique sous 10⁻⁸. Une racine non encadrée
donne `None`, une entrée absente ou incompatible déclenche une erreur.

## Contrôle numérique et rejeu

Sur trois états couvrant les deux côtés de 284 K et jusqu’à 19 MPa, les
[tests](test_rosee.py) reconstruisent la fugacité gazeuse en différenciant
l’énergie libre de Helmholtz résiduelle par rapport au nombre de moles
d’eau à volume, température et quantité de méthane fixes. Pour une mole
initiale de mélange et αʳ l’énergie résiduelle molaire divisée par RT,
la dérivée centrée de (1+h)αʳ après ajout de h mole d’eau donne le
logarithme de f/(yρRT), avec ρ densité molaire initiale. Côté liquide,
à partir de la vapeur saturée, on calcule le facteur de Poynting
exp(∫ Vₘ dp / RT) par Simpson en 32 panneaux du seuil de saturation à la
pression de travail. Le rapport des deux fugacités retrouve 1 à 10⁻⁷ près.
Ce contrôle utilise les mêmes lois d’état par des chemins numériques
différents. Les écarts expérimentaux restent entiers.

Depuis ce répertoire avec Python 3.12 et CoolProp 8.1.0, conserver les
archives hors dépôt. Sans la variable `ROSEE`, cinq tests sont autonomes
et le rejeu ThermoML est ignoré.

```sh
set -eu
export ROSEE=$(mktemp -d)
curl -fsSL https://trc.nist.gov/ThermoML/10.1021/je400684k.json -o "$ROSEE/je400684k.json"
curl -fsSL https://trc.nist.gov/ThermoML/10.1016/j.fluid.2012.05.024.json -o "$ROSEE/j.fluid.2012.05.024.json"
nice -n 18 python3 -B confrontation.py "$ROSEE" > "$ROSEE/rejeu.json"
cmp confrontation.json "$ROSEE/rejeu.json"
nice -n 18 python3 -B -m unittest -v test_rosee.py
```
