# Yamal, comparaison à une seconde méthode numérique

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

Le [protocole](protocole.md) compare une reprise hydraulique sur conduite
idéale aux sorties d’un [solveur sur grille décalée](https://www.sciencedirect.com/science/article/pii/S0307904X1830369X).
La seule observation injectée dans GazFlow est le premier état de la série.
Les pressions, débits et distances des autres états proviennent de
GasTranSim.jl. La comparaison porte sur deux discrétisations indépendantes
d’un modèle simplifié. Ni la topologie ni les chroniques ne décrivent
l’exploitation réelle du gazoduc.

## Résultat du 20 décembre 2026

Les quatre trajectoires du [rapport](verdict.json) satisfont le protocole.
Chaque ligne compare 7 198 pressions et autant de débits, à 122 positions
et 59 dates après la reprise à 1 440 s. Aucune réduction de pas ni aucun rejet.

| Mailles | Pas en s | Pas acceptés | Écart maximal en Pa | Écart maximal en kg/s | Défaut maximal de masse en g |
|---:|---:|---:|---:|---:|---:|
| 121 | 20 | 4248 | 4398,791 | 0,848084 | 0,291093 |
| 121 | 10 | 8496 | 4399,253 | 0,848086 | 0,488928 |
| 121 | 5 | 16992 | 4399,369 | 0,848086 | 0,603252 |
| 242 | 5 | 16992 | 4410,947 | 0,848075 | 0,958957 |

Les plus grands écarts entre codes apparaissent à 57 600 s en sortie
pour la pression et à 120,992 km pour le débit. Passer de 10 à 5 s
modifie les résultats d’au plus 0,213 Pa et 0,000066 kg/s. Doubler le
nombre de mailles à 5 s les modifie d’au plus 15,763 Pa et 0,003846 kg/s.
Le bilan de la dernière ligne est proche du seuil de 1 g. Ce contrôle
ne porte ni sur la justesse du frottement réel, ni sur une reconstruction
depuis des [capteurs incomplets](../../series/yamal-d02/README.md).

Une première importation a été refusée avant calcul. Le nœud et la
conduite portaient le même identifiant externe `1`. La conduite est
nommée `p1` dans le réseau local sans changer les données physiques.

## Pourquoi figer les sources

Dans la [version consultée en premier](https://github.com/kaarthiksundar/GasTranSim.jl/tree/4a21da84e7cb94e3e6ef2b12cbe1d05810d49525/examples/data/yamal-europe),
les soutirages sont de 401,52 puis 602,28 kg/s et le facteur de frottement
est de 0,01065. Le débit publié en fin de conduite à 1 440 s est de
400 kg/s. Utiliser les paramètres récents produirait une comparaison
entre des problèmes différents.

Le [commit d’introduction des instantanés](https://github.com/kaarthiksundar/GasTranSim.jl/commit/3b638762e4b43992e4df5ce744aaa87f14221080)
fournit les [conditions de calcul](https://github.com/kaarthiksundar/GasTranSim.jl/tree/3b638762e4b43992e4df5ce744aaa87f14221080/examples/data/yamal-europe),
le [lanceur](https://github.com/kaarthiksundar/GasTranSim.jl/blob/3b638762e4b43992e4df5ce744aaa87f14221080/examples/yamal-europe-runs.jl)
et les [conversions](https://github.com/kaarthiksundar/GasTranSim.jl/blob/3b638762e4b43992e4df5ce744aaa87f14221080/src/io/data_utils.jl).
Le lanceur demande les instantanés pour le gaz parfait et n’en demande
pas pour la seconde exécution CNGA. Les conditions aux limites des
60 fichiers concordent aux tolérances du protocole. Cette vérification
de provenance ne remplace pas un rejeu du programme Julia original.

## Reproduction

Utiliser Python 3.10+ et conserver les fichiers externes hors dépôt.
Les 66 [empreintes](sources.sha256) sont vérifiées avant lecture. Seule
l’option `--fetch` contacte le dépôt public. L'exemple Rust reçoit
uniquement le premier fichier et en vérifie aussi l’empreinte.

```sh
# Racine du dépôt. Remplacer /results par le répertoire monté dans le conteneur.
D=docs/science/validation/transient/yamal
python3 -B "$D/compare.py" /results/original --fetch
python3 -B -m unittest discover -s "$D"

# Depuis back dans le conteneur borné, avec /results monté en écriture.
cargo test --locked --release -p gazflow-core --example yamal_restart
cargo build --locked --release -p gazflow-core --example yamal_restart
RAYON_NUM_THREADS=1 target/release/examples/yamal_restart \
  /results/original/yamal-europe-snapshot-0.json > /results/runs.jsonl
python3 -B ../docs/science/validation/transient/yamal/compare.py \
  /results/original --runs /results/runs.jsonl > /results/verdict.json
```

Le code 1 accompagné d’un rapport signale un dépassement ou une
interruption. Un fichier altéré ou incomplet entraîne une erreur de
lecture sans verdict. Les temps de calcul d’un seul passage sont
indicatifs et ne servent pas à classer les solveurs.
