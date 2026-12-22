# Rejouer l'essai avec des entrées séparées

Préparer les données et le point initial `c12-582.jsonl` selon la [procédure C12](../../nominations/c12-582/README.md#reproduction-et-provenance). Le journal doit être contrôlé par `audit.py`. L'essai publié reprend une copie du journal stationnaire C12 historique. Les horodatages et durées d'un nouveau calcul peuvent changer l'empreinte du journal stationnaire et de toutes les archives qui le désignent.

Depuis la racine d'une copie de travail jetable de la révision historique `4183e1a1f0bf73d8ec8d753b5064976f8a0cd797`, reconstruire le banc sans modifier la bibliothèque. Cette révision est celle qui précède le [raffinement intégré](../newton50/README.md). Pour tester le nouveau moteur, suivre plutôt le [protocole actuel](../replan50/README.md).

```sh
set -eu
src=back/crates/gazflow-io/examples
lot=docs/science/validation/planning
tmp=$(mktemp -d)
test ! -e "$src/replan49.rs"
patch -s -o - "$src/c12_day_582.rs" < "$lot/decision38/decision38.patch" > "$tmp/base.rs"
patch -s -o - "$tmp/base.rs" < "$lot/decision38/newton.patch" > "$tmp/strict.rs"
patch -s -o - "$tmp/strict.rs" < "$lot/actif40/continu.patch" > "$tmp/actif.rs"
patch -s -o - "$tmp/actif.rs" < "$lot/replan42/replan42.patch" > "$tmp/replan42.rs"
patch -s -o - "$tmp/replan42.rs" < "$lot/replan49/replan49.patch" > "$src/replan49.rs"
echo "20c88121c8825e285a09b464742d2f238908131c90ad777e743b3d0973e71b19  $src/replan49.rs" | sha256sum -c -
```

Utiliser le conteneur backend limité à deux CPU, hors réseau. Monter les sources et `dat` sous `/app/back`, les documents sous `/app/docs`, le registre et la cible Cargo partagés entre les lancements et le journal stationnaire en lecture seule sous `/steady`. Conserver hors dépôt les données, exécutables, mesures, états et journaux. Préparer cinq répertoires vides `day1`, `truth`, `estimate`, `plans` et `actual` sous un répertoire de résultats neuf. Pour chaque lancement, depuis `/app/back`, définir ces variables.

```sh
set -eu
export RAYON_NUM_THREADS=2 CARGO_BUILD_JOBS=2 OMP_NUM_THREADS=1
lot=/app/docs/science/validation/planning/replan49
exe=target/release/examples/replan49
```

## Préparation et référence

Monter `day1` sous `/out`.

```sh
cargo build --offline --locked --release -p gazflow-io --example replan49
python3 -B -m unittest discover -s "$lot" -v
"$exe" /steady day1 /out/h18.json > /out/day1.jsonl
```

Dans un nouveau conteneur, monter uniquement `day1/h18.json` sous `/h18` en lecture seule et `truth` sous `/out` en plus des volumes communs.

```sh
"$exe" /steady truth /h18 /out/actual.json > /out/truth.jsonl
```

Monter `truth/truth.jsonl` sous `/truth` en lecture seule et `estimate` sous `/out` pour produire les mesures.

```sh
python3 -B "$lot/mesures.py" /truth > /out/mesures.json
```

## Estimation et décision

Monter `day1/h18.json` sous `/h18` et `estimate/mesures.json` sous `/mesures` en lecture seule, ainsi que `estimate` sous `/out`. Le journal et l'état simulé de référence ne sont plus montés.

```sh
"$exe" /steady estimate /h18 /mesures /out/h24.json > /out/estimate.jsonl
```

Pour le test négatif, monter à la place de `/out` un répertoire neuf et conserver les deux entrées en lecture seule. La seconde réception est reportée d'une seconde après la décision.

```sh
python3 -c 'import json
obs = json.load(open("/mesures"))
obs[1]["received_s"] = 86401
print(json.dumps(obs))' > /out/late.json
status=0
"$exe" /steady estimate /h18 /out/late.json /out/h24.json > /out/late.jsonl 2> /out/error.log || status=$?
test "$status" = 1
grep -Fx "Error: sensor or time" /out/error.log
test ! -s /out/late.jsonl
test ! -e /out/h24.json
```

Monter `estimate/h24.json` sous `/h24` en lecture seule et `plans` sous `/out`.

```sh
for plan in hold quarter
do
  "$exe" /steady "$plan" /h24 > "/out/$plan.jsonl"
done
python3 -B "$lot/choix.py" /out > /out/choice.json
sha256sum /out/choice.json
```

Conserver l'empreinte avant les réalisations et placer `choice.json` à la racine des résultats.

## Réalisations et contrôle

Monter `truth/actual.json` sous `/actual` en lecture seule et le répertoire `actual` sous `/out`.

```sh
for plan in actual_hold actual_quarter
do
  "$exe" /steady "$plan" /actual > "/out/$plan.jsonl"
done
```

Enfin monter les résultats complets sous `/results`. Contrôler que l'empreinte de `choice.json` coïncide avec celle conservée avant les réalisations. Le lecteur recalcule ce choix depuis les seules prévisions et vérifie les sept journaux.

```sh
sha256sum /results/choice.json
python3 -B "$lot/controle.py" /results /steady dat > /results/rapport.json
```

L'option `--j1`, avant les trois chemins, permet une relecture partielle dès la fin de l'estimation. Elle ne donne aucun verdict économique. En mode complet, une pièce incohérente provoque une exception. Un refus de bilan ou de stock donne un rapport avec `validated: false`, les motifs dans `failures`, `scoring: null` et le code 1. Comparer les empreintes des pas, les bilans et les écarts économiques au [rapport publié](rapport.json). Les durées varient avec la machine.

## Incidents de préparation

Deux démarrages Docker sans intégration ont échoué, d'abord parce que la copie en lecture seule ne contenait pas le répertoire `back/dat`, puis parce qu'un montage masquait les exemples Cargo existants. La copie jetable complète, avec `back/dat` et `back/target` préparés, a compilé. Une erreur de lecture du lanceur local modifié en cours d'exécution est survenue après l'écriture complète de `day1` et de l'état de 18 h. La suite a repris à `truth`, en conservant les 216 pas et leur archive.

## Deux reprises complémentaires

Depuis la copie de travail où `replan49.rs` vient d'être généré, construire les deux variantes séparément à partir du même fichier.

```sh
set -eu
src=back/crates/gazflow-io/examples
lot=docs/science/validation/planning/replan49
for suffix in b c
do
  test ! -e "$src/replan49${suffix}.rs"
  patch -s -o - "$src/replan49.rs" < "$lot/replan49${suffix}.patch" > "$src/replan49${suffix}.rs"
done
echo "d48c2c7ea3a220564dd479af601b0f28339bd09d94dea1b243657e81ca95c13c  $src/replan49b.rs" | sha256sum -c -
echo "9f73ddeb96ba195b17b868d7be61ab99825fd76c3e2a8432946b87e8c8ece780  $src/replan49c.rs" | sha256sum -c -
```

Dans le conteneur backend, compiler ces bancs.

```sh
cargo build --offline --locked --release -p gazflow-io --example replan49b --example replan49c
```

### Essai B, reprise de six heures

Conserver la première campagne. Ajouter les répertoires `review` et `review2` à sa racine. Dans `review`, recopier le répertoire `truth` de la première campagne. Pour `review2`, créer un répertoire `truth` vide et y générer une nouvelle référence avec la même archive de 18 h. Utiliser les montages de l'étape de référence ci-dessus.

```sh
target/release/examples/replan49b /steady truth /h18 /out/actual.json > /out/truth.jsonl
```

Pour chaque reprise, créer un sous-répertoire `estimate` neuf. Monter le journal de référence de cette reprise sous `/truth` en lecture seule et `estimate` sous `/out`.

```sh
python3 -B "$lot/mesures_b.py" /truth > /out/mesures.json
```

Retirer le montage du journal. Monter l'état commun de 18 h sous `/h18` en lecture seule, en conservant uniquement le répertoire de l'estimation concernée sous `/out` en plus des volumes communs.

```sh
target/release/examples/replan49b /steady estimate /h18 /out/mesures.json /out/h24.json > /out/estimate.jsonl
```

Pour la relecture, monter la première campagne enrichie des deux reprises sous `/results`. Le code 1 sans exception signale un refus de bilan.

```sh
python3 -B "$lot/controle_b.py" /results /steady dat > /results/rapport_b.json
```

### Essai C, Newton resserré

Reprendre toute la première campagne dans un répertoire neuf en remplaçant `exe` par `target/release/examples/replan49c`. Conserver les mêmes scripts de mesures et de classement, et la séparation des montages. Une fois la décision enregistrée, exécuter les deux réalisations. Pour cette variante, les deux prévisions ont été exécutées simultanément dans le même conteneur limité à deux CPU. Les deux réalisations ont ensuite partagé le même quota. Attendre la fin des deux processus avant de lancer l'étape suivante. Les temps individuels ne sont pas directement comparables à ceux des calculs séquentiels.

```sh
python3 -B "$lot/controle.py" --strict /results /steady dat > /results/rapport_c.json
```

Pour le [diagnostic du maintien](diagnostic.py), placer le rapport de C dans `verification/rapport.json` sous les résultats de C. Le lecteur vérifie l'empreinte des pas avant de calculer en décimal les flux aux ports, les défauts de cellule et le bilan de la seconde moitié de J2.

```sh
python3 -B "$lot/diagnostic.py" /results /steady dat > /results/diagnostic.json
```

### Essai D, décision après reprise enrichie

Partir du même dossier d'exemples que B et C. Les réalisations C doivent avoir passé les contrôles même si une prévision est refusée. Vérifier l'absence de motif commençant par `actual` dans `failures`. Réutiliser les répertoires `day1`, `truth` et `actual` de C en lecture seule. Créer de nouveaux répertoires `estimate` et `plans`.

```sh
patch -s -o - "$src/replan49b.rs" < "$lot/replan49d.patch" > "$src/replan49d.rs"
echo "0ad636b54433c58f822280e264785bd964b4f9409d2bd5c2739986d65e320cd2  $src/replan49d.rs" | sha256sum -c -
```

Dans Docker, compiler l'exemple `replan49d`. Reprendre les montages de B avec le journal de référence de C pour produire `mesures.json` par `mesures_b.py`. Lancer l'estimation de B avec `replan49d` et l'état de 18 h de C. Pour les prévisions, monter les mesures et l'état estimé en lecture seule sous `/mesures` et `/h24`, le répertoire `plans` sous `/out`.

```sh
for plan in hold quarter
do
  target/release/examples/replan49d /steady "$plan" /h24 /mesures > "/out/$plan.jsonl"
done
python3 -B "$lot/choix.py" /out > /out/choice.json
```

Les deux calculs prévisionnels publiés partagent simultanément le quota de deux CPU. Placer `choice.json` à la racine des résultats de D. Monter sous `/results` les cinq répertoires indiqués et le choix de D pour le contrôle rétrospectif.

```sh
python3 -B "$lot/controle_d.py" /results /steady dat > /results/rapport_d.json
```

### Essai E, correctif expérimental de Newton

Utiliser exclusivement une deuxième copie jetable et sa propre cible Cargo. Préparer `replan49c.rs` comme indiqué ci-dessus. Vérifier l'empreinte du moteur avant et après le correctif. Aucune modification du moteur n'est nécessaire pour les quatre essais précédents.

```sh
set -eu
src=back/crates/gazflow-io/examples
lot=docs/science/validation/planning/replan49
newton=back/crates/gazflow-core/src/steady/newton.rs
echo "7039dbd65d92fecdbb4fa371aca660f24fd40c4b7aaa6a19eae19670f7947f66  $newton" | sha256sum -c -
patch -s "$newton" < "$lot/newton.patch"
echo "f15ccb6b5d30bc1e7555dd4c3c07ba965caa80e4d39578f9d9d449410b70bd9c  $newton" | sha256sum -c -
patch -s -o - "$src/replan49c.rs" < "$lot/replan49e.patch" > "$src/replan49e.rs"
echo "1ff506bddd1b142c6be7e4be0475c52d6ecf9ee0e890a31ce72942520433f165  $src/replan49e.rs" | sha256sum -c -
```

Compiler `replan49e` dans le conteneur. Refaire la procédure C au complet dans un nouveau dossier de résultats, jusqu'au seul maintien prévisionnel inclus. Monter les journaux de C et leur rapport `verification/rapport.json` en lecture seule sous `/strict`. Les résultats de E sont sous `/results`.

```sh
python3 -B "$lot/controle_e.py" --hold /results /steady dat /strict > /results/hold.json
```

S'arrêter si cette commande échoue. En cas de succès seulement, calculer la prévision `quarter`, enregistrer le choix par `choix.py`, puis calculer les deux réalisations comme pour C. Conserver la séparation des montages entre estimation, prévisions et réalisations. Pour le contrôle final, utiliser les mêmes montages que pour le contrôle du maintien.

```sh
python3 -B "$lot/controle_e.py" /results /steady dat /strict > /results/rapport_e.json
```

### Essai F, prévisions enrichies sur la copie expérimentale

Uniquement après acceptation du maintien prévu dans E, repartir d'une copie séparée avec le correctif Newton de E inchangé. Reconstruire l'exemple D dans cette copie et y appliquer le correctif F.

```sh
set -eu
src=back/crates/gazflow-io/examples
lot=docs/science/validation/planning/replan49
patch -s -o - "$src/replan49d.rs" < "$lot/replan49f.patch" > "$src/replan49f.rs"
echo "c251bbe1f9a4889a56c5cd4dfdcd9f7da32553f219689caf090913d36f84a7ab  $src/replan49f.rs" | sha256sum -c -
```

Compiler `replan49f` dans le conteneur. Répéter exactement l'estimation et les prévisions D en remplaçant l'exemple par `replan49f` et les entrées issues de C par celles de E. Les prévisions peuvent être calculées pendant l'intégration des réalisations de E. Évaluer les coûts seulement si ces deux réalisations sont recevables.

Utiliser pour le contrôle les journaux de C et le rapport `verification/rapport.json` sous `/strict`, les prévisions de D et le rapport `verification/rapport_d.json` sous `/enriched`, les prévisions et le choix de F sous `/results`. Y monter également `day1`, `truth`, `actual` de E et le rapport de E sous `/results/reference.json` en lecture seule. La relecture exige les mêmes empreintes de pas que E pour les séquences réutilisées. Elle compare les modes des nouvelles prévisions à ceux de D et les modes des réalisations à ceux de C.

```sh
python3 -B "$lot/controle_f.py" /results /steady dat /strict /enriched > /results/rapport_f.json
```
