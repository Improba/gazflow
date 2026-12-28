# GasLib-4197, pas de temps, classes et coût du transport

## Protocole

Le [plan](../../../../../plans/calculs-61-66.md) précède les essais.
La [règle de sélection](../../../../model/raffinement61.md) utilise
uniquement le permanent. La nomination chaude 1590 a servi à son choix.
La 2476 est réservée au transfert de cette règle. Les deux nominations
sont connues du projet et portent sur le même réseau public. Les commandes,
les compositions de substitution et les rampes restent des hypothèses
d'étude. Ces journées ne donnent pas accès aux pressions d'un réseau réel.

Pour chaque nomination, garder le calendrier initial du lot 55. Comparer
deux pas maximaux de 75 et 37,5 s en stockage à relaxation thermique,
avec un plafond au quart sur les 300 premières secondes. Garder les
classes à 0,001, affinées à 0,0001 sur les conduites retenues. Sur la
grille de 75 s, refaire le calcul en imposant 0,0001 partout. Le nombre
de parcelles par conduite reste limité à 8 192. Ces deux contrastes
isolent respectivement la sensibilité au pas et à la largeur des classes.

Après la première paire 1590, le plan ajoute un second contrôle temporel
avec un plafond au seizième pendant les mêmes 300 s. Les exécutions
initiales restent dans le rapport. Le contrôle aux classes uniformes ne
porte que sur le plafond au quart.

Le [contrôle](campagne.py) relit les empreintes des données, du permanent
et du calendrier, les 23 284 contrôles initiaux, les plafonds de pas, les
pressions horaires de 4 197 nœuds, cinq débits à chaque pas et les compteurs
du moteur. Il reconstruit le graphe orienté depuis le XML et les durées
depuis le volume, les densités et le débit. Il vérifie le bilan sur tous
les pas avec un seuil de 10⁻⁷ kg. L'écart entre les stocks initial et
final inclut les flux aux frontières. La commande de ces journées reste
fixe, sans recherche de consigne.

Les [écarts de pression](sondes.py) doivent rester strictement sous 5 Pa
sur les 100 728 couples nœud-heure et sur les huit sondes aux dates
exactement communes. Les pas sans correspondant sont comptés et le plus
long intervalle entre observations est publié. Aucune interpolation.
Sur la sonde 1758, on relève aussi l'excursion signée la plus forte en
300 s et le premier dépassement observé de la demi-amplitude du calcul de
droite. La différence des intervalles de franchissement estime la résolution
temporelle disponible, sous hypothèse de passage unique. Un pic plus bref
que le pas peut échapper aux deux grilles.

## Journées à commandes fixes

Les [résultats complets](journees.json) distinguent trois expériences.
Chaque ligne indique les maxima absolus sur les nœuds aux heures rondes,
puis sur les sondes aux dates communes. La dernière colonne indique la
durée maximale entre deux dates communes aux sondes.

| Cas | Paramètre comparé | Réseau horaire, Pa | Sondes, Pa | Dates | Intervalle, s |
|---|---|---:|---:|---:|---:|
| 1590 | Largeur des classes à 75 s | 2,156 | 0,457 | 1 173 | 1 575 |
| 2476 | Largeur des classes à 75 s | 1,064 | 1,983 | 1 137 | 1 950 |
| 1590 | Temps, plafond au quart au départ | 3,384 | 11,007 | 337 | 3 600 |
| 2476 | Temps, plafond au quart au départ | 7,757 | 11,663 | 472 | 3 600 |
| 1590 | Temps, départ partagé et fenêtre de 2 h | 3,426 | 3,093 | 455 | 3 600 |
| 2476 | Temps, départ partagé et fenêtre de 2 h | 1,280 | 3,434 | 670 | 3 600 |

Sur 1590, les 270 conduites choisies donnent une durée de 1 109 s et
un pic de 528 856 Kio contre 3 592 s et 927 812 Kio à classes fines
partout. Sur 2476, les 268 conduites donnent 1 064 s et 541 184 Kio
contre 2 845 s et 955 872 Kio. Les temps proviennent de passages isolés
à un fil sur des CPU distincts. Aucune journée ne satisfait la cible
de 300 s. Les classes locales tiennent le seuil de 5 Pa sur ces deux
comparaisons. Le test temporel initial échoue dans les deux cas.

