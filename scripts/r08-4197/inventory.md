# R08 · Autonomie du secteur du 110 par déstockage

Même avec un stock initial favorable, **2 843 nominations sur 2 859**
échouent à au moins un des deux contrôles locaux sur 24 h. Les 16 autres,
toutes de la famille `cold`, restent indécises. Elles sont déjà exclues
pour un départ stationnaire ou un cycle qui reconstitue le stock local
par le [contrôle des nominations](nominations.md).

Ce calcul accorde un état initial indépendant, sous pression admissible.
Il reprend la [lecture stricte des dérivations](structural.md) et les
fermetures imposées pendant toute la journée. Il mesure ce que le
déstockage seul pourrait au mieux fournir aux quatre sorties du 110.

| Témoin à 24 h | Nominations |
|---|---:|
| Sortie 178 isolée, sans stock, et stock du 110 insuffisant | 1 040 |
| Sortie 178 isolée, sans stock, seule preuve | 1 795 |
| Stock du 110 insuffisant, demande nulle à la sortie 178 | 8 |
| Aucun des deux témoins | 16 |

Le 28 isole un seul nœud sans conduite. Tout soutirage y est impossible
dès le premier instant. Le 110 isole 26 conduites. Le stock extractible
y est majoré par **538 995 m³ normaux** sous les hypothèses ci-dessous.
Pour les 1 048 nominations dépassant cette borne, le plus petit besoin
sur 24 h atteint 859 803,99 m³ normaux (`mild_1472`). À débit constant,
l'autonomie de ces cas reste inférieure à 15,046 h. La plus forte
demande des autres cas atteint seulement 104 382,14 m³ normaux sur 24 h
(arrondie par excès). Le cas `hot_2476` demande 24 213,5352 m³ normaux
dans le secteur du 110. Le 28 suffit à exclure sa livraison intégrale.

## Hypothèses et calcul

* Gaz homogène de composition constante, mélange molaire quelconque des
  onze gaz de source, isotherme à 281,15 K. Aucun appoint local, aucune
  référence de pression fournissant du gaz. Ce cas ne reproduit pas le
  transport de mélanges variables du banc C05.
* Le [modèle global](../../back/crates/gazflow-core/src/quality/global.rs)
  donne par moyenne molaire la pression et la température pseudo-critiques
  et le volume molaire normal V. Pour chaque gaz source, V est la masse
  molaire divisée par la masse volumique normale publiée.
* Avec p en bar absolus, T en K et R en J/(mol K), le
  [modèle de Papay](../../back/crates/gazflow-core/src/gas/eos/reduced.rs)
  donne le rapport des masses volumiques en conduite et normale
  `10⁵ p V / (R T Z)`. On écrit `Z = 1 - a p + b p²`,
  `a = 3,52 × 10^(-0,9813 T/Tc) / Pc` et
  `b = 0,274 × 10^(-0,8157 T/Tc) / Pc²`.
  La borne haute utilise les maxima de V et a et le minimum de b.
  La borne basse inverse ces choix. Les extrema sont pris indépendamment
  sur les intervalles des sources, ce qui élargit la plage accessible.
  Le lecteur vérifie `max(a)² < 4 min(b)` pour garantir Z positif et
  `max(b) p² < 1` jusqu'à 200 bar pour garantir la croissance de p/Z.
* Les 6 125,2133 m³ géométriques sont répartis sur 27 cellules de
  longueur maximale 2 km, avec le [stock du moteur](../../back/crates/gazflow-core/src/transient/pipe.rs)
  calculé sur la moyenne des densités aux deux faces. Un nœud est limité
  par ses bornes et le plus petit plafond des conduites incidentes.
  Chaque face intérieure respecte le plafond de sa conduite. Pour la
  borne basse, on autorise zéro comme limite intérieure. Les maxima et
  minima ne sont pas nécessairement réalisables simultanément.
* On retranche au plafond initial de 544 433,588 m³ normaux le plancher
  final de 5 439,545 m³ normaux (valeurs affichées au millième). On
  arrondit la différence non tronquée à l'entier supérieur. Le temps
  maximal à débit constant vaut cette borne divisée par la somme des
  débits nominés en m³ normaux/h. Pour le [profil C05](../../back/crates/gazflow-io/tests/support/day_profile.rs),
  la modulation linéaire entre les points horaires s'annule en moyenne
  sur 24 h. Le test du volume journalier reste donc identique. Les temps
  à débit constant ne donnent pas l'heure de rupture du profil modulé.

## Reproduction

Avec le [corpus complet et son manifeste](nominations.md#reproduction),
exécuter depuis la racine du dépôt les commandes suivantes.

```sh
python3 -B scripts/r08-4197/test_inventory.py "$DAT"
python3 -B scripts/r08-4197/inventory.py "$DAT" > "$OUT/inventory.json"
```

Le [lecteur](inventory.py) publie les 16 identifiants indécis et les cas
encadrant le seuil. Les [tests](test_inventory.py) contrôlent notamment
les onze gaz purs, la monotonie et l'effet d'un plafond abaissé.
Aucune intégration temporelle ni vérification globale de pression.
Attribution et licence GasLib dans la [fiche A/B](README.md).
