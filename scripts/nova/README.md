# NoVa feasibility benchmark (Phase VIII-bis)

Independent bounded NoVa feasibility NLP, built directly from GasLib `.net`/`.scn` files and
solved with IPOPT on the pipe law from before 0.2.0. Feasibility of GasLib-582
`nomination_mild_618` under the corrected law remains unestablished. [Audit A-C9](../../docs/science/audit-2026-12.md#1-constats-critiques)

## Files

- `nova_pyomo.py` — Pyomo model (isothermal P², smooth `Q·sqrt(Q²+ε²)` reformulation,
  compressor ratio, CV reducer, mass conservation, gauge fixed at the scenario slack) and
  Phase-1 feasibility solve. Pins `OMP_NUM_THREADS=1` for reproducibility.
- `Dockerfile` — conda-forge image with Pyomo + IPOPT.
- `results/mild_618_ipopt_FEASIBLE.log` records a full-load point on this model.

## Run

```bash
# build the solver image (one-off)
docker build -t gazflow-nova scripts/nova

# solve mild_618 (paths are relative to the gazsim/ mount)
docker run --rm -v "$(pwd)":/work gazflow-nova /work/scripts/nova/nova_pyomo.py \
    --net  /work/back/dat/GasLib-582.net \
    --scn  /work/back/dat/Nominations-582-v2-20211129/nomination_mild_618.scn \
    --solver ipopt

# multistart (robustness on other / harder nominations)
docker run --rm -v "$(pwd)":/work gazflow-nova /work/scripts/nova/nova_pyomo.py \
    --net /work/back/dat/GasLib-582.net \
    --scn /work/back/dat/Nominations-582-v2-20211129/nomination_mild_618.scn \
    --multistart 8
```

## Historical Pyomo result for `nomination_mild_618`

IPOPT found a point feasible for the historical Pyomo model at full load (255.6 Nm³/s to the
slack sink_109): mass-conservation violation ≤ 2.6e-12, max nodal slack 3.4e-7 Nm³/s, 0 bound
violations, all marginal sinks in contract bounds (sink_88 40.99 bar [26,51], sink_83 41.01
[21,71], sink_108 40.99 [16,51], sink_122 74.01 [74,81], sink_125 63.47 [41,84]).

The NLP is non-convex: multithreaded IPOPT reaches the feasible point only ~20% of runs from a
naive uniform start (others stop at non-feasible local minima of the Phase-1 slack objective);
`OMP_NUM_THREADS=1` reproduced the point in five out of five runs. See the [validation
protocol](../../docs/science/validation.md) and [compressor diagnosis](../../docs/testing/gaslib-582-compressor-diagnosis.md).

## Model notes / approximations

- Pipe resistance `K = f·L·ρ_eff/(2·D·A²·1e10)` bar²·s²/m⁶ with `ρ_eff = 50` kg/m³ (~70 bar
  CH₄) and Swamee-Jain `f` at `Re = 1e7`. This is the historical GazFlow MVP law. The
  current standard-flow law uses a different resistance coefficient.
- Resistor arcs are approximated as quasi-transparent short pipes (drag factor not converted
  to the corresponding loss coefficient).
- Compressor fuel gas not modeled (flow continuity `Q_in = Q_out`).
- Control valve modeled as a bounded reducer (`P_out ≤ P_in`, `P_out ≤ pressureOutMax`,
  `P_out ≥ pressureInMin`). The model relaxes active-setpoint/bypass complementarity and
  allows reverse flow through control valves and compressor arcs.
- Valves assumed open (NLP relaxation; the MINLP binary decision is not exercised).

## Options

- `--dump-pressures PATH` — write the solved pressures as JSON `{node_id: bar}` (all nodes).
  Used to feed the in-repo solver's warm-start hook.
- `--multistart N` — run N starts (seed 0 = uniform 70 bar; seeds 1..N = random within
  bounds); stop at the first feasible point. The NoVa NLP is non-convex, so multistart
  improves the chance of finding a feasible point.
- `--rho-eff RHO` — override the effective density (default 50; GazFlow's dynamic ρ is ≈ 54
  at 70 bar). Note: higher ρ makes the naive-start solve harder (the feasible manifold
  shifts); combine with `--multistart`.
- `--per-pipe-rho-from FILE` computes per-pipe `ρ(P_moy)` (Papay, pure CH₄) from prior
  pressures for the historical Phase VIII-ter warm-start experiment.

## Warm-starting the in-repo solver (Phase VIII-ter)

The in-repo `compressor_diag` accepts `GAZFLOW_INITIAL_PRESSURES_FILE=PATH` (JSON
`{node_id: pressure_bar}`) to seed its Newton from an external point. Combined with
`GAZFLOW_CONTINUATION_SCALES=1.0` (direct solve) and the `phase-viii-ter-warmstart` bench tag,
the historical penalty-Newton run diverged from the Pyomo warm start to a residual of about
69.8 before returning an error. The **product path** (HTTP / WS NoVa) now escalates to IPOPT on the
in-repo model (`feature nlp-ipopt`); `compressor_diag` still does **not**. See
`docs/science/validation.md` (Phase VIII-ter).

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
