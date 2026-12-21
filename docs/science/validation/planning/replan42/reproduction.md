# Reproduction sur une copie de travail jetable

Les empreintes historiques de cette campagne précèdent la correction du stock.
Utiliser la révision `0f47d54` pour retrouver les sorties du moteur à l’identique.

Reprendre la [procédure actif40](../actif40/reproduction.md) jusqu’à la création du fichier `actif40.rs`, y compris la préparation du point stationnaire C12. Depuis la racine de la copie, appliquer le [correctif du banc](replan42.patch) vers un nouveau fichier. Aucun changement de la bibliothèque de calcul n’est nécessaire.

```sh
set -eu
src=back/crates/gazflow-io/examples
lot=docs/science/validation/planning/replan42
test ! -e "$src/replan42.rs"
patch -s -o - "$src/actif40.rs" < "$lot/replan42.patch" > "$src/replan42.rs"
echo "fc58117809bbbc9deef1f1d61fcc9df96fbe72addfbaea6e86c4b2bacb66c622  $src/replan42.rs" | sha256sum -c -
```

Utiliser le conteneur backend limité à deux CPU sans affinité, hors réseau, avec le registre et la cible Cargo partagés, les documents sous `/app/docs`, le corpus sous `/app/back/dat`, et le fichier `c12-582.jsonl` monté en lecture seule sous `/steady`. Toutes les commandes suivantes s’exécutent depuis `/app/back`. Préparer un dossier de résultats neuf avec deux sous-dossiers vides `estimate` et `plans`. Les fichiers d’état sont créés en mode exclusif. Les XML, les journaux, les états, les mesures et les exécutables restent hors dépôt.

## Jour simulé

Monter le dossier de résultats sous `/results`. Le premier calendrier finit à minuit. Il ne contient aucune commande de J2. Le fichier d’état est écrit à la fin de l’intégration à partir d’une copie prise à 21 h.

```sh
set -eu
export RAYON_NUM_THREADS=2 CARGO_BUILD_JOBS=2 OMP_NUM_THREADS=1
lot=/app/docs/science/validation/planning/replan42
cargo build --offline --locked --release -p gazflow-io --example replan42
target/release/examples/replan42 /steady day1 /results/h21.json > /results/day1.jsonl
python3 -B "$lot/mesures.py" /results/day1.jsonl > /results/mesures.json
```

## Estimation puis reprise

Dans un second conteneur, monter uniquement les deux entrées `h21.json` et `mesures.json` du dossier de résultats en lecture seule sous `/h21` et `/mesures`, et son sous-dossier `estimate` sous `/out` en écriture. Conserver les volumes communs indiqués plus haut.

```sh
target/release/examples/replan42 /steady estimate /h21 /mesures /out/h24.json > /out/estimate.jsonl
```

Dans un troisième conteneur, utiliser comme seule entrée issue des deux étapes précédentes `estimate/h24.json`, en lecture seule sous `/h24`. Monter `plans` sous `/out`. Chaque processus rouvre le même fichier d’état.

```sh
set -eu
for plan in hold quarter
do
  target/release/examples/replan42 /steady "$plan" /h24 > "/out/$plan.jsonl"
done
```

## Contrôle après calcul

Remonter le dossier complet sous `/results`. Le lecteur exige les empreintes des pas de J1 et l’identité binaire des 72 lignes reconstituées. D’autres compilateurs ou architectures peuvent empêcher cette reproduction. Une exception arrête la publication du compte. Les durées et la mémoire varient selon la machine.

```sh
set -eu
lot=/app/docs/science/validation/planning/replan42
python3 -B -m unittest discover -s "$lot" -v
python3 -B "$lot/refus.py" target/release/examples/replan42 /steady /results
python3 -B "$lot/temoin.py" target/release/examples/replan42 /steady /results > /results/temoin.json
python3 -B "$lot/controle.py" /results /steady dat > /results/rapport.json
```
