# NoVa studies

The v2 kernel uses IPOPT to propose controls, then replays these controls in the simulator. The documentation specifies bounds, margins, discrete states, and certification criteria. [Verification of a nomination](../../docs/science/model/08-nova.md)

Independent comparisons use GasModels.jl with the declared flow law in each case. For complete nominations of GasLib-40 and GasLib-135, the script re-introduces the nominal flow from each source and leaves pressures within their intervals. [Comparison of nominations](../../back/oracles/gasmodels/full_nomination.jl)

The `results/mild_618_ipopt_FEASIBLE.log` and `results/mild_618_feasible_pressures.json` files are archives of the historical Pyomo model. This model used a prior resistance of 0.2.0, a constant effective density, and different assumptions about equipment. [Model and computation image in revision 45037d4](https://github.com/Improba/gazflow/tree/45037d4/scripts/nova)

## Verify NoVa in Docker

The backend image installs Ipopt and activates the Cargo `nlp-ipopt` feature for the server. After modifying the Dockerfile, rebuild the image.

```bash
docker compose build back
docker compose run --rm --no-deps back cargo test --locked \
  -p gazflow-server --test api_v2 --features nlp-ipopt
```

The result distinguishes feasible points after replay, proofs of infeasibility, and searches without verified points. [Response contract](../../docs/architecture/api-v2.md)
