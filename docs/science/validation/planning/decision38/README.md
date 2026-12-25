# C12 · Régler la pression avant la station 5 sur GasLib-582

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

**À prix constant, la hausse temporaire à 48,25 bar réduit la dépense
simulée de 37,74 € en 24 h au pas de 300 s.** Si le gaz acheté entre
3 h et 9 h coûte deux centimes de plus par kg, le maintien à 48 bar
devient moins cher de 2,81 €. Dans les deux cas, le stock final est
le même dans chacune des 278 conduites. Les hausses à 48,5 et 49 bar
échouent au contrôle numérique et restent hors classement.
Au pas de 150 s avec les paramètres ordinaires, le contrôle du bilan
écarte également la hausse à 48,25 bar. Un second calcul au même pas,
avec une tolérance de Newton plus stricte, passe le bilan et retrouve
les deux préférences tarifaires au centime près.

## Question

Le [premier essai C12](../../nominations/c12-day582/cout.md) déplaçait la
demande entre deux sorties. Les mêmes clients ne recevaient donc pas les
mêmes débits à chaque instant. Ici, tous les soutirages restent ceux de
`cold_3104`. La station 5 aspire toujours 64 kg/s. Le régulateur 21 en
amont abaisse la pression avant cette compression. Si on réduit
temporairement cette détente, la machine a moins de travail à fournir.
Il faut aussi remplir les conduites à l’aspiration, puis revenir à la
consigne initiale. Quelle dépense reste après cette restitution ?

Le [protocole initial](protocole.json) et le [barème fictif](hypothese.json)
précèdent le premier essai. Après son refus, le
[complément](variantes.json) fixe deux hausses moindres et un contrôle
de sensibilité. Cette recherche en deux temps est exploratoire.

| Consigne de sortie du régulateur 21, bar absolus | 0 h | 3 h | 6 h | 9 h | 12 h | 24 h |
|---|---:|---:|---:|---:|---:|---:|
| Maintien, `hold` | 48 | 48 | 48 | 48 | 48 | 48 |
| Premier essai, `raise` | 48 | 48 | 49 | 49 | 48 | 48 |
| Deuxième essai, `half` | 48 | 48 | 48,5 | 48,5 | 48 | 48 |
| Troisième essai, `quarter` | 48 | 48 | 48,25 | 48,25 | 48 | 48 |

Les transitions sont linéaires. Les quatre trajectoires partent du
[même état stationnaire calculé](../../nominations/c12-582/README.md)
sur le réseau public. L’ancre `source_28` à 83,9 bar fournit l’appoint
de combustible et la variation de stock. Sa nomination de débit reste
libre. La configuration, le gaz, l’import, le modèle et les limites
sont ceux de la [journée C12](../../nominations/c12-day582/README.md).
Le régulateur et le compresseur font partie d’une boucle de circulation
imposée par les commandes du banc. Le besoin de maintenir cette
circulation en exploitation n’est pas établi.

## Conditions d’une décision

Le [lecteur](decision582.py) reprend le contrôle C12 sur les XML et les
journaux complets, avec une consigne de régulation interpolée à chaque
instant. La grille principale comporte 288 pas Euler implicite de 300 s.
La pression à la sortie du régulateur doit suivre la consigne à 1 Pa
près. La station 5 reste en compression sur `config_2` et
`compressor_1`, avec énergie et combustible positifs et sans violation
de limite. Les trois circulations indéterminées dans les liaisons sans
perte 61, 71 et 73 restent fixées à zéro et signalées.

* Chaque paire doit partager les trois premières heures de calcul, état
  et débits inclus. Le lecteur rapproche les débits de chaque sortie
  de leur consigne puis entre trajectoires à 10⁻⁸ kg/s près. Il contrôle
  l’écart par sortie et par heure à 10⁻⁶ kg près et conserve la limite
  C12 de 10⁻⁴ kg par sortie sur 24 h. Les intégrales utilisent la valeur
  de fin de pas pendant tout le pas.
