# D14, appel de la simulation depuis un travailleur Rayon

## Hypothèse et protocole

La configuration la plus rapide du [lot 60](../../../../model/newton60.md)
prenait 2,725 s en médiane sur GasLib-135. Il faudrait une baisse de
26,6 % de cette durée pour atteindre 2 s. Les 580 étages implicites ne
demandent que deux factorisations numériques sur ce cas. L'assemblage,
le calcul des termes historiques et les contrôles de Courant appellent
en revanche le groupe Rayon plusieurs fois par étage.

Le [prototype](pool.patch) ne modifie que le banc. La variante `main`
appelle `simulate` depuis le fil principal, comme précédemment. La
variante `pool` appelle le même calcul dans `rayon::scope`, sur le groupe
global de deux travailleurs déjà utilisé pour les boucles parallèles.
La durée de la simulation inclut l'entrée et le retour. Le banc relève
l'indice du travailleur à l'intérieur de l'appel, nul au sens JSON pour
`main` et égal à 0 ou 1 pour `pool`. Cet indice ne mesure pas le nombre
de travailleurs actifs à chaque assemblage.

Les deux bras utilisent le même exécutable compilé pour le processeur du
poste. Newton Auto est hérité du constructeur. Le cas est isotherme,
avec l'estimation embarquée de TR-BDF2, 300 s au maximum et des résultats
détaillés à chaque pas. La rampe de soutirage construite atteint 0,01 %
et les 29 stations restent en dérivation forcée. Ce cas ne teste ni la
régulation active ni le transport de composition.

Le binaire natif de cette campagne a été compilé avant que le choix
du mode de transport des parcelles soit transféré du noyau à l'appelant
par `TransportState::set_execution`. Cette modification ne figure donc
pas dans ce binaire. Les deux bras utilisent un seul gaz fixe avec
transport de composition désactivé. Ils n'exécutent aucun de ces chemins
de transport.

Le [contrôleur](pool66.py) écarte une paire de chauffe dans l'ordre
`main` puis `pool`. Il mesure vingt paires, `pool` en premier dans les
paires impaires. Il vérifie l'ordre, les travailleurs, le binaire et les
entrées. Chaque simulation doit reproduire l'empreinte complète, l'état
terminal, les bilans et les compteurs du [lot 60](../paires60.json).
La variation vaut $100 (t_{pool}/t_{main} - 1)$ dans chaque paire.
Le p95 est la 19e valeur sur 20 par ordre croissant. Le temps CPU cumulé
et le temps écoulé du processus comprennent aussi l'initialisation et le
calcul de l'empreinte. Une comparaison directe aux durées du lot 60
confondrait effets de compilation, charge du poste et variante testée.

## Résultats du 28 décembre 2026

Les [42 passages](pool66.json), chauffe comprise, reproduisent les mêmes
empreintes de série et d'état terminal que le lot 60. Ils ont chacun
288 pas acceptés, aucun rejet et un défaut de bilan cumulé de
6,975 × 10⁻⁶ kg. L'indice observé dans le groupe vaut 0 ou 1 dans chacun
des 21 appels de la variante `pool`. Le second calcul du rapport depuis le
journal reproduit le premier à l'octet près.

| Mesure hors chauffe | Fil principal | Travailleur Rayon |
| --- | ---: | ---: |
| Durée médiane de simulation (s) | 3,450 | 3,447 |
| 95e centile de simulation (s) | 3,611 | 3,625 |
| Durée médiane du processus (s) | 4,466 | 4,422 |
| Temps CPU médian (s) | 5,918 | 5,851 |
| Pic résident médian (Kio) | 588 826 | 599 052 |
| Simulations sous 2 s | 0/20 | 0/20 |

L'appel depuis un travailleur réduit la durée dans 11 paires sur 20.
La variation médiane par paire est de −0,82 %, avec des valeurs
comprises entre −10,82 % et +7,87 %. Pour le temps CPU, la variation
médiane vaut −0,99 % et 15 paires sur 20 favorisent le travailleur.
Le faible écart des durées et leur dispersion sur ce poste partagé
ne permettent pas de conclure à un gain reproductible. Les deux appels
de chauffe dépassent eux aussi 2 s. Le prototype reste limité au banc.

L'empreinte SHA-256 du journal brut `pool66.jsonl` est
`eb4db17693387aeb0d17c2c976a3cefa5cae70080898fbf8804dcce743b3f8fd`.
Le rapport contient celle du binaire. Les [tests du contrôleur](test_pool66.py)
vérifient aussi les statistiques publiées et le refus de modifications
d'entrées, de binaire, de fil d'appel, de bilans et d'empreintes.

## Reproduction

Préparer une copie de travail sur l'hôte depuis la racine du dépôt. Le
répertoire neuf `$out` doit être écrit par le conteneur et monté sous
`/evidence/d14`. Les données GasLib et le dossier documentaire du dépôt
sont accessibles dans le conteneur sous `/app/back/dat` et `/app/docs`.

```bash
set -eu
d=docs/science/validation/benchmarks/d14-full-networks/pool66
python3 -B -m unittest discover -s "$d" -p test_pool66.py
mkdir -p "$out/back"
cp -a back/Cargo.toml back/Cargo.lock back/.cargo back/crates "$out/back/"
ln -s /app/back/dat "$out/back/dat"
ln -s /app/docs "$out/docs"
patch -d "$out" -p1 --fuzz=0 < "$d/pool.patch"
touch "$out/back/crates/gazflow-core/src/lib.rs" "$out/back/crates/gazflow-io/benches/d14_full_networks.rs"
```

Dans le conteneur backend sous [quota](../../../../../testing/cpu-budget.md),
compiler avec IPOPT et sans sondes de phase. Le [script](build.sh) exige
la recompilation du noyau et du banc dans la copie, avec
`RUSTFLAGS="-C target-cpu=native"`. Réserver les deux CPU de la commande
pour les mesures, avec les bibliothèques natives limitées à un fil.

```bash
set -eu
cd /evidence/d14/back
d=/app/docs/science/validation/benchmarks/d14-full-networks/pool66
export CARGO_TARGET_DIR=/app/back/target
sh "$d/build.sh"
python3 -B "$d/pool66.py" ../d14-pool ../runs
python3 -B "$d/pool66.py" ../runs
```

Le premier appel réserve le journal neuf `pool66.jsonl`. Le second relit
le journal et recalcule `pool66.json`. Le verdict de qualification reste
ouvert sur poste partagé.

## Piste de calcul à profiler séparément

Pour un gaz fixe tabulé et un stockage isotherme, deux cellules contiguës
peuvent partager la même pression aux bits près. Le
[calcul de densité](../../../../../../back/crates/gazflow-core/src/gas/table.rs)
produit une valeur et une pente scalaire avant de les reporter dans
les composantes de dérivation de la pression locale. Un futur essai
pourrait conserver ces deux scalaires à l'intérieur d'un balayage,
puis appliquer `map_unary` aux variables propres à la cellule suivante.
Réutiliser directement un `Dual<4>` déplacerait la dérivée vers la mauvaise
colonne. Un tel essai exclurait les changements de gaz ou de loi de
stockage et les dérivées secondes. Sur 3 533 cellules en 141 conduites,
au plus 3 392 calculs de ports sur 7 066 seraient partagés par assemblage
complet, avant découpage parallèle. La pression moyenne de chaque cellule
resterait à traiter. Cette piste demande un profil récent et un contrôle
des jacobiennes et trajectoires avant toute décision.
