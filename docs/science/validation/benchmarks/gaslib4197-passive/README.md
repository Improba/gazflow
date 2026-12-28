# Passive steady-state benchmark GasLib-4197

The benchmark retains the 4,197 nodes and all 4,334 passive elements of the published network, including 3,537 pipes, 343 short connections, 426 valves, and 28 resistances. The only arcs removed are the 120 regulators and 12 compression stations. Their 258 endpoint nodes become authorized cut ports, with their incoming and outgoing capacities derived from the signed endpoints of the removed arcs. Both sides of a cut form boundaries of the passive benchmark. This synthetic case qualifies the passive solver. Active components and feasibility of a full GasLib nomination are subject to a separate study. [Public data and GasLib-4197 version](https://gaslib.zib.de/data.html)

## Construction of boundary conditions

[`generate_conditions.py`](generate_conditions.py) searches for components whose pressure ranges admit a profile close to hydrostatic equilibrium. With all valves open, some ranges do not overlap on this profile. With all valves closed, 83 of the 337 components have no authorized port. The generator starts from the second graph and reopens valves that connect compatible groups of ranges. It prioritizes groups without ports, separates them by identifier, and maintains at least a 0.01 bar overlap in the reduced pressure coordinate. This coordinate uses factor `exp(gz/χ)` with `χ = 145 000 m²/s²` in the search approximation. The solver receives the calculated anchoring pressure and evaluates its own GERG laws. All valves remain in the topology. The 152 closed valves are explicitly listed in [`conditions.json`](conditions.json). [Schmidt et al., §2.2.1, figures 11 to 13](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=10)

Each of the six fixed losses remains traversed in the declared direction, at 0.12 kg/s at the nominal point. The openings preserve these cuts from the graph, ensuring that a transfer between two authorized boundaries fixes the flow sign without specifying the initial state. The generator adds 50 local transfers of 0.02 kg/s between compatible ports or terminals within the same group, without involving any fixed loss. It first checks the port direction capacities using a conservative conversion of standard volumes. The solution provides 109 net non-zero injections or withdrawals, with a total injection of 1.72 kg/s across the passive network. Each component receives a single pressure, selected at a terminal or at a cut port of its group. All other designated ports receive their injections or withdrawals, and internal nodes outside cuts have a zero balance.

The 63 components yield 3,579 pressure groups after contraction. After the 63 anchor points, the system solves 3,516 pressures and 3 564 flow rates, totaling 7,080 unknowns and equations. The 152 closed valves preserve their flow and pressure difference bounds.

## Independent checks and measurements

The benchmark loads the topology from the published fingerprints in the project corpus. The volumetric flow bounds are converted using the GERG density of the test gas, pure methane at 101 325 Pa and 273.15 K. The benchmark verifier separately reevaluates the pipe and resistance equations and restores each nodal balance from signed flows. It solves Colebrook via bisection and recalculates pressure drops using the comparison EOS. It checks node pressure minima and maxima, pipe upper limits, arc and terminal flow bounds, port capacities and signs, the directions of the six fixed losses, as well as pressure equality at short connections and open valves. It requires exactly zero flow at closed valves and checks their pressure difference against `pressureDifferentialMax`. [Schmidt et al., §2.2.1, fig. 12](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=10)

The validator thresholds are 0.1 Pa for pressure laws and bounds, and `2e-8 kg/s` for mass balance and flow rate bounds. Both steady-state regimes converge at cold start in four iterations, without prior state or previous loss history recorded by the solver. The neighboring point amplifies the prescribed injections by 1% while preserving their signs, then converges at hot start in two iterations. The checks are outside of timing measurement. At cold start and at the neighboring point, pressures range from 1.417606 to 60.632886 bar absolute; the maximum deviation on laws is below `2,8e-6 Pa` and the maximum balance deviation is below `1,4e-17 kg/s`. The neighboring point injects 1.7372 kg/s, and each fixed loss carries 0.1212 kg/s.

The [initial scenario rejection certificate](../../diagnostics/gaslib4197-fixed-loss-branches/README.md) remains distinct. It establishes incompatibility between initial conditions and a published bound, but does not conclude that the passive topology is impossible.

Median time in milliseconds, using Rust 1.88 and the local Intel Core Ultra 7 155H processor. Each measurement employs 10 samples, 0.1 seconds of warm-up, and a target collection duration of 1 seconds per steady state regime.

| Docker configuration | GERG direct cold | GERG direct hot | GERG table cold | GERG table hot |
|---|---:|---:|---:|---:|
| 4 Rayon threads, CI protocol | 77.456 | 51.240 | 41.675 | 42.833 |
| 8 physical cores, 6 P and 2 E | 76.095 | 42.000 | 46.917 | 36.985 |

The second measurement fixes `--cpuset-cpus=0,1,3,6,8,10,12,13` on the Docker side and `RAYON_NUM_THREADS=8`. Both measurements use `OMP_NUM_THREADS=1`. The Criterion reports for GERG direct cold a 95% confidence interval of 68.607 to 86.413 ms and of 71.776 to 80.099 ms respectively. The cold runs meet the 300 ms target on this machine.

## Reproduction

From the repository root, after `scripts/fetch-import-corpus.sh`, the pinned pandapipes image provides NetworkX 3.4.2 to regenerate boundary data. The script loads no reference hydraulic state and writes only the neutral file of conditions.

```bash
docker build -t gazflow-lv-pandapipes:0.12.0 -f back/oracles/pandapipes/Dockerfile back/oracles
docker run --rm --network none --pull never --entrypoint python \
  -v "${GASLIB_DAT:-$PWD/back/dat}:/gaslib:ro" \
  -v "$PWD/docs/science/validation/benchmarks/gaslib4197-passive:/fixture:ro" \
  gazflow-lv-pandapipes:0.12.0 /fixture/generate_conditions.py /gaslib > /tmp/gaslib4197-conditions.json
cmp /tmp/gaslib4197-conditions.json docs/science/validation/benchmarks/gaslib4197-passive/conditions.json
docker compose run --rm --no-deps -T back cargo test --locked --release -p gazflow-io \
  --test steady_gaslib4197 --test steady_bench_conditions -- --nocapture
docker compose run --rm --no-deps -T -e RAYON_NUM_THREADS=4 -e OMP_NUM_THREADS=1 \
  back cargo bench --locked -p gazflow-io --bench steady_gaslib -- GasLib-4197 --noplot
```
