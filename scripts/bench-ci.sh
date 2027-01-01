#!/usr/bin/env bash
# Bancs Criterion suivis, mesurés dans Docker.
#
#   bench-ci.sh <sortie>
#       Compile puis mesure une fois la révision courante ; les estimations
#       Criterion sont écrites dans <sortie>/<banc>/new/estimates.json.
#   bench-ci.sh ab <racine-base> <sortie> [tours]
#       Compile d'abord la base (checkout dans <racine-base>) puis la révision
#       courante, et seulement ensuite mesure les deux en tours alternés
#       A B, B A, A B… dans <sortie>/base/tour-N et <sortie>/tete/tour-N.
#       Les deux révisions suivent le protocole de CE script (mêmes bancs,
#       options et fils) ; chacune tourne dans son propre projet Compose, avec
#       ses sources et ses données. Si la base ne compile pas, ou si son banc
#       échoue, ses mesures manquantes donnent un avertissement et
#       compare-bench.py ne compare que les tours appariés (ou aucun).
#
# Variables : BENCH_ROUNDS (tours, 4 par défaut), BENCH_THREADS (fils Rayon,
# 2 par défaut), BENCH_CRITERION_ARGS (options Criterion communes).
set -euo pipefail

head_root=$(cd "$(dirname "$0")/.." && pwd)
# One host budget for both revisions, including older Compose configurations.
threads=$(python3 -B "$head_root/scripts/cpu/budget.py" --benchmark-threads --threads "${BENCH_THREADS:-2}")
bounded=(docker compose run --rm --no-deps -T
    -e "CARGO_BUILD_JOBS=$threads" -e "RAYON_NUM_THREADS=$threads" -e RUST_TEST_THREADS=1
    -e OMP_NUM_THREADS=1 -e OPENBLAS_NUM_THREADS=1 -e MKL_NUM_THREADS=1)
echo "Criterion CPU limit: $threads"
# Durées courtes : la répétition vient des tours alternés. Les groupes qui fixent
# leurs propres durées (sparse_saddle) les gardent.
read -r -a criterion <<<"${BENCH_CRITERION_ARGS:---warm-up-time 1 --measurement-time 2 --sample-size 50}"

warn() {
    echo "::warning::$*" >&2
}

# Récupère les données, construit l'image et compile les bancs sans les lancer.
# Chaque commande est contrôlée : la fonction peut être appelée sous `if`, où `set -e` ne joue plus.
prepare() {
    local root=$1
    echo "--- Compilation des bancs : $root ---"
    if [[ -x "$root/scripts/fetch-import-corpus.sh" ]]; then
        "$root/scripts/fetch-import-corpus.sh" || return 1
    fi
    (cd "$root" && docker compose build back) || return 1
    (cd "$root" && "${bounded[@]}" back \
        cargo bench --locked --no-run -p gazflow-core --bench sparse_saddle --bench gas_eos) || return 1
    (cd "$root" && "${bounded[@]}" back \
        cargo bench --locked --no-run -p gazflow-io --bench steady_gaslib) || return 1
}

# Mesure une révision déjà compilée ; les estimations vont dans <destination>.
measure() {
    local root=$1 destination=$2
    mkdir -p "$destination" || return 1
    destination=$(cd "$destination" && pwd) || return 1
    echo "--- Mesure : $root -> $destination ---"
    local run=("${bounded[@]}"
        -e CRITERION_HOME=/measurements -v "$destination:/measurements" back)
    (cd "$root" && "${run[@]}" cargo bench --locked -p gazflow-core \
        --bench sparse_saddle --bench gas_eos -- --noplot "${criterion[@]}") || return 1
    (cd "$root" && "${run[@]}" cargo bench --locked -p gazflow-io \
        --bench steady_gaslib -- --noplot "${criterion[@]}") || return 1
}

if [[ "${1:-}" != ab ]]; then
    destination=${1:?usage: bench-ci.sh <sortie> | bench-ci.sh ab <racine-base> <sortie> [tours]}
    prepare "$head_root"
    measure "$head_root" "$destination"
    exit 0
fi

base_root=$(cd "${2:?racine de la base manquante}" && pwd)
output=${3:?répertoire de sortie manquant}
rounds=${4:-${BENCH_ROUNDS:-4}}
[[ "$rounds" =~ ^[1-9][0-9]*$ ]] || { echo "Nombre de tours invalide : $rounds" >&2; exit 2; }
mkdir -p "$output"
output=$(cd "$output" && pwd)

# Compiler d'abord : aucune compilation ne s'intercale ensuite entre deux mesures.
base_ok=true
if ! prepare "$base_root"; then
    warn "la base ne compile pas avec le protocole de la tête : mesures de la tête seules"
    base_ok=false
fi
prepare "$head_root"

for ((tour = 1; tour <= rounds; tour++)); do
    if ((tour % 2)); then order=(base tete); else order=(tete base); fi
    for side in "${order[@]}"; do
        if [[ "$side" == tete ]]; then
            measure "$head_root" "$output/tete/tour-$tour"
        elif $base_ok && ! measure "$base_root" "$output/base/tour-$tour"; then
            warn "le banc de la base a échoué au tour $tour : base ignorée pour la suite"
            rm -rf "$output/base/tour-$tour"
            base_ok=false
        fi
    done
done
