# R21 · GazFlow calculation of reflected waves at both end caps

**The frictionless engine does not reproduce the measured decay.** On the finest grid, pressure excursions retain between 77 and 113 % of their amplitude after two periods, compared with 51 to 56 % read from the [oscillograms of Yoshioka and Morikawa](../README.md). All six frictionless runs finish. Differences from measurements exceed the report’s reading sensitivity ranges on all three grids.

## Measurements and simulation at N = 32

| Network and bottom | Period read / calculated in ms | Calculated excursions in mmCE | Last / first read | Last / first calculated |
| --- | ---: | ---: | ---: | ---: |
| I, P2 | 4.77 / 4.39 | 266, 271, 274 | 55 % | 103 % |
| I, P3 | 4.77 / 4.39 | 266, 271, 274 | 56 % | 103 % |
| II, P2 | 6.13 / 6.16 | 326, 365, 369 | 52 % | 113 % |
| II, P3 | 5.88 / 5.43 | 249, 204, 192 | 51 % | 77 % |

On II, arm 2 is twice as long as arm 3. The average calculated period at bottom 2 deviates by 0.03 ms from the central reading, but it is composed of two very different intervals: 7.05 ms and 5.28 ms. The agreement of the mean alone is insufficient to validate return times. The periods of network I and bottom 3 of network II lie below the reading range at N = 32. Ratios above 100% indicate an increase between two local excursions. These extrema may depend on mode superposition and numerical dispersion. They do not measure network energy.

## Mesh refinement and selection of extrema

| Network and bottom | Period in ms at N = 8 / 16 / 32 | Ratio in % at N = 8 / 16 / 32 | Mean absolute deviation in Pa, from 8 to 16 / from 16 to 32 |
| --- | ---: | ---: | ---: |
| I, P2 and P3 | 4.43 / 4.40 / 4.39 | 107 / 104 / 103 | 152 / 111 |
| II, P2 | 6.18 / 6.18 / 6.16 | 114 / 114 / 113 | 146 / 110 |
| II, P3 | 5.30 / 5.30 / 5.43 | 88 / 86 / 77 | 99 / 69 |

The mean absolute pressure deviation at common instants decreases, but it remains between 7 and 11% of the 980.665 Pa level. **The extrema are not stabilized.** At bottom 3 of II, the last trough reaches a window boundary at N = 16. The transition from 16 to 32 cells shifts the ratio more than the transition from 8 to 16. On all other paths, no extremum of the primary selection reaches a boundary.

Advancing the windows by one cycle at N = 32 results in ratios of 103% on I, 124% on II P2, and 109% on II P3. In the last two cases, the first peak occurs at the initial boundary, at rest. The choice of cycle can therefore reverse the variation trend of extrema in II P3, without recovering the measured decay.

The maximum observed value of |u|/343 at pipe nodes remains below 0.020, and that of the accumulated mass defect is below 7.2 × 10⁻¹⁶ of the initial inventory. These checks apply to accepted time steps. They do not verify heat exchanges or valve dynamics.

## Exploratory counter-test with friction

The [second series](visqueux.json) maintains the same conditions and windows, using the [Darcy friction from the engine](../../../../../../../back/crates/gazflow-core/src/elements/friction.rs). The dynamic viscosity is fixed at 1.29187 × 10⁻⁵ Pa·s, corresponding to 15 mm²/s at the reference density of the substitute gas. The roughness is zero. The law employs laminar flow up to Re = 2 000, followed by a gradual transition and Colebrook-White correlation starting at Re = 4 000. The CSV does not provide the local Reynolds number. The observed effect should not be attributed solely to the turbulent branch of the law.

| Network and bottom | Excursions at N = 32 in mmCE | Ratio in % at N = 8 / 16 / 32 | Mean absolute deviation in Pa, from 8 to 16 / from 16 to 32 |
| --- | ---: | ---: | ---: |
| I, P2 and P3 | 242, 236, 229 | 98.3 / 95.7 / 94.6 | 134 / 97 |
| II, P2 | 305, 323, 308 | 101.6 / 102.2 / 101.3 | 128 / 97 |
| II, P3 | 233, 180, 161 | 79.2 / 77.4 / 69.1 | 88 / 60 |