Sur 2476, le seul dépassement horaire du critère temporel se produit
à 2 h, avec un maximum au nœud 633. L'essai complémentaire à 2 km
fixe un même pas de 9,375 s sur les 300 premières secondes, puis impose
un plafond de 37,5 ou 18,75 s jusqu'à 2 h. Les plafonds globaux de
75 et 37,5 s s'appliquent ensuite. Les 32 premiers pas sont identiques
par construction. Les maxima aux sondes surviennent à 21 675 s et
18 075 s. Les journées durent 1 190 et 1 864 s sur 1590, 1 177 et
1 794 s sur 2476. La fenêtre répond à une observation de 2476 et exige
une validation sur d'autres cas. Elle ne démontre ni la convergence des
premiers pas ni l'accord aux classes fines dans cette nouvelle configuration.

Les quatre premiers calculs à classes automatiques utilisaient le sélecteur
de transport initial, avant le déplacement du budget CPU dans le lanceur.
Ils ont employé le même chemin indexé série. Les [mesures de performance](performance.json)
utilisent toutes la configuration explicite, à l'exception du profil historique.

## Les 300 premières secondes

Sur le témoin du lot 60, la sonde 1758 donne 51,033 Pa à 75 s,
contre 3,793 Pa au maximum horaire du réseau. Les deux programmes
initiaux avec plafond au quart laissent respectivement 11,007 et
11,663 Pa à 18,75 s sur cette même sonde. Les quatre départs à
4,6875 et 2,34375 s échouent à 2 km. La conduite 1002 impose environ
2,532 s par étage implicite, soit environ 8,646 s pour le pas TR-BDF2.
Le premier pas Euler à 4,6875 s est admissible et le suivant est
refusé. À 2,34375 s, le premier pas lui-même échoue. Le processus du
lanceur peut se terminer normalement en publiant un refus dans la trace.

Le [banc à 500 m](maillage.json) recalcule le permanent sur 10 493
mailles et vérifie l'équation de quantité de mouvement sur chacune.
Les deux grilles temporelles atteignent 300 s en 64 et 128 pas,
sans rejet. Le [contrôle](maillage.py) compare les 4 197 pressions
à 64 dates communes, soit 268 608 couples par nomination.

| Nomination | Écart maximal du réseau | Écart maximal aux huit sondes | Différence des excursions maximales sur 1758 |
|---|---:|---:|---:|
| 1590 | 2,786 Pa | 1,597 Pa | 0,00475 Pa |
| 2476 | 2,793 Pa | 1,689 Pa | 0,00454 Pa |

Le maximum du réseau apparaît dans les deux cas au puits 98 à 84,375 s.
La différence des dates de demi-amplitude sur 1758 est encadrée par
−2,344 et +4,688 s. Cette précision ne se transpose pas directement
aux mailles de 2 km. Sur les huit sondes, en comparant les exécutions
les plus fines en temps de chaque maillage, les écarts atteignent
4,811 et 84,467 Pa en pression absolue, 5,198 et 37,483 Pa en excursion
depuis le permanent propre à chaque maillage. Le permanent, la sélection
locale, le pas et la maille changent ensemble dans ce dernier contrôle.

## Sensibilité spatiale et pression de la poche

Sur les 300 premières secondes, imposer 32 pas de 9,375 s et la même
sélection de conduites que sur la maille de 500 m. Chaque permanent est
recalculé à sa propre résolution, de 4 292 à 35 307 mailles. Comparer les
4 197 nœuds à chaque pas. La première série utilise les [départs issus
du permanent](espace.json). Dans la seconde, le [lanceur](poche.patch)
reprend aux deux nœuds 4 et 3133 la [pression initiale de la poche](poche.json)
obtenue sur les mailles de 2 km, soit 5 522 808,490 Pa pour 1590 et
5 533 612,772 Pa pour 2476. Les autres pressions initiales restent
celles de chaque maillage.

Le [contrôle](espace.py) vérifie que le permanent avant cette modification
et la masse initiale sont inchangés à chaque résolution. La [poche](../convergence58/README.md)
ne porte aucun stock. Ses deux nœuds sont reliés par une résistance et
alimentent deux régulateurs à débit nul. La pression initiale commune
reste sous les deux seuils d'ouverture et dans les bornes nodales.
À chaque pas, vérifier les débits nuls, l'égalité des deux pressions,
l'absence de remontée et la borne issue des pressions aval. La colonne
`modes_changed` compare les régimes des permanents avant intervention.

