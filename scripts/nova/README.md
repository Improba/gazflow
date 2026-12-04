# Études NoVa

Le noyau v2 utilise IPOPT pour proposer des commandes, puis rejoue ces commandes dans le simulateur. La documentation précise les bornes, les marges, les états discrets et les critères de certification. [Vérification d’une nomination](../../docs/science/model/08-nova.md)

Les comparaisons indépendantes utilisent GasModels.jl avec la loi de conduite déclarée dans chaque cas. Pour les nominations complètes de GasLib-40 et GasLib-135, le script réintroduit le débit nominé de chaque source et laisse les pressions dans leurs intervalles. [Comparaison des nominations](../../back/oracles/gasmodels/full_nomination.jl)

Les fichiers `results/mild_618_ipopt_FEASIBLE.log` et `results/mild_618_feasible_pressures.json` sont des archives du modèle Pyomo historique. Ce modèle employait la résistance antérieure à 0.2.0, une densité effective constante et des hypothèses différentes sur les équipements. [Modèle et image de calcul dans la révision 45037d4](https://github.com/Improba/gazflow/tree/45037d4/scripts/nova)

## Smoke in-repo IPOPT escalation (`nlp-ipopt`)

Le feature Cargo `nlp-ipopt` lie la lib C Ipopt (`coinor-libipopt-dev`). **Pas installé sur l'hôte par défaut.** L'image Docker Compose `back` (`docker/Dockerfile.back`) installe désormais Ipopt et lance le binaire avec `--features nlp-ipopt`. Après un changement de Dockerfile, reconstruire : `docker compose build back`.

```bash
# tests lib avec le feature (même image que le service back)
docker compose run --rm -e OMP_NUM_THREADS=1 back cargo test --workspace --locked --features gazflow-server/nlp-ipopt

# image smoke dédiée (optionnel, si on n'utilise pas Compose)
docker build -t gazflow-ipopt -f docker/Dockerfile.ipopt docker/

# micro-smoke : check + gates GAZFLOW_NOVA_IPOPT_ESCALATION + FFI two_node
./scripts/nova/smoke-ipopt-escalation.sh
```

Variables :

| Env | Rôle |
|-----|------|
| `GAZFLOW_NOVA_IPOPT_ESCALATION` | avec `nlp-ipopt` : `on-notsolved` (défaut) / `on` / `off` |
| *(pas de `GAZFLOW_NOVA_IPOPT`)* | n'existe pas ; ne pas confondre |

`finalize_nova_verdict` (API REST / WS) utilise IPOPT comme chercheur NoVa quand Newton n'établit pas de point (`OnNotSolved` par défaut si le binaire est compilé avec `nlp-ipopt`). `compressor_diag` **ne branche pas** cette escalade. `GAZFLOW_NOVA_IPOPT_ESCALATION=off` désactive.
