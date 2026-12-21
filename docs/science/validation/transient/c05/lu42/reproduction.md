# Reproduction sur deux copies jetables

Le [préparateur](cas.py) prend le réseau XML public et le point stationnaire dérivé [echelle40](../echelle40/README.md#audit-et-limites-de-la-preuve). Utiliser son fichier `rejeu.json` sous les bornes d’étude. Le champ `result` de `jour.json` donne ici le même point. Il n’est pas nécessaire de refaire les 24 heures pour comparer le mélange.

Les deux sources de référence dans `back/crates/gazflow-core/src/quality` sont antérieures à la réutilisation de la LU. Les vérifier dans une copie séparée, avec le même reste du code et le même `Cargo.lock`.

```sh
cd back/crates/gazflow-core/src/quality
sha256sum -c <<'END'
197fc784047bc0c4ab8ea7c8bb5b7342d6d24e01e11db7cfedca7384ecc81899  mixing.rs
75b6be381dde6915fbae76e7dc1102d3106e2f176ac47442b1df48512adb3bfd  transport.rs
END
```

Dans le conteneur backend limité à deux CPU sans affinité, depuis `/app/back`, monter la référence sous `/ref`, la copie candidate sous `/app`, un répertoire de résultats neuf sous `/work`, le point stationnaire sous `/point.json` et le corpus sous `dat`. Garder les sources en lecture seule et préparer les copies dans l’espace temporaire du conteneur. Le dossier `target` doit être sur un volume accessible en écriture. Utiliser Python 3.11 ou plus récent. La génération n’écrit aucun XML dans le dépôt.

```sh
set -eu
export RAYON_NUM_THREADS=2 CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=1 OMP_NUM_THREADS=1
lot=/app/docs/science/validation/transient/c05/lu42
python3 -B "$lot/cas.py" dat/GasLib-4197-v1-20211129.net /point.json > /work/case.json
echo '02d77dda3432567707b7c6659c05b2717a1a385c3141a22a7692e030a419157d  /work/case.json' | sha256sum -c -
tmp=$(mktemp -d)
mkdir "$tmp/back"
cp -R Cargo.toml Cargo.lock crates "$tmp/back/"
ln -s /app/LICENSE "$tmp/LICENSE"
ln -s /app/docs "$tmp/docs"
cd "$tmp/back"
cp "$lot/essai.rs" crates/gazflow-core/tests/lu42.rs
export CARGO_TARGET_DIR=/app/back/target
for version in reference candidate
do
  src=/app
  if test "$version" = reference; then src=/ref; fi
  for unit in mixing transport
  do
    file="crates/gazflow-core/src/quality/$unit.rs"
    cp "$src/back/$file" "$file"
    touch "$file"
  done
  cargo test --offline --locked --profile validation -p gazflow-core --test lu42 --no-run
  bin=$(ls -t "$CARGO_TARGET_DIR"/validation/deps/lu42-* | grep -v '\.d$' | head -1)
  cp "$bin" "/work/$version"
done
python3 -B "$lot/compare.py" /work > /work/rapport.json
cargo test --offline --locked --profile validation -p gazflow-core --lib quality::mixing
cargo test --offline --locked --profile validation -p gazflow-core --test transient_transport --test transient_thermal_transport
```

Le [comparateur](compare.py) exige la même sérialisation des états et des bilans complets lors de l’échauffement, puis la même empreinte SHA-256 à chaque répétition. Les temps dépendent du processeur et de la charge. La reproduction octet par octet peut dépendre de l’architecture et de la chaîne de compilation. Les binaires, les données du réseau et les sorties individuelles restent hors dépôt.
