# Rejouer les deux plans de 48 heures

Utiliser la [procédure C12](../../nominations/c12-582/README.md#reproduction-et-provenance) pour vérifier les fichiers publics de GasLib-582 et obtenir `c12-582.jsonl`. Ce journal contient le point stationnaire avec compression et soutirages publiés. Le monter dans un répertoire de résultats neuf, accessible en écriture dans le conteneur sous `/evidence`. Ne pas versionner les XML, les journaux ni les exécutables.

Depuis la racine d’une copie de travail jetable, générer le banc de 48 h. Le programme C12 d’origine reste intact. Le premier correctif introduit la commande du régulateur, le second resserre Newton et le troisième allonge le calendrier et la durée d’intégration.

```sh
set -eu
src=back/crates/gazflow-io/examples
lot=docs/science/validation/planning/actif40
base=$lot/../decision38
tmp=$(mktemp -d)
test ! -e "$src/actif40.rs"
patch -s -o - "$src/c12_day_582.rs" < "$base/decision38.patch" > "$tmp/decision38.rs"
patch -s -o - "$tmp/decision38.rs" < "$base/newton.patch" > "$tmp/decision38_strict.rs"
patch -s -o - "$tmp/decision38_strict.rs" < "$lot/continu.patch" > "$src/actif40.rs"
echo "960972d8e49dc4ea27b0af19eb1ba31dba13e0d5a06c7b8c4a8e5a0f680e7428  $src/actif40.rs" | sha256sum -c -
```

Dans le conteneur backend limité à deux CPU sans affinité, depuis `/app/back`, avec le corpus sous `dat/` et les documents sous `/app/docs`, exécuter successivement les deux simulations. Chacune appelle une seule fois le solveur transitoire pendant 172 800 s. Les journaux détaillés occupent environ 250 Mio en tout.

```sh
set -eu
export RAYON_NUM_THREADS=2 CARGO_BUILD_JOBS=2 OMP_NUM_THREADS=1
lot=/app/docs/science/validation/planning/actif40
python3 -B -m unittest discover -s "$lot" -v
cargo build --locked --release -p gazflow-io --example actif40
for plan in hold quarter
do
  target/release/examples/actif40 /evidence/c12-582.jsonl "$plan" 150 > "/evidence/$plan.jsonl"
done
python3 -B "$lot/campagne.py" /evidence/c12-582.jsonl dat \
  /evidence/hold.jsonl /evidence/quarter.jsonl > /evidence/rapport.json
```

Le code 2 signale des pièces inexploitables, y compris une commande, une horloge ou un service modifiés. Le code 1 produit un rapport avec les motifs de refus et `economics: null`. Le code 0 ouvre la comparaison. Une décision à `null` sous un barème indique alors que l’écart de coût ne dépasse pas le seuil numérique.

Comparer les champs `samples_sha256` du rapport local au [rapport de référence](rapport.json). Ils couvrent les 1 152 lignes de pas par plan. Les empreintes des journaux entiers dépendent aussi du temps, de la mémoire et du journal stationnaire. Le lecteur impose en plus l’égalité binaire des 576 premiers pas avec le [rejeu strict de 24 h](../decision38/quarterstrict.json). Une autre chaîne de compilation ou architecture peut empêcher cette reproduction exacte.

Le contrôle de chaque journal reprend les sept altérations du lecteur C12 au premier pas, dont le combustible masqué, la pression, la densité et le débit d’un client. Les [tests du banc](test_campagne.py) incluent une rupture d’horloge à minuit, une commande altérée le deuxième jour, deux erreurs de service qui se compensent et un défaut du deuxième jour masqué par le cumul.

## Contre-épreuve du deuxième jour

Conserver la même copie jetable. Depuis sa racine, produire le [banc modifié](revision.patch). Le [protocole complémentaire](revision.json) ne change que le deuxième jour du plan à hausse quotidienne. L’unique calendrier contient les deux jours dès le départ afin de tester si la modification future laisse tous les pas antérieurs inchangés.

```sh
set -eu
src=back/crates/gazflow-io/examples
lot=docs/science/validation/planning/actif40
test ! -e "$src/revision40.rs"
patch -s -o - "$src/actif40.rs" < "$lot/revision.patch" > "$src/revision40.rs"
echo "4d6a3a22b2ed5e9f700f770769a84a02714be90a88834ca29efff8ee0c5a9769  $src/revision40.rs" | sha256sum -c -
```

Dans le même conteneur backend et avec les mêmes limites, comparer le nouveau journal à celui de la hausse quotidienne.

```sh
set -eu
lot=/app/docs/science/validation/planning/actif40
cargo build --locked --release -p gazflow-io --example revision40
target/release/examples/revision40 /evidence/c12-582.jsonl switch 150 > /evidence/switch.jsonl
python3 -B "$lot/campagne.py" --revision /evidence/c12-582.jsonl dat \
  /evidence/quarter.jsonl /evidence/switch.jsonl > /evidence/contre.json
```

Le [second rapport](contre.json) mesure la différence `quarter_minus_variant_eur`, coût du plan à hausse quotidienne moins coût du plan révisé. Une valeur positive favorise la révision au-delà du seuil numérique. Le bloc `shared` porte sur les lignes complètes jusqu’à 27 h incluses. Le lecteur rejette une modification de la dernière de ces lignes et l’absence de divergence au pas suivant.