* Le stock des 278 conduites est recalculé avec la géométrie des XML et
  les densités transitoires du moteur. Le bilan externe `entrées −
  livraisons − combustible − variation du stock` doit tenir à 10⁻⁴ kg
  et le défaut cumulé final du solveur à 10⁻⁷ kg. Chaque clôture doit
  atteindre au moins son ouverture en kg et en MWh PCS, avant arrondi,
  avec une variation d’au plus 1 kg. Les stocks de clôture des deux
  plans doivent concorder à 10⁻⁸ en relatif en masse et en énergie.
  L’écart maximal de masse par conduite à la clôture est aussi rapporté.
* Le gaz H est homogène, immuable, initialement présent dans toutes les
  conduites et commun à toutes les entrées. Le moteur calcule pour
  cette recette un PCS de 54,28006490 MJ/kg et un PCI de
  48,85402561 MJ/kg, combustion à 0 °C. Ainsi, chaque masse multipliée
  par le même PCS donne son énergie brute. Le contrôle énergétique est
  dépendant du contrôle massique. La puissance d’entrée de l’entraînement
  utilise le PCI. Aucun changement de composition ni suivi des origines
  C04 n’est testé.
* Le compte global achète toutes les entrées à 0,50 €/kg et retranche la
  variation de stock valorisée à 0,50 €/kg. Le combustible est déjà
  payé aux entrées. L’électricité vaut 75 €/MWh et sa consommation
  vérifiée est nulle. Les frais d’exploitation valent 0 € sur chaque
  plan. Le poste `raise` du fichier s’applique à chacune des trois
  hausses. Les prix et charges sont hypothétiques. Un écart absolu
  inférieur ou égal à deux tolérances de bilan externe multipliées par
  le plus élevé des prix massiques laisse la décision ouverte.
  Ce seuil ne mesure pas l’incertitude de terrain.

## Résultats au pas de 300 s

Le [rapport de la paire recevable](quarter300.json) détaille les deux
comptes, les bilans et les empreintes des journaux. Les quatre calculs
ont atteint 24 h. Le défaut final du solveur écarte les deux plus hautes
consignes, même si le combustible simulé y est moindre.

| Pic en bar absolus | Défaut final du solveur (kg) | Combustible (kg) | Durée du calcul (s) | Pic mémoire (Kio) | Verdict |
|---:|---:|---:|---:|---:|---|
| 48 | +3,812 × 10⁻⁸ | 36 173,081 | 44,55 | 14 752 | Référence |
| 49 | +1,454 × 10⁻⁷ | 35 874,020 | 42,82 | 14 756 | Refus |
| 48,5 | +1,309 × 10⁻⁷ | 36 022,600 | 39,50 | 14 896 | Refus |
| 48,25 | +9,014 × 10⁻⁸ | 36 097,598 | 40,10 | 14 892 | Recevable |

Les durées couvrent l’intégration et l’écriture des pas, hors démarrage,
compilation et audit. Les simulations ont été exécutées successivement
dans Docker avec un quota de deux CPU sans affinité. Les empreintes SHA-256
des seules lignes de pas des deux refus sont les suivantes.

* 49 bar, `6aa3c51136c147c9fc62189c5a5ca58f4687081ac599133cb82148f128c048c8`.
* 48,5 bar, `a35b5aa101c4cf05101d4e35feff49e0e2fe3a53b38022bf9b81b44d773e6306`.

Sur les deux trajectoires recevables, les 129 sorties incluent 24 clients
à débit positif et la sortie isolée à débit nul. Les 37 152 comparaisons
de débit et les 3 096 comparaisons horaires ne montrent aucun écart.
La marge minimale sur les pressions nominées est de 31 325 Pa à
`source_28` dans les deux cas. À 9 h, la hausse a ajouté 2 084,535 kg
au stock d’ouverture. Cette accumulation temporaire disparaît avant la
fin du calcul.

