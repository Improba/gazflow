# Rejouer les deux grilles temporelles du 582

## Préparer les témoins et les bancs

Partir du [stationnaire C12](../../nominations/c12-582/README.md#reproduction-et-provenance) contrôlé et de la nomination `cold_3104`. Conserver hors dépôt les données, exécutables, mesures, états et journaux. Les [empreintes de la campagne](provenance.json) identifient la version de Newton réellement exécutée. Les protocoles E et F désignent les entrées historiques pour permettre une comparaison à l'octet près. La mention du correctif expérimental dans E décrit le témoin de 49. **Aucun correctif du moteur n'est appliqué ici.**

L'instantané testé sur le 582 conserve `gazflow-core/src/quality/mixing.rs` de `4183e1a` et utilise le nouveau `gazflow-core/src/steady/newton.rs`. La comparaison des 200 fichiers Rust de production porte sur la copie au moment de la compilation. Elle ne s'étend pas aux modifications intervenues ensuite. Pour reproduire cet instantané, vérifier les deux empreintes du manifeste avant la compilation.

Préparer les exemples C et D dans une copie jetable selon la [procédure 49](../replan49/reproduction.md), jusqu'à la génération de `replan49d.rs`. Pour comparer les modes, il faut aussi les journaux témoins de C et D et leurs rapports. À défaut d'archives, les produire sur une copie de la révision `4183e1a`, avec sa propre cible Cargo, selon les mêmes sections C et D. Le refus du maintien prévisionnel à cette révision est attendu. Conserver les rapports sous `verification/rapport.json` pour C et `verification/rapport_d.json` pour D. Vérifier leurs empreintes de pas face aux [résultats C](../replan49/rapport_c.json) et [D](../replan49/rapport_d.json).

Depuis la racine de la copie jetable de la version intégrée, ne modifier que les exemples. Vérifier le moteur et les empreintes des exemples sans utiliser les anciens correctifs de bibliothèque.

```sh
set -eu
src=back/crates/gazflow-io/examples
lot=docs/science/validation/planning
for pair in '49c 49e' '49d 49f' '49c 50' '50 50b'
do
  set -- $pair
  trial=49
  case "$2" in 50*) trial=50 ;; esac
  test ! -e "$src/replan$2.rs"
  patch --batch --fuzz=0 -s -o - "$src/replan$1.rs" < "$lot/replan$trial/replan$2.patch" > "$src/replan$2.rs"
done
sha256sum back/crates/gazflow-core/src/steady/newton.rs "$src"/replan49[ef].rs "$src"/replan50*.rs
```

Utiliser le conteneur backend limité à deux CPU, hors réseau, avec les montages communs de 49 et une cible Cargo propre à la version intégrée. Dans chaque conteneur, depuis `/app/back`, reprendre les variables ci-dessous. Le dernier exemple peut aussi se compiler à part sur la même cible, comme pour cette campagne.

```sh
export RAYON_NUM_THREADS=2 CARGO_BUILD_JOBS=2 OMP_NUM_THREADS=1
lot=/app/docs/science/validation/planning/replan50
bin=target/release/examples
cargo build --offline --locked --release -p gazflow-io --example replan49e --example replan49f --example replan50 --example replan50b
python3 -B -m unittest discover -s "$lot" -v
```

## Refaire E et F à 300 s

Reprendre les lancements de [E et F](../replan49/reproduction.md#essai-e-correctif-expérimental-de-newton) sur les exemples déjà construits. Utiliser des dossiers neufs `e` et `f`. Respecter le contrôle d'arrêt après le maintien de E et les montages séparés des entrées. Calculer les deux prévisions de F et figer les empreintes des **deux** fichiers `choice.json` avant les réalisations communes de E. Produire ensuite `e/verification/rapport_e.json` et `f/verification/rapport_f.json` avec les contrôleurs historiques, en réutilisant les réalisations et le début de J1 de E pour F. Vérifier les autorisations de classement et les empreintes de pas face aux rapports historiques [E](../replan49/rapport_e.json) et [F](../replan49/rapport_f.json).

Le contrôle additionnel `python3 -B "$lot/compare50.py" /archives` nécessite les journaux historiques complets sous `/archives/replan49e` et `/archives/replan49f` et les nouveaux sous `/archives/rejeu50/e` et `/archives/rejeu50/f`. Il vérifie les mesures, choix et archives à l'octet près. Sur les journaux il compare chaque pas brut, puis les champs des en-têtes et fins hors durées et pic mémoire. Un stationnaire régénéré peut changer l'empreinte du fichier initial et des archives dérivées, même si les pas sont identiques. Ce contrôle d'identité stricte exige le même fichier stationnaire.

## Nouvelle référence à 150 s

Créer un répertoire de résultats neuf avec les sous-répertoires `day1`, `truth`, `estimate`, `plans`, `actual` et `verification`. Conserver `day1` de E en lecture seule. Monter son état de 18 h sous `/h18` et `truth` sous `/out`.

```sh
"$bin/replan50" /steady truth /h18 /out/actual.json > /out/truth.jsonl
```

Monter uniquement le journal obtenu sous `/truth` en lecture seule et `estimate` sous `/out` en plus des montages communs.

```sh
python3 -B "$lot/mesures50.py" /truth > /out/mesures.json
```

Si `cmp` confirme l'identité des mesures avec F, reprendre `estimate/estimate.jsonl`, `estimate/h24.json` et les deux journaux de `plans` de F. Sinon refaire l'estimation et les prévisions F avec les nouvelles mesures et la même archive de 18 h. Ne monter ni l'état réel simulé ni son journal pendant ces trois calculs.

Monter les deux prévisions seules sous `/plans` et un dossier vide sous `/out`. Enregistrer le choix à la racine des résultats et conserver son empreinte avant **les quatre réalisations**.

```sh
python3 -B "$lot/choix50.py" /plans > /out/choice.json
sha256sum /out/choice.json
```

Pour chaque scénario, monter `truth/actual.json` sous `/actual` en lecture seule, et son propre répertoire `actual` vide sous `/out`. Utiliser `exe="$bin/replan50"` puis `exe="$bin/replan50b"`. Les deux plans peuvent partager simultanément les deux CPU du conteneur. Attendre la fin des deux processus avant le contrôle.

```sh
for plan in actual_hold actual_quarter
do
  "$exe" /steady "$plan" /actual > "/out/$plan.jsonl"
done
```

Pour les relectures, monter les résultats complets de E et F sous `/e` et `/f`, le premier scénario sous `/results` et le second sous `/variant`. Les deux derniers partagent `choice.json`, `day1`, `truth`, `estimate` et `plans`. Les seules pièces différentes sont les deux journaux de `actual`. Vérifier les deux empreintes du choix face à l'empreinte enregistrée puis contrôler les rapports dans un répertoire séparé.

```sh
sha256sum /results/choice.json /variant/choice.json
python3 -B "$lot/controle50.py" /results /steady dat /e /f > /out/rapport.json
status=0
python3 -B "$lot/controle50.py" --b /variant /steady dat /e /f > /out/refus.json 2> /out/refus.log || status=$?
test "$status" = 1
grep -Fx "ValueError: pas absent ou décalé" /out/refus.log
test ! -s /out/refus.json
```

La première réalisation B sort de la grille attendue. Le lecteur strict s'arrête immédiatement. En général, une incohérence d'origine ou un échec du contrôle physique au pas interrompt la relecture. Une dérive de bilan, de stock ou de mode détectée au contrôle final produit le code 1, `validated: false`, les motifs dans `failures` et `scoring: null`. Les limites d'erreur d'état de 42 sont publiées séparément.

## Erreurs après la décision et diagnostic du refus

Exécuter le [suivi des erreurs](suivi50.py) sur A et son rapport. Il relit aussi les pas intermédiaires de la référence pour vérifier leurs empreintes, puis compare les états sur les seules 288 dates communes.

```sh
python3 -B "$lot/suivi50.py" /results /out/rapport.json > /out/suivi.json
```

Pour B, produire le [relevé de la grille](grille50b.py) des deux réalisations et le mettre sous `/variant/verification/grille.json` lors de la relecture complémentaire. Générer séparément le lecteur de diagnostic, avec GNU patch dans une copie de travail. Comparer son empreinte au manifeste. Cette opération concerne uniquement le lecteur Python.

```sh
python3 -B "$lot/grille50b.py" /variant/actual > /out/grille.json
patch --batch --fuzz=0 -s -o - "$lot/controle50.py" < "$lot/diagnostic_b.patch" > /out/diagnostic_b.py
sha256sum /out/diagnostic_b.py
```

Reprendre les montages de B avec le relevé en lecture seule et le lecteur généré. Celui-ci vérifie les empreintes des pas, les horloges, le nombre de rejets et la fin des deux journaux. Il intègre sur les durées des pas acceptés, puis maintient le refus. On attend un rapport complet accompagné du code 1.

```sh
status=0
PYTHONPATH="$lot" python3 -B /out/diagnostic_b.py --b /variant /steady dat /e /f > /out/diagnostic.json || status=$?
test "$status" = 1
python3 -B -c 'import json
r = json.load(open("/out/diagnostic.json"))
assert r["diagnostic_only"] and not r["validated"] and r["scoring"] is None
assert all(k + "/grid" in r["failures"] for k in ("actual_hold", "actual_quarter"))'
```
