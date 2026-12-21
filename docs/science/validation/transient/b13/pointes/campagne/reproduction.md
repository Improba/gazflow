# Rejouer la campagne GasLib-135

[Protocole avant lancement](plan.json) · [Correctif du banc D14](lanceur.patch) · [Lanceur des calculs](campagne.py) · [Vérification des sources](sources.py) · [Contrôle B13 des sorties](controle.py)

## Sources et image

Préparer une copie de la révision `13c25531a37abe0ff63b438ac04811d2e6180b25`
et les données GasLib selon le [protocole D14](../../../../benchmarks/d14-full-networks/README.md).
Le répertoire des résultats doit être neuf et réservé à la campagne dans le
conteneur. Les commandes suivantes supposent que `src` désigne la copie,
`out` le répertoire des résultats et `support` ce répertoire documentaire.
Exécuter les commandes de préparation depuis le dépôt Git qui contient
la révision.

```sh
D=docs/science/validation/benchmarks/d14-full-networks
BENCH=back/crates/gazflow-io/benches/d14_full_networks.rs
cp "$support/plan.json" "$support/campagne.py" "$support/sources.py" "$out/"
python3 -B "$out/sources.py" "$src" > "$out/sources.json"
patch --fuzz=0 -o "$out/d14-proof.rs" "$src/$BENCH" < "$support/lanceur.patch"
python3 -B "$src/$D/measure_d14.py" host --shared > "$out/host.json"
docker image inspect gazsim-back:latest --format '{{.Id}}' > "$out/image.txt"
```

Le conteneur utilise le corpus dans `$src/back/dat`, les caches du
[banc D14](../../../../benchmarks/d14-full-networks/README.md) et un
répertoire `$out` accessible en écriture. Le programme contrôle
le quota de deux CPU et l’affinité héritée de l’hôte. Actualiser les
dates des deux bibliothèques dans la copie pour obtenir une compilation
même si le volume Cargo contient déjà des artefacts.

```sh
find "$src/back/crates/gazflow-core" "$src/back/crates/gazflow-io" \
  -type f -name '*.rs' -exec touch {} +
GAZFLOW_CPU_HOST_CAPACITY=$(python3 -c '
import json, sys
host = json.load(sys.stdin)
print(min([len(host["cores"]), *host["quotas"]]))
' < "$out/host.json")
export GAZFLOW_CPU_HOST_CAPACITY
docker run --rm --cpus=2 --memory=6g --network none \
  -v "$src/back:/app/back:ro" -v "$src/docs:/app/docs:ro" \
  -v "$src/scripts:/app/scripts:ro" -v "$src/LICENSE:/app/LICENSE:ro" \
  -v "$src/front/src/fixtures:/app/front/src/fixtures:ro" \
  -v "$out:/results" -v "$out/d14-proof.rs:/app/$BENCH:ro" \
  -v gazsim_cargo-registry:/usr/local/cargo/registry \
  -v gazsim_cargo-git:/usr/local/cargo/git \
  -v gazsim_b14active-target:/app/back/target \
  -w /app/back -e CARGO_HOME=/usr/local/cargo -e CARGO_NET_OFFLINE=true -e CI=1 \
  -e GAZFLOW_CPU_HOST_CAPACITY -e GAZFLOW_CPU_SHARE=1 -e GAZFLOW_CPU_QUOTA=2 \
  -e OMP_NUM_THREADS=1 -e OPENBLAS_NUM_THREADS=1 -e MKL_NUM_THREADS=1 \
  -e RAYON_NUM_THREADS=2 -e CARGO_BUILD_JOBS=2 -e RUST_TEST_THREADS=1 \
  -e GAZFLOW_MAX_CONCURRENT_SIMULATIONS=1 -e TOKIO_WORKER_THREADS=2 \
  gazsim-back:latest bash -eu -c '
    E=docs/science/validation/transient/b13
    D=docs/science/validation/benchmarks/d14-full-networks
    export PYTHONPATH="/app/$E:/app/$D"
    read -r quota period </sys/fs/cgroup/cpu.max
    test "$quota" = "$((2*period))"
    cargo bench --locked -p gazflow-io --features nlp-ipopt \
      --bench d14_full_networks --no-run --message-format=json \
      > /results/build.jsonl 2> /results/build.log
    python3 -B /results/campagne.py extract
    python3 -B /results/campagne.py run
  '
```

Le lanceur préserve chaque tentative, y compris les chauffes et les
rejets, sous `runs/<pointe>/<bras>/`. `samples.json` contient
les pressions, débits et stocks aux fins de chaque pas accepté lorsque
le moteur rend une série. `record.json`, `stderr.log` et `meta.json`
conservent le diagnostic, le statut de sortie, le chronométrage et les
empreintes. Le banc compte séparément le seuil historique de 2 s.
Son statut de sortie peut donc être 1 même pour une journée complète
qui respecte les seuils numériques.

## Relire les exports

Avec Python 3.11 ou supérieur sur l’hôte, depuis le même dépôt.

```sh
PYTHONPATH="$src/$D" python3 -B "$support/controle.py" "$out" > "$out/relecture.json"
```

Le contrôle restitue toutes les tentatives dans le JSON, localise les
maxima et renvoie 1 si un bras manque ou si un calcul manque les seuils
B13. Un rejeu compare les empreintes des trajectoires et les écarts sur
les 24 heures communes. Les durées peuvent varier avec la charge du poste.