| Grandeur sur 24 h | Maintien | Hausse à 48,25 bar |
|---|---:|---:|
| Masse livrée (kg) | 32 953 709,328 | 32 953 709,328 |
| Énergie livrée (MWh PCS) | 496 869,300 | 496 869,300 |
| Stock initial et final à 0,001 kg près (kg) | 34 407 707,096 | 34 407 707,096 |
| Stock initial et final (MWh PCS) | 518 792,382 | 518 792,382 |
| Travail à l’arbre (MWh) | 131,558 | 131,203 |
| Consommation de l’entraînement (MWh PCI) | 490,889 | 489,865 |
| Achats (kg) | 32 989 882,409 | 32 989 806,926 |
| Dépense nette à prix constant (€) | 16 494 941,20 | 16 494 903,46 |

La variation du stock est de +3,73 × 10⁻⁸ kg dans les deux cas. La
correction de clôture vaut donc environ 1,86 × 10⁻⁸ € par plan. La
baisse des achats de 75,484 kg provient de la réduction du combustible.
À prix constant, des frais supplémentaires supérieurs à 37,74 € environ
sur la manœuvre suffiraient à inverser la préférence.

### Sensibilité au prix pendant la montée et le palier

Après les mesures, le [second scénario fictif](sensibilite.json) ajoute
0,02 €/kg à toutes les injections entre 3 h et 9 h. Il porte sur les
72 pas qui finissent après 3 h et au plus tard à 9 h. Leurs achats
passent de 8 247 470,602 à 8 249 498,023 kg. La hausse de pression exige
alors **2 027,421 kg d’achats supplémentaires pendant les heures chères**,
malgré le moindre total journalier. Le supplément tarifaire d’équilibre
est de 37,74175 / 2 027,42056, soit environ 0,018616 €/kg.
À deux centimes, le surcoût différentiel de 40,55 € dépasse l’économie
de combustible et le maintien l’emporte. Ces prix ne représentent
aucun marché observé.

Cette comparaison porte sur deux réglages manuels recevables dans une
boucle imposée, avec une seule cellule par conduite. Les pressions et
contraintes sont vérifiées aux pas observés. Il manque notamment une
valorisation des usages amont, des coûts de manœuvre observés et une
justification de la circulation imposée. L’essai ne fournit ni coût C09
par client, ni optimum, ni consigne d’exploitation. La comparaison
sur 24 h ne remplace pas l’essai de renomination sur deux journées C10.

## Que montre le pas de 150 s ?

Le [rejeu à 150 s](quarter150.json) donne un écart de combustible brut de
75,483530 kg, contre 75,483505 kg à 300 s. Les livraisons coïncident et
les stocks terminaux sont encore identiques conduite par conduite.
Le maintien termine avec un défaut de −3,622 × 10⁻⁸ kg. La hausse atteint
+1,016111 × 10⁻⁷ kg, soit 1,61 % de plus que le seuil. Le lecteur
conserve le **refus à 150 s** et laisse les coûts indisponibles pour
cette paire, malgré la proximité des résultats physiques.

### Diagnostic du bilan

Le [second calcul](oracle582.py) reprend les nombres binaires des mêmes
journaux, avec une arithmétique décimale à 75 chiffres et la géométrie
XML. Il forme la différence de densité finale et initiale à chaque port
avant de multiplier par le demi-volume. Cela évite de soustraire
directement deux stocks proches de 34 millions de kg. Soit ΔS cette
variation, Q l’intégrale des débits entrants moins sortants de toutes les
conduites et E celle des injections nettes diminuées du combustible.
Les trois grandeurs sont en kg. Le [résultat](oracle150.json) sépare les
deux contributions au défaut ΔS − E.

| Défaut sur la variante à 48,25 bar | kg |
|---|---:|
| Somme précise des erreurs de pas publiées (`math.fsum`) | +1,01611116 × 10⁻⁷ |
| Cellules, ΔS − Q | +1,00483636 × 10⁻⁷ |
| Nœuds, Q − E | −4,44984172 × 10⁻¹⁰ |
| Total recalculé, ΔS − E | +1,00038651 × 10⁻⁷ |