**Friction reduces the ratios without recovering the observed decay.** On the four paths and three grids, each ratio remains above the corresponding upper reading limit. On II P3 at N = 32, the ratio of 69.1% remains above the limit of 62.2%. Sensitivity to cycle choice persists. Advancing the windows yields, at N = 32, respectively 94.1%, 111.2%, and 97.6%.

All six friction-based calculations converge. The retained minimum times remain identical to those in the frictionless case at step resolution, including the minimum at the window edge of II P3 at N = 16. The maximum of |u|/343 remains below 0.019, and that of the accumulated defect below 6.2 × 10⁻¹⁶ of the initial inventory. This quasi-steady-equation of state does not resolve oscillating viscous diffusion or heat exchanges.

## What the solver computes

The [Rust example](../../../../../../../back/crates/gazflow-core/examples/ondes45.rs) builds the two three-pipe networks from the [air expansion tests](../README.md). The steady-state solver initializes equilibrium, then `TransientStepper` imposes a drop of 980.665 Pa at the inlet. The downstream flows remain at zero. The calculation uses the internal junction of the solver and ordinary inertial cells on each pipe, including those of 15 cm length.

**The wave speed is imposed.** A nominal molar composition of N₂/O₂ at 79/21 is retained, but the specific gas constant of the perfect gas is replaced by 343²/293.15 ≈ 401.3 J/(kg·K). The isothermal engine then sees a speed of 343 m/s, as in the first comparison mode. This substitution also alters the density and the linepack. Thus, the propagation does not test a prediction of air properties.

The [protocol](protocole.md) defines the meshes, extremum windows, and selection of oscillations. Reference conditions are hypothetical, including ambient pressure, temperature, and valve opening amplitude. Time steps are approximately 109.3, 54.7, and 27.3 µs. The time horizon is 24.49 ms. At each doubling of N, both the time step and mesh size are halved. Spatial and temporal effects are not separated by the errors.

The [pruning](analyser.py) uses all accepted steps without smoothing. It compares the times between troughs and the ratio of excursions, independent of the absolute pressure origin. The ordering of cycles in the oscillogram remains hypothetical. If two values are exactly equal, the first is taken. An extremum at the edge of its window may indicate poor positioning. The advanced window of Network II starts at rest at t = 0.

The [thermoviscous variant](../methode.md) belongs solely to the first mode calculation. No engine law has been modified. The three pipes have identical cross-sections, except for the [search separator](../../rupture40/methode.md). These small oscillations do not validate strong rupture or sonic discharge scenarios. The [rejections E06](../../README.md) remain.

## Replay

Starting from the root of the repository, on the Docker benchmark. All six complete series are required for each variant. An interruption does not provide partial metrics.

```sh
set -eu
d=docs/science/validation/transient/e06/ondes45/moteur
tmp=$(mktemp -d)
docker compose run --rm --no-deps -T back cargo run -q --profile validation -p gazflow-core --example ondes45 > "$tmp/moteur.csv"
(cd "$d" && python3 -B -m unittest -v test_analyser.py)
python3 -B "$d/analyser.py" < "$tmp/moteur.csv" > "$tmp/rejeu.json"
diff -u "$d/resultats.json" "$tmp/rejeu.json"
docker compose run --rm --no-deps -T back cargo run -q --profile validation -p gazflow-core --example ondes45 -- --visqueux > "$tmp/visqueux.csv"
python3 -B "$d/analyser.py" < "$tmp/visqueux.csv" > "$tmp/visqueux.json"
diff -u "$d/visqueux.json" "$tmp/visqueux.json"
```

The [summary](resultats.json) presents six significant digits for the numerical replay. Measurement readings are limited to the precision of the [original figures](../methode.md). The signed error fields are defined as calculated value minus reading. The error toward 2N is expressed in Pa, while the excursion ratio is dimensionless. The balance reports, from the initial inventory, the maximum absolute value of the cumulative mass defect sum from the engine.