| Cas | Mailles comparées, m | Écart absolu initialement observé, Pa | Écart absolu à poche commune, Pa | Écart d'excursion à poche commune, Pa |
|---|---|---:|---:|---:|
| 1590 | 2 000 et 1 000 | 57,419 | 57,419 | 2,840 |
| 1590 | 1 000 et 500 | 6,369 | 6,369 | 0,764 |
| 1590 | 500 et 250 | 12,733 | 4,854 | 0,664 |
| 1590 | 250 et 125 | 10,980 | 2,592 | 0,165 |
| 2476 | 2 000 et 1 000 | 84,670 | 46,292 | 2,983 |
| 2476 | 1 000 et 500 | 6,510 | 6,510 | 0,822 |
| 2476 | 500 et 250 | 100,418 | 4,993 | 0,610 |
| 2476 | 250 et 125 | 2,525 | 0,911 | 0,152 |

Fixer la mémoire de pression de la poche rend les maxima décroissants
sur ces cinq grilles sans exclure de nœuds. À 500 contre 250 m, la marge
du second cas demeure inférieure à 0,01 Pa. Le choix du départ constitue
une expérience de sensibilité. La pression réelle d'une telle poche
dépend de son histoire et reste inconnue ici. Ce réglage n'est pas
activé dans les études ordinaires.

## Témoin de performance

Le programme de cette épreuve est différent. Reprendre la pression finale
réglée au lot 60, sa sélection explicite de 120 conduites et le pas maximal
de 75 s sans plafond de départ. Le [contrôle](performance.py) exige la
même empreinte de journée que l'archive, sauf durée et mémoire. Le profil
détaillé porte sur le moteur `3c6fa3e8`. Les autres passages emploient un
même exécutable avec trois choix de [transport](../../../../model/transport63.md).
Les temps de phases englobent leurs sous-appels. Par exemple `mix`
inclut `forward`, et `advance` couvre des appels extérieurs à `transport`.
Les temps du profil incluent le coût de son instrumentation.

## Reproduire les essais

