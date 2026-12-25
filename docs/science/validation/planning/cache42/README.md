# GERG direct sur la reprise du réseau 582

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

Les empreintes historiques de cette campagne précèdent la correction du stock.
Utiliser la révision `0f47d54` pour retrouver les sorties du moteur à l’identique.

**Sur trois répétitions, les 3 672 lignes de calcul avec cache et les
trois archives de minuit sont identiques à l'octet près aux références
sans cache.** La somme des temps d'intégration pour le rejeu de 21 h
à minuit et les deux plans du lendemain a une médiane de 15,727 s
et un maximum de 16,616 s. Le calcul historique sans cache a pris
301,855 s en additionnant les trois durées d'intégration.

## Mesures du 21 décembre 2026

| Calcul | Pas | Référence unique (s) | Médiane avec cache (s) | Maximum avec cache (s) | Requêtes servies par le cache |
|---|---:|---:|---:|---:|---:|
| Rejeu de 21 h à minuit | 72 | 13,555 | 0,901 | 1,131 | 1 307 486 sur 1 330 953 (98,24 %) |
| Maintien en J2 | 576 | 129,081 | 6,660 | 8,394 | 11 031 669 sur 11 069 771 (99,66 %) |
| Hausse en J2 | 576 | 159,219 | 6,201 | 9,056 | 10 712 889 sur 10 809 212 (99,11 %) |

Les trois sommes mesurées valent 10,387 s, 16,616 s et 15,727 s. Chaque
somme porte sur les trois intégrations réalisées lors du même passage.
Le [rapport](rapport.json) donne les temps individuels, les compteurs
et les empreintes des pas. Les compteurs de chaque calcul se répètent
à l'identique. Le pic résident des processus avec cache atteint au plus
17 272 Kio. Sur le même exécutable, un passage supplémentaire des
72 pas sans cache prend 11,310 s et restitue également les mêmes
lignes et l'archive de minuit.

Le chronomètre du banc inclut l'observation et la sérialisation des pas,
hors initialisation, écriture de l'archive et contrôle final des sorties.
Les mesures sont exploratoires sur un poste partagé, avec deux CPU sans
affinité. Les références historiques et les répétitions ne forment pas
des paires alternées. Elles ne suffisent pas à établir un délai garanti.
L'exécutable du banc instrumenté porte l'empreinte SHA-256
`8e68bcd56460b8ed92039a3c30b0fde7f33e583b565cd0f2a9dd776abecdcb33`.