L’écart entre les flux nets publiés et recalculés représente environ
1,57 × 10⁻⁹ kg. La sommation précise des erreurs de pas seule change
le résultat de moins de 10⁻²¹ kg. Même après recalcul des frontières,
le défaut reste légèrement supérieur à 10⁻⁷ kg. Les cellules dominent
le résidu. Le diagnostic utilise les mêmes pressions, débits et densités
que le solveur et ne permet pas d’isoler toutes les causes de cet écart.

### Un nouveau calcul à 150 s

Le [nouveau rejeu](quarterstrict.json) resserre uniquement la tolérance
relative du solveur transitoire, de 10⁻⁸ à 10⁻¹² pour les deux trajectoires.
Le seuil de bilan reste fixé à 10⁻⁷ kg. Les deux calculs couvrent 576 pas.
Ils retrouvent les mêmes 129 services de sortie à chaque instant et une
différence de 75,483529 kg de combustible. Pour le maintien puis pour la
hausse, les intégrations prennent respectivement 103,23 et 95,23 s.

| Contrôle à 150 s | Maintien | Hausse à 48,25 bar |
|---|---:|---:|
| Défaut final du solveur (kg) | −1,96965 × 10⁻⁸ | −2,53048 × 10⁻⁸ |
| [Défaut indépendant](oraclestrict.json) (kg) | −2,12690 × 10⁻⁸ | −2,68772 × 10⁻⁸ |
| Variation du stock global C12 (kg) | 0 | 0 |
| Somme des variations par conduite à partir des densités (kg) | −7,98 × 10⁻¹⁰ | −1,77 × 10⁻⁹ |

À cette échelle, deux stocks globaux successifs représentables en double
précision sont espacés de 7,45 × 10⁻⁹ kg. Le contrôle préétabli sur les
totaux avant arrondi donne l’égalité en masse et en énergie. Le diagnostic
différentiel voit deux faibles baisses, inférieures à cette résolution
et aux défauts de bilan. Il serait donc excessif de garantir une absence
absolue de vidange à cette précision. Les deux baisses vaudraient moins
de 10⁻⁹ € chacune au prix du banc.

Ce rejeu donne un avantage de 37,741764 € à la hausse au tarif constant
et de 2,811885 € au maintien avec la majoration. Il confirme le sens du
choix pour ces deux hypothèses. Le pas et la tolérance ont tous deux
changé entre les deux paires recevables. Ce rapprochement ne démontre
pas un ordre de convergence.

## Reproduction