Dans deux copies de travail jetables, préparer `front60.rs` selon la
[recette précédente](../pilotage60/README.md#reproduire). Utiliser
`3c6fa3e8` pour le profil détaillé. Depuis la racine de cette copie,
appliquer le correctif historique, puis renommer le lanceur si nécessaire.

```bash
d=docs/science/validation/transient/c05
e=back/crates/gazflow-io/examples
patch --fuzz=0 -p1 < "$recettes/calcul66/profil.patch"
test -f "$e/profil63.rs" || mv "$e/front60.rs" "$e/profil63.rs"
```

Dans la copie courante, préparer le lanceur des trois modes.

```bash
d=docs/science/validation/transient/c05
e=back/crates/gazflow-io/examples
patch --fuzz=0 --output="$e/calcul66.rs" "$e/front60.rs" < "$d/calcul66/calcul.patch"
chmod 644 "$e/calcul66.rs"
patch --fuzz=0 --output="$e/maille66.rs" "$e/calcul66.rs" < "$d/calcul66/maille.patch"
chmod 644 "$e/maille66.rs"
patch --fuzz=0 --output="$e/poche66.rs" "$e/maille66.rs" < "$d/calcul66/poche.patch"
chmod 644 "$e/poche66.rs"
```

Le chemin `recettes` désigne le répertoire `c05` courant contenant les
deux correctifs. Depuis `/app/back` dans chaque conteneur de validation,
compiler en choisissant `nom=profil63`, `nom=calcul66`, `nom=maille66`
ou `nom=poche66`. Préserver le
[budget CPU](../../../../../testing/cpu-budget.md) et monter les données
GasLib dans `dat`. Le dossier `/evidence/historique` contient les journées
du lot 60, les témoins `milieu75` et `fines75`, `amont.json` et
`act-retenu.json`. Les entrées et amorces des deux nominations sont
celles du [manifeste](../relaxation57/entrees.json).

```bash
RUSTFLAGS="-C target-cpu=native" cargo build --release --locked -j 1 \
  -p gazflow-io --features d14-timings --example "$nom"
cp "target/release/examples/$nom" /evidence/
```

Dans le conteneur courant, exécuter les journées depuis `/app/back`.
La fonction reçoit le nom de sortie, le lanceur, le pas, les classes,
la sélection et le fichier de commandes.

```bash
set -eu
d=/app/docs/science/validation/transient/c05
out=/evidence
in=$out/reference/s2/inputs
jour() {
  SELECTION="$5" CLASSES="$4" STOCKAGE=thermal_relaxation PAS_MAX="$3" \
    "$out/$2" --nomination "nomination_hot_$code.scn" "$in/i$code.json" \
    "$in/i$code-seed.json" "$out/$1.json" - jour-strict "$6" > "$out/$1.log" 2>&1
}
export GAZFLOW_TRANSPORT=serial RAYON_NUM_THREADS=1 GAZFLOW_MAX_THREADS=1
for code in 1590 2476
do
  act=$d/isolement55/${code}act.json
  PLAFOND=18.75 jour "auto$code-75" calcul66 75 intermediaire auto "$act"
  PLAFOND=9.375 jour "auto$code-37.5" calcul66 37.5 intermediaire auto "$act"
  PLAFOND=18.75 jour "fines$code-75" calcul66 75 fines uniforme "$act"
  PLAFOND=4.6875 jour "depart$code-75" calcul66 75 intermediaire auto "$act"
  PLAFOND=2.34375 jour "depart$code-37.5" calcul66 37.5 intermediaire auto "$act"
  MAILLE=500 ZOOM=1 PLAFOND=4.6875 jour "maillage500-$code-75" maille66 75 intermediaire auto "$act"
  MAILLE=500 ZOOM=1 PLAFOND=2.34375 jour "maillage500-$code-37.5" maille66 37.5 intermediaire auto "$act"
  for h in 75 37.5
  do
    MAILLE=2000 PLAFOND=9.375 jour "debut$code-$h" maille66 "$h" intermediaire auto "$act"
  done
  python3 -B -c 'import json,sys; print(json.dumps(json.load(sys.stdin)["day"]["refinement"]))' \
    < "$out/maillage500-$code-75.json" > "$out/selection$code.json"
  for m in 2000 1000 500 250 125
  do
    ZOOM=1 MAILLE=$m PLAFOND=9.375 jour "espace$m-$code" maille66 75 intermediaire "$out/selection$code.json" "$act"
  done
  p=$(python3 -B -c 'import json,sys; print(json.load(sys.stdin)["result"]["p"]["innode_4"])' \
    < "$out/espace2000-$code.json")
  for m in 2000 1000 500 250 125
  do
    POCHE=$p ZOOM=1 MAILLE=$m PLAFOND=9.375 jour "poche$m-$code" poche66 75 intermediaire "$out/selection$code.json" "$act"
  done
done
python3 -B "$d/calcul66/campagne.py" dat "$out" > "$out/journees.json"
python3 -B "$d/calcul66/maillage.py" dat "$out" > "$out/maillage.json"
python3 -B "$d/calcul66/espace.py" dat "$out" > "$out/espace.json"
python3 -B "$d/calcul66/espace.py" dat "$out" --poche > "$out/poche.json"
```

Pour la performance, dans un conteneur autorisé à deux CPU, conserver
la fonction `jour` et les chemins précédents. Déclarer la capacité réelle
de l'hôte via le lanceur du projet. Les compteurs de blocs attestent du
chemin réellement utilisé.

```bash
code=1590
export RAYON_NUM_THREADS=2 GAZFLOW_MAX_THREADS=2
export GAZFLOW_CPU_QUOTA=2 GAZFLOW_MAX_CONCURRENT_SIMULATIONS=1
mesure() {
  GAZFLOW_TRANSPORT="$3" jour "$1" "$2" 75 intermediaire \
    "$out/historique/amont.json" "$out/historique/act-retenu.json"
}
mesure profil profil63 reference
mesure serie calcul66 serial
mesure parallele calcul66 parallel
mesure reference calcul66 reference
python3 -B "$d/calcul66/performance.py" dat "$out" > "$out/performance.json"
```

Le second contrôle s'exécute avec une affinité unique et constante
sur un CPU autorisé pendant les quatre journées. Fixer l'affinité du
shell du conteneur avant d'exécuter ces commandes.

```bash
export RAYON_NUM_THREADS=1 GAZFLOW_MAX_THREADS=1
mesure A1 calcul66 reference
mesure B1 calcul66 serial
mesure B2 calcul66 serial
mesure A2 calcul66 reference
python3 -B "$d/calcul66/performance.py" dat "$out" --abba > "$out/abba.json"
```
