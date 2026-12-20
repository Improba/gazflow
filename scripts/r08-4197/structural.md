# R08 · Coupures imposées par les données

**La sortie 178 suffit à écarter toute sélection CDF complète pour
`hot_2476` si l’on applique à la lettre les dérivations déclarées.**
La conclusion porte sur les fichiers et cette interprétation. Elle ne
suppose aucune commande de N12 et aucun calcul de pression.

1. L’unique liaison incidente à `sink_178` dans le réseau est
   `controlValve_28`, de `sink_112` vers `sink_178`. La nomination impose
   un soutirage de 855,740463203 m³ normaux/h. En régime stationnaire,
   avec une densité normale strictement positive et sans autre injection,
   le débit massique du 28 doit être strictement positif.
2. Le groupe `dG_42` ne propose que `dG_42_d_1`, avec
   `value="1" mode="bypass"` pour le 28. La
   [règle de sélection GasLib](https://gaslib.zib.de/documentation.html)
   exige une décision par groupe. Le
   [schéma des décisions, page 167](https://gaslib.zib.de/download/schemaDocumentation.pdf#page=167)
   fixe le mode lorsqu’il est renseigné.
3. Le 28 porte `internalBypassRequired="0"`. Le
   [schéma du réseau, page 90](https://gaslib.zib.de/download/schemaDocumentation.pdf#page=90)
   exclut alors la dérivation interne. Retirer le 28 isole la sortie,
   même si toutes les autres liaisons sont disponibles dans les deux sens.
   Une dérivation externe ne peut donc pas la desservir.

Le [lecteur de commandes GazFlow](../../back/crates/gazflow-io/src/v2/gaslib/decisions.rs)
n’énumère une dérivation interne que lorsqu’elle est déclarée. Si une autre
interprétation autorise implicitement une liaison idéale sur le 28, ou si
l’on autorise la régulation active à la place du mode imposé, ce certificat
ne s’applique plus. Aucune conclusion de faisabilité physique générale ne
s’ensuit. Le résultat reste valable même en laissant de côté l’identifiant
absent `valve_22` de `dG_191`.

La [vérification des 2 859 nominations](nominations.md) étend les deux coupures à tout le corpus épinglé.

## Une deuxième dérivation imposée

Les fermetures 413, 421 et 422 des groupes `dG_389`, `dG_395` et
`dG_396` laissent un groupe de 29 nœuds alimenté exclusivement par le
110. Les sorties 10, 929, 930 et 931 demandent ensemble 1 008,8973 m³
normaux/h, sans aucune injection dans le groupe. Le 110 doit débiter.
Là aussi, `dG_43` impose une dérivation, le réseau exclut une dérivation
interne et aucun autre chemin d’alimentation ne subsiste. Les deux
coupures suffisent chacune à exclure le modèle strict. L’audit repère
en tout 40 régulateurs devant débiter en sens direct sous les fermetures
retenues. Cette recherche de conditions nécessaires n’est pas exhaustive.

## Une décision exclue même si les dérivations sont réinterprétées

La vanne 375 appartient à `dG_36`. Le lecteur coupe provisoirement la
375 et les régulateurs 52 et 84, en conservant toutes les liaisons sauf
les fermetures communes à toutes les options de chaque groupe. Il
reconstruit la composante de `innode_3137` puis réénumère ses **sept**
liaisons de frontière dans le réseau complet.

* La vanne 371 et les régulateurs 23, 38 et 50 sont fermés par les
  groupes 13, 41, 38 et 8.
* Les 52 et 84 sont orientés vers l’extérieur et ne disposent pas de
  dérivation interne. En service, ils ne peuvent pas alimenter cette
  zone en sens inverse.
* La dernière liaison est la 375, de `innode_3137` vers `sink_89`.

Les 66 nœuds de cette zone comprennent quatre sources à nomination nulle
et six sorties à débit non nul, toutes en soutirage. Les sorties 253,
326, 546, 696, 699 et 700 demandent 36 143,737697747 m³ normaux/h au
total. En régime stationnaire sans injection supplémentaire, la somme
des bilans impose donc **la décision ouverte `dG_36_d_1` et un débit de
`sink_89` vers `innode_3137`**. La décision fermée `dG_36_d_2` est exclue.
Cette condition ne dépend pas des groupes de dérivation 42 et 43. Elle
n’implique aucune hypothèse de densité commune.

Même si l’on autorisait le débit inverse brut des deux régulateurs, leur
`flowMin` de −0,001 millier de m³ normaux/h limiterait chacun à 1 m³
normal/h en retour. Pour alimenter la zone sans le 375, le rapport entre
la plus grande densité normale d’entrée et la plus petite aux soutirages
devrait alors atteindre au moins 18 071,8688488735. Cette borne découle
de la conservation de masse. Elle ne postule aucune densité du mélange.

## Audit reproductible

Le [lecteur](structural.py) vérifie les empreintes des trois XML
[GasLib-4197 v1](https://gaslib.zib.de/data.html). Il cherche des coupures
à une entrée parmi tous les régulateurs, d’abord sur la topologie entière,
puis après retrait des seules liaisons fermées dans toutes les options de
leur groupe. Une zone est retenue si elle est sans source, sans nomination
inversée, sans station de compression et comporte un soutirage strictement
positif. Le lecteur réénumère la frontière sur le réseau complet. Il
publie les groupes de fermeture utilisés et les nominations décimales
exactes. Seul leur signe intervient dans le raisonnement massique.

```sh
python3 -B scripts/r08-4197/structural.py "$DAT"
python3 -B scripts/r08-4197/test_structural.py "$DAT"
```

Le retour 0 signifie que l’audit a abouti. `mandatory_forward` fournit
des conditions nécessaires sur les débits. `strict_bypass_conflicts`
signale les conflits avec une dérivation imposée. L’absence de témoin ne
prouve aucune faisabilité. Les tests ajoutent notamment une liaison en
parallèle ou retirent la demande et vérifient que le témoin disparaît.
Attribution et licence dans la [fiche A/B](README.md).