Utiliser les [données publiques et le journal stationnaire C12](../../nominations/c12-582/README.md#reproduction-et-provenance).
Depuis une copie de travail jetable à la racine du dépôt, générer un
exemple distinct à partir du programme C12. Le [correctif](decision38.patch)
ajoute la commande du régulateur et les pouvoirs calorifiques au banc.
Le programme C12 de référence reste intact.

```sh
lot=docs/science/validation/planning/decision38
examples=back/crates/gazflow-io/examples
test ! -e "$examples/decision38.rs" || exit 1
patch -s -o - "$examples/c12_day_582.rs" < "$lot/decision38.patch" > "$examples/decision38.rs"
sha256sum "$examples/decision38.rs"
python3 -B -m unittest discover -s "$lot" -v
```

L’empreinte SHA-256 du programme obtenu est
`43121c2cc715bf7c0bd69d19280e5b640c6192cf49a291fadac922252c07639f`.
Dans le conteneur backend limité à deux CPU, depuis `/app/back`, placer
le journal stationnaire dans un répertoire neuf monté sur `/evidence`.

```sh
set -eu
cargo build --locked --release -p gazflow-io --example decision38
for test_case in hold raise half quarter; do
  target/release/examples/decision38 /evidence/c12-582.jsonl "$test_case" \
    > "/evidence/$test_case.jsonl"
done
```

Depuis la racine du dépôt, remplacer `evidence` par son chemin hôte.
Le code 0 livre une décision sous les hypothèses fournies. Le code 1
conserve le refus ou une indécision. Le code 2 signale des pièces
inexploitables. Les fichiers XML, les journaux et le binaire restent
hors dépôt.

```sh
evidence=/evidence
for v in raise half quarter; do
  rc=0
  python3 -B "$lot/decision582.py" "$evidence/c12-582.jsonl" back/dat \
    "$evidence/hold.jsonl" "$evidence/$v.jsonl" "$v" \
    --tariff "$lot/hypothese.json" --premium "$lot/sensibilite.json" > "$evidence/${v}300.json" || rc=$?
  test "$rc" -le 1 || exit "$rc"
done
```

Pour l’essai de sensibilité, rejouer dans le même conteneur le maintien
et la première variante de repli recevable au pas de 300 s.

```sh
for test_case in hold quarter; do
  target/release/examples/decision38 /evidence/c12-582.jsonl "$test_case" 150 \
    > "/evidence/${test_case}150.jsonl"
done
```

Puis, sur l’hôte, refaire le contrôle avec 576 pas attendus.

```sh
python3 -B "$lot/decision582.py" "$evidence/c12-582.jsonl" back/dat \
  "$evidence/hold150.jsonl" "$evidence/quarter150.jsonl" quarter --step 150 \
  --tariff "$lot/hypothese.json" --premium "$lot/sensibilite.json" > "$evidence/quarter150.json"
```

La première campagne de maintien et de hausse à 49 bar a utilisé le
programme avant ajout des variantes de repli et du pas de 150 s.
Le programme fourni réunit ces commandes. Les empreintes de protocole
et les contrôles du calendrier distinguent les essais. Comparer les
empreintes des seuls pas lors du rejeu, les durées, la mémoire et le
journal stationnaire pouvant changer.

Pour recalculer la décomposition du défaut à partir du rapport produit
localement, avec le même jeu de journaux et les XML contrôlés, lancer
depuis la racine du dépôt.

```sh
python3 -B "$lot/oracle582.py" "$evidence/quarter150.json" back/dat \
  "$evidence/hold150.jsonl" "$evidence/quarter150.jsonl"
```

### Rejouer avec la tolérance de Newton resserrée

Le [troisième protocole](newton.json) conserve le départ, les deux
commandes et les seuils de décision. Seule la tolérance relative de
Newton en transitoire passe de 10⁻⁸ à 10⁻¹². La tolérance de continuité
reste à 10⁻¹². Dans la copie jetable, générer le second exemple depuis
le premier.

```sh
test ! -e "$examples/decision38_strict.rs" || exit 1
patch -s -o - "$examples/decision38.rs" < "$lot/newton.patch" > "$examples/decision38_strict.rs"
```

Dans le conteneur depuis `/app/back`, employer les mêmes données.

```sh
cargo build --locked --release -p gazflow-io --example decision38_strict
for test_case in hold quarter; do
  target/release/examples/decision38_strict /evidence/c12-582.jsonl "$test_case" 150 \
    > "/evidence/${test_case}strict.jsonl"
done
```

Sur l’hôte, les options du lecteur distinguent ce contrôle du précédent.

```sh
python3 -B "$lot/decision582.py" "$evidence/c12-582.jsonl" back/dat \
  "$evidence/holdstrict.jsonl" "$evidence/quarterstrict.jsonl" quarter --step 150 --strict \
  --tariff "$lot/hypothese.json" --premium "$lot/sensibilite.json" > "$evidence/quarterstrict.json"
python3 -B "$lot/oracle582.py" "$evidence/quarterstrict.json" back/dat \
  "$evidence/holdstrict.jsonl" "$evidence/quarterstrict.jsonl"
```