Le banc instrumenté cible la reprise du 582 dans le noyau. La
[version utilisée par le service d'étude](../../../../../back/crates/gazflow-study/src/gerg_cache.rs)
est activée à [l'intégration](../../../../../back/crates/gazflow-study/src/transient.rs)
pour GERG direct sans transport ni thermique. Ces durées ne mesurent
pas l'API ni les autres modèles de gaz.

## Principe du banc

Le [même rejeu](../replan42/README.md) conserve les 278 conduites, le gaz H,
la température de 288,15 K et les pas Euler implicite de 150 s. Le banc
remplace uniquement l'adaptateur de l'équation d'état. Il garde les mêmes
équations, solveurs, seuils et sorties détaillées.

Le [cache expérimental](gerg.rs) est local à une étude et réservé à une
seule composition. Il compare les 21 fractions molaires bit à bit.
Pour une composition différente, l'évaluation passe directement à GERG.
Pour la composition retenue, la clé contient les représentations binaires
de la pression absolue et de la température. Aucune valeur n'est arrondie.
L'état complet, y compris les dérivées, provient de
[GERG-2008](../../../../../back/crates/gazflow-core/src/gas/eos/gerg.rs).
Seuls les succès sont mémorisés. Le cache retire la plus ancienne
insertion lorsqu'il doit dépasser 4 096 entrées. La vérification
stationnaire ne préchauffe pas le calcul transitoire, car le programme
vide le cache et ses compteurs avant chaque intégration.

Les compteurs portent sur les appels de cette composition à l'adaptateur
pendant la simulation. Une requête servie sans inversion compte comme
un succès du cache. Les appels internes directs à d'autres fonctions
thermodynamiques, dont le calcul calorique de station, sont hors compteur.

## Reproduction

Dans une copie jetable, reproduire d'abord [le banc de référence](../replan42/reproduction.md),
y compris son audit. Conserver les journaux et les états de référence
en lecture seule. Dans cette même copie, depuis la racine du dépôt,
produire un deuxième exemple avec le [correctif](cache42.patch).

```sh
set -eu
src=back/crates/gazflow-io/examples
lot=docs/science/validation/planning/cache42
test ! -e "$src/cache42.rs"
test ! -e "$src/gerg.rs"
cp "$lot/gerg.rs" "$src/gerg.rs"
patch -s -o - "$src/replan42.rs" < "$lot/cache42.patch" > "$src/cache42.rs"
echo "436821e67410c101b04c26bf90380a18c755fbdc941d7f6a0e1eed25cbea9fed  $src/cache42.rs" | sha256sum -c -
```

Utiliser le conteneur backend sous le [quota du projet](../../../../testing/cpu-budget.md),
à deux CPU sans affinité. Monter le point C12 sous `/steady` et le
dossier de résultats de référence sous `/ref` en lecture seule. Monter
un dossier neuf sous `/out` en écriture. Depuis `/app/back`, exécuter
les trois séries ci-dessous. Le premier répertoire est le seul à
recevoir aussi le contrôle direct sans cache.

```sh
set -eu
unset CACHE42_DIRECT
cargo build --offline --locked --release -p gazflow-io --example cache42
bin=target/release/examples/cache42
for dir in /out/pass1 /out/pass2 /out/pass3; do
  mkdir "$dir"
  "$bin" /steady estimate /ref/h21.json /ref/mesures.json "$dir/h24.json" > "$dir/estimate.jsonl" 2> "$dir/estimate.log"
  cmp "$dir/h24.json" /ref/estimate/h24.json
  "$bin" /steady hold "$dir/h24.json" > "$dir/hold.jsonl" 2> "$dir/hold.log"
  if test "$dir" = /out/pass1; then
    CACHE42_DIRECT=1 "$bin" /steady estimate /ref/h21.json /ref/mesures.json "$dir/h24-direct.json" > "$dir/direct.jsonl" 2> "$dir/direct.log"
    cmp "$dir/h24-direct.json" /ref/estimate/h24.json
  fi
  "$bin" /steady quarter "$dir/h24.json" > "$dir/quarter.jsonl" 2> "$dir/quarter.log"
done
lot=/app/docs/science/validation/planning/cache42
python3 -B -m unittest discover -s "$lot" -v
python3 -B "$lot/compare.py" /ref /out/pass1 /out/pass2 /out/pass3
```

Le [lecteur](compare.py) compare chaque ligne brute aux pas de référence
et vérifie aussi l'empreinte publiée dans le [rapport initial](../replan42/rapport.json).
Seules les durées et la mémoire sont retirées des lignes de début et de fin.
Le lecteur exige aussi une archive de minuit identique à l'octet près.

[Graphique des six intégrations de J2](temps.svg) · Le [générateur](figure.py)
lit le rapport et vérifie l’échelle et les médianes. La commande
`python3 -B figure.py --check` contrôle la figure depuis ce répertoire.

## Effet de la sommation des stocks

Après [correction du stock](../../transient/c05/pilotage42/README.md#stock-publié),
un nouveau passage reprend les mêmes fichiers de 21 h et les mêmes mesures.
Sur les 72 pas de reprise avec et sans cache, puis les deux séries de 576 pas
avec cache, les 1 296 stocks changent d’au plus 2,981 × 10⁻⁸ kg. La comparaison
des lignes brutes retrouve les mêmes valeurs pour tous les autres champs
des pas. Les archives de minuit restent identiques à la référence. Les
intégrations de J2 ont pris 5,60 et 6,87 s sur ce passage isolé.

Conserver le premier passage historique sous `/avant`. Sur la version actuelle,
reconstruire l’exemple avec les mêmes correctifs, compiler et reprendre
uniquement le premier passage sous `/apres/pass1` avec les mêmes entrées.
Le [comparateur](stocks582.py) exige la présence d’un stock par échantillon,
limite l’écart à 10⁻⁶ kg et vérifie que le cache reste neutre sur la reprise.
Comparer aussi les empreintes des pas corrigés au [résultat](stocks582.json).

```sh
python3 -B "$lot/stocks582.py" /avant /apres/pass1 > /tmp/stocks582.json
cmp "$lot/stocks582.json" /tmp/stocks582.json
```
