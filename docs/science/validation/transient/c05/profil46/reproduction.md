# Mesure d’une journée complète

Utiliser la [préparation stationnaire](../echelle40/README.md#reproduction)
jusqu’à la création du fichier `amorce-intermediaire.json`. Conserver
`$OUT` et le corpus local. Préparer une copie temporaire de la révision
`ac75ff5` depuis la racine du dépôt. Le [correctif](mesurer.patch) ne
sert qu’à ce profilage. Il consomme les compteurs `d14-timings` de
chaque tentative, y compris les refus. L’empreinte des valeurs de
l’amorce intermédiaire, imprimée par `amorce.py`, vaut
`f48c60dfdfed34512949fe86bdf11c1e5ed9322cf9c8d0c199568df87adbf957`.

```sh
set -eu
d=docs/science/validation/transient/c05/profil46
tmp=$(mktemp -d)
git archive ac75ff5 back docs LICENSE | tar -x -C "$tmp"
git -C "$tmp" apply "$PWD/$d/mesurer.patch"
cp -R "$d" "$tmp/$d"
mkdir -p "$tmp/back/dat" "$tmp/back/target"
```

Dans le conteneur backend limité à deux CPU partagés et 6 Gio de mémoire,
monter `$tmp` en lecture seule sous `/app`, le corpus en lecture seule
sous `/app/back/dat`, un volume inscriptible sous `/app/back/target`,
les caches Cargo préparés et `$OUT` sous `/preuve`. Le profil utilise
Python 3.11 ou plus récent. Exécuter depuis `/app/back`.

```sh
set -eu
export RAYON_NUM_THREADS=2 CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=1 OMP_NUM_THREADS=1
cargo build --offline --locked --release -p gazflow-io --example echelle40 --features d14-timings
c=/app/docs/science/validation/transient/c05
p=$c/pilotage42
target/release/examples/echelle40 "$c/echelle40/commandes.json" \
  /preuve/amorce-intermediaire.json /preuve/run.json "$c/echelle40/bornes.json" \
  jour "$p/commandes.json" 2>/preuve/run.log
python3 -B "$p/stocks.py" /preuve/run.json
python3 -B "$p/bilan.py" --stock-compense dat /preuve/run.json "$p/commandes.json" \
  --verdict > /preuve/bilan.json
python3 -B "$c/profil46/profil.py" /preuve/run.log /preuve/run.json > /preuve/rapport.json
```

Le [lecteur](profil.py) vérifie l’empreinte publique après neutralisation
des durées et de la mémoire, puis contrôle la chronologie des tentatives,
les motifs, les étages et les fins de pas. Le journal donne des couples
(nombre d’appels, nanosecondes) sur le fil appelant. Le rapport les
convertit en secondes. Le temps de chaque tentative couvre `study.trial`,
hors écriture de sa ligne de journal et observation des résultats.
L’intégration inclut également ces coûts et les contrôles entre tentatives.

Les durées sont inclusives. Les opérations `newton_*` sont comprises
dans `newton_total`. Le transport comprend les avances à débits fixes
(`advance`), qui comprennent les intervalles jusqu’au prochain front ou
à l’échéance (`front`) et les inventaires. Chaque intervalle effectue
un mélange, des échanges et des déplacements. Un mélange supplémentaire
termine chaque avance. Ainsi `mix_total` recoupe `front`. Il comprend la
résolution (`mix_fields`) et la restitution des compositions avec contrôle
du bilan (`mix_check`). Les opérations linéaires préfixées `transport_`
sont incluses dans `mix_fields` sur ce cas isotherme sans suivi d’origine.
