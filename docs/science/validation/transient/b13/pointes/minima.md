# Une sortie horaire suffit-elle pour contrôler le stock minimal ?

Sur la rampe de 10 %, le stock minimal lu aux heures rondes dépasse de **1 119 kg**
le minimum de la même trajectoire à 75 s. Le pas adaptatif réduit ce manque
d’information mais, avant toute réduction des sorties, son minimum reste
**182 kg** au-dessus de celui à 75 s. Un second calcul avec une date
supplémentaire ramène cet écart à **1,19 kg**. Ces comparaisons portent sur des
calculs du même modèle. Aucune valeur n’est une mesure physique du stock.

[Protocole des 28 calculs](campagne/README.md) · [Données des minima](extrema_pointes.json) · [Recalculs ciblés](cibles.json) · [Bilan des pas acceptés](../../../../model/07-numerics.md#pression-et-stock-en-fin-de-pas)

## Séparer les sources d’écart

On reprend les quatre rampes GasLib-135, avec les 29 stations en dérivation forcée.
Toutes les grilles comportent les 24 heures rondes de 1 h à 24 h. Le relevé
initial manque dans les échantillons du banc. On limite donc **tous** les
minima au même intervalle fermé de 3 600 à 86 400 s. Aucune interpolation
n’intervient dans les valeurs de stock ou de pression comparées.

1. **Réduction des sorties.** Sur le même calcul à 75 s, soustraire le minimum
   de toutes les fins de pas au minimum des 24 sorties horaires. L’écart est
   positif ou nul. Pour la pression, le faire séparément à chaque nœud
   et garder la plus forte différence. Cette différence ne mesure pas un
   dépassement de borne.
2. **Changement de grille.** Comparer les minima des séries complètes, chaque
   grille gardant ses propres dates. Les écarts incluent l’erreur d’intégration
   et l’échantillonnage. La grille à 150 s contrôle la sensibilité de la
   référence à 75 s. L’adaptatif utilise le premier passage mesuré à 1 800/15 s.

| Hausse | Pression masquée par les sorties horaires (Pa) | Stock masqué (kg) | Minimum à 150 s moins minimum à 75 s (kg) | Minimum adaptatif moins minimum à 75 s (kg) |
|---|---:|---:|---:|---:|
| 0,01 % | 0,133 | 1,431 | +0,001 | +0,203 |
| 1 % | 12,980 | 139,641 | +0,304 | +21,522 |
| 5 % | 70,161 | 631,772 | −0,037 | +104,940 |
| 10 % | 176,777 | 1 119,186 | +1,428 | +182,472 |

À 10 %, le nœud le plus sensible à la réduction est `sink_99`, avec un creux
à 69 975 s contre 68 400 s aux heures rondes. Le stock atteint son minimum
à 78 075 s sur la référence à 75 s et à 78 512,22 s sur le calcul adaptatif.
Le seuil B13 de 10 kg s’applique aux écarts **à dates communes**. Un bon
accord à midi et aux autres heures ne garantit donc pas la précision du creux.

## Recalculer près du creux

Essai exploratoire conçu après lecture de la première campagne. L’algorithme
choisit la date sur la seule trajectoire adaptative. Il repère le plus petit
stock, vérifie qu’il est strictement encadré par deux stocks supérieurs puis
ajuste un polynôme du second degré aux trois couples temps et stock, en
respectant les pas inégaux. Il arrondit l’abscisse du sommet à la seconde
et refuse un instant à moins de 15 s d’une fin de pas existante.

Le second passage repart du début et ajoute une date à la rampe linéaire
avec la valeur exacte du profil imposé à cet instant. Il garde les 24 dates
horaires. **Seul le stock recalculé est retenu.** L’ajout peut modifier les pas
ultérieurs. Sur les quatre cas, la date ajoutée devient le minimum observé.

| Hausse | Date ajoutée (s) | Pas acceptés | Minimum recalculé moins minimum à 75 s (kg) | Plus grand écart horaire (kg) | Simulation supplémentaire (s) |
|---|---:|---:|---:|---:|---:|
| 0,01 % | 77 898 | 49 | −0,004 | 0,010 | 1,824 |
| 1 % | 77 915 | 62 | −0,613 | 0,770 | 4,484 |
| 5 % | 77 977 | 77 | −1,004 | 2,565 | 5,321 |
| 10 % | 78 050 | 88 | +1,188 | 8,442 | 7,104 |

Les durées supplémentaires sont des passages uniques sur poste partagé.
À 10 %, le premier passage mesuré et la seconde simulation totalisent **15,86 s**,
hors chargement et export. Les quatre bilans finaux restent sous 0,025 g
en valeur absolue. Aux dates communes, les écarts maximaux face au pas de
75 s sont inférieurs à 1,32 Pa, 0,000086 kg/s et 8,45 kg. Les écarts de
l’ordre du kilogramme au creux sont comparables à la sensibilité de la
référence. Ils ne constituent pas une borne d’erreur.

La démarche suppose un voisinage régulier. Éviter cet ajustement près d’un
saut, d’une commutation, d’un palier ou de creux concurrents. Un autre minimum
peut être absent de toutes les observations. Le réglage par défaut reste
inchangé. Pour une décision sensible, raffiner la grille et comparer aussi les
instants et les valeurs des extrema.

## Reproduire

Rejouer la [campagne initiale](campagne/reproduction.md). Depuis ce dossier,
définir `first` comme son répertoire de résultats. Préparer un autre répertoire
`second` suivant les mêmes instructions jusqu’à la création de `d14-proof.rs`
et la copie des scripts. Avant de lancer le conteneur de ce second passage,
exécuter les commandes suivantes avec des chemins absolus.

```sh
python3 -B extrema_pointes.py "$first/runs" > "$first/minima.json"
python3 -B cibler.py "$first/runs" > "$second/cibles.json"
patch --fuzz=0 -p1 -d "$second" < cibler.patch
```

Reprendre les étapes de compilation et de calcul avec `out="$second"`.
La variante exécute seulement quatre calculs. Relire ensuite les deux jeux.

```sh
python3 -B controle_cible.py "$first/runs" "$second/runs" > "$second/comparaison.json"
```

[Lecture des minima](extrema_pointes.py) · [Choix de la date](cibler.py) · [Modification du banc](cibler.patch) · [Comparaison](controle_cible.py)

## Repérer une date à examiner dans son propre fichier

Pour un [calcul local](../../../../../quickstart.md#calculer-en-ligne-de-commande)
sur un profil régulier, conserver toutes les fins de pas. Lancer depuis ce dossier
`python3 -B cibler.py resultat.json`. Le script refuse un calcul interrompu,
un stock incomplet et un minimum non encadré. Il propose seulement une date
en secondes depuis le début. Vérifier la régularité des sollicitations et les
contraintes du solveur avant de l’ajouter à `request.output_times_s` dans une
copie du fichier de calcul. Conserver les dates antérieures, trier la liste,
relancer le moteur et comparer les deux résultats. La garde de 15 s utilisée
ici correspond à cette expérience. Elle ne garantit pas la faisabilité pour
un autre pas minimal. [Tests du sélecteur](test_cibler.py)
