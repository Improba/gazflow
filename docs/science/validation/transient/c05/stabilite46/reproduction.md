# Reproduction sur le réseau de 4 197 nœuds

Les deux séries comparent la révision `ac75ff5` à deux évolutions.
La première ne réutilise que les mélanges inchangés. La seconde ajoute
les raccourcis sur les parcelles. Les mesures utilisent les deux versions
sur le même poste, sous Docker, avec un quota de deux CPU partagés et
sans affinité. Les autres travaux peuvent affecter les temps. Aucun
passage n’est retiré des séries.

## Construire les trois versions

Depuis la racine de la révision contenant ce dossier, créer des copies
temporaires. Pour la variante intermédiaire, conserver `batches.rs` du
témoin et enlever le seul saut des entrées nulles de `transport.rs`.

```sh
set -eu
zone=$(mktemp -d)
q=back/crates/gazflow-core/src/quality
for lot in temoin melange transport; do
  mkdir "$zone/$lot"
  rev=HEAD
  if test "$lot" = temoin; then rev=ac75ff5; fi
  git archive "$rev" | tar -x -C "$zone/$lot"
done
cp "$zone/temoin/$q/batches.rs" "$zone/melange/$q/batches.rs"
python3 -B - "$zone/melange/$q/transport.rs" <<'PY'
from pathlib import Path
import sys
p = Path(sys.argv[1])
s = p.read_text()
skip = "                    if mass_kg == 0.0 {\n                        continue;\n                    }\n"
assert s.count(skip) == 1
p.write_text(s.replace(skip, ""))
PY
```

## Fronts de mélange à débits imposés

Reprendre les [commandes du banc LU](../lu42/reproduction.md) avec le
témoin sous `/ref` et à tour de rôle les variantes sous `/app`.
Omettre le contrôle des anciennes empreintes de sources. Garder celui
du fichier `case.json`. Dans la boucle de copie des unités Rust,
remplacer `for unit in mixing transport` par
`for unit in mixing transport batches`. Utiliser un dossier de résultats
neuf pour chaque variante. Le banc compare les deux états et les bilans
sérialisés puis contrôle leurs empreintes sur dix paires alternées
après échauffement. Le [lecteur](../colonnes45/comparer.py) vérifie les
empreintes des deux cas et calcule les gains sur les médianes et par paire.
Les rapports [mélange seul](melange.json) et [version complète](transport.json)
conservent les microsecondes. Le profil de compilation est `validation`.

## Intégration de 24 heures avec pilotage

Suivre la [préparation de la journée](../pilotage42/README.md#reproduction-du-calcul).
Avec les trois exécutables `echelle40` compilés en profil `release`, les
mêmes fichiers d’entrée et les mêmes commandes du pilotage, conserver
les exports complets, journaux séparés par exécution. Le témoin est le
binaire de la [comparaison précédente](../colonnes45/README.md#journée-pilotée)
après parcours ordonné. Son empreinte SHA-256 est
`44b21067f4fe414f980b4bcd91ca5fac53b52b0b6657e962fcdf4778ca6c8e96`.

Pour chaque dossier, `before` désigne le témoin et `after` la variante.
Nommer les quatre fichiers avec l’extension `.json` dans cet ordre.

| Dossier | 1 | 2 | 3 | 4 |
|---|---|---|---|---|
| melange | 1-after | 1-before | 2-before | 2-after |
| transport | 1-before | 1-after | 2-after | 2-before |

Depuis la racine, avec Python 3.11 ou supérieur, lancer le contrôle suivant.

```sh
lot=docs/science/validation/transient/c05/stabilite46
python3 -B "$lot/verifier.py" /resultats/melange /resultats/transport
```

Le script relit aussi les deux rapports des fronts archivés. Pour vérifier
de nouveaux chronométrages courts, passer chaque `rapport.json` au
lecteur de `colonnes45`. Le contrôle des journées exige la même empreinte
que la référence avec somme compensée. Il neutralise les deux durées et
le pic de mémoire. La réduction vaut 100 × (1 − après / avant) dans chaque
paire. Le contrôle par rapport aux limites d’origine et à celles de l’étude
est détaillé dans le [bilan des stocks](../pilotage42/README.md#stock-publié).

## Deux puis quatre threads

Depuis `back`, sous Linux, utiliser le même binaire en profil `release`
pour les quatre essais. Monter le dépôt, y compris `scripts/r08-4197`, le
corpus dans `back/dat` et la même amorce préparée pour le pilotage. Utiliser
un quota Docker de quatre CPU sans affinité et sans autre campagne GazFlow
en parallèle. Le dossier de sortie doit être neuf.

```sh
lot=../docs/science/validation/transient/c05/stabilite46
python3 -B "$lot/threads.py" target/release/examples/echelle40 /amorce /resultats/essais > /resultats/threads.json
python3 -B "$lot/threads.py" target/release/examples/echelle40 /amorce /resultats/essais --relire > /resultats/relecture.json
cmp /resultats/threads.json /resultats/relecture.json
```

[Le script](threads.py) fixe `RAYON_NUM_THREADS` à 2, 4, 4 puis 2. Les
bibliothèques OpenMP, MKL et OpenBLAS sont limitées à un thread. Chaque
commande lance un processus neuf. Toutes les 500 ms, le lecteur compte
les tâches Linux de ce processus dans `/proc`. Le maximum attendu est le
nombre demandé plus le fil principal. Ce comptage ne dit pas combien de
fils travaillent simultanément. Seules certaines opérations, dont
l’assemblage hydraulique, utilisent le groupe Rayon.

Le chronomètre monotone va du lancement à la fin du processus, lecture,
état initial, intégration et écriture compris. La compilation, la
préparation de l’amorce et les contrôles Python ultérieurs sont exclus.
Le temps CPU cumule utilisateur et système du processus fils. Les
indicateurs de durée sont indépendants du verdict sur la trajectoire.
La relecture reprend les durées enregistrées et vérifie de nouveau les
données brutes, les limites, le bilan de masse et les empreintes du
binaire et de l’amorce. Les [tests du rapport](test_threads.py) en
intégration continue contrôlent les chiffres archivés sans relancer
quatre simulations.
