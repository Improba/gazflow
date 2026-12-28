# R20 · Low-pressure mesh between two pressure regulators

The [benchmark E05](../README.md) controls a mesh, a cascade, and a diameter selection on distinct networks. This reference case combines them into a single steady-state calculation and adds a drawdown in the mesh. It verifies a flow reversal, a pressure limit, and the effect of a reinforcement at the same requested service.

## Results from December 21, 2026

The Rust test passes on six configurations within the backend container using two CPUs. The maximum deviations from reference are 0.000232 Pa and 9.51 × 10⁻¹⁵ kg/s, rounded up. In each case, the first pressure regulator operates. The nomination verifier accepts five configurations and rejects configuration 63 mm at 24 g/s with a margin of −185.05 Pa. Replacing it with 90 mm maintains the same drawdowns and increases the margin to +50 Pa.

| Low-path (mm) | Downstream demand (g/s) | Signed flow from `a` to `v` (g/s) | Mode of `r2` | Absolute pressure at `d` (Pa) | Minimum margin at `d` (Pa) |
| ---: | ---: | ---: | --- | ---: | ---: |
| 63 | 1 | −0.251543 | Regulates | 103 400.000 | +50.00 |
| 63 | 8 | +4.192832 | Regulates | 103 400.000 | +50.00 |
| 63 | 24 | +13.957065 | Fully open | 103 164.951 | −185.05 |
| 90 | 1 | −0.976619 | Regulates | 103 400.000 | +50.00 |
| 90 | 8 | +1.997258 | Regulates | 103 400.000 | +50.00 |
| 90 | 24 | +8.323851 | Regulates | 103 400.000 | +50.00 |

## Network and reference

```text
                  a (soutirage de 3 g/s)
                 / \
s (3 200 Pa rel) r1 u   v r2 d (soutirage de 1, 8 ou 24 g/s)
                 \ /
                  b
```

Each of the four horizontal pipes is 175 m long. The two pipes on the upper route retain an internal diameter of 75 mm. Both pipes on the lower route change from 63 to 90 mm. The ideal gas is synthetic, with R = 500 J/(kg·K) and T = 300 K. The Darcy friction factor is fixed at 0.02 and convection is disabled. The ideal pressure regulators are oriented from left to right, with gauge setpoints of 2 675 Pa for `r1` and 2 075 Pa for `r2`. The minimum gauge pressure at customer `d` is 2 025 Pa. The test converts from a uniform atmospheric pressure of 101 325 Pa. The reference then compares the absolute and gauge results.

The reference [Python](reference.py) solves the pressure-squared law to 50 decimal digits. For a pipe, the algebraic loss is `K q |q|`, with `K = λ L R T / (D A²)`. If `x` is the signed flow rate from `a` to `v` and `Q` is the withdrawal at `d`, the upper branch has `x + 0,003` at the upstream section and `x` at the downstream section. The lower branch has `Q − x` at both sections. At equilibrium, both paths have the same algebraic loss. Their difference strictly increases with `x`, leading to a unique root determined by dichotomy on `[-0,003, Q]`. Intermediate pressures are derived from this root and the setpoint of `r1`. The output of `r2` equals the minimum between its setpoint and upstream pressure, according to an ideal closure without loss at full opening. The [targets](expected.json) are computed without solver calls and their [fingerprints](avant-solveur.sha256) are preserved.

The [test Rust](../../../../../../back/crates/gazflow-core/tests/distribution_cascade.rs) calls the steady-state solver followed by the product nomination verifier. It compares the six signed flow rates and six pressures point-by-point to 10⁻⁸ kg/s and 0.02 Pa. It checks conservation at each node and across the network, the two valve modes, and the margin at the customer. A pressure inlet comparison controls only the conversion. The inlet flow rate, the mesh partitioning, and out-of-setpoint pressures come from the calculation. The five acceptable points must be confirmed by the verifier. The point at 63 mm with 24 g/s must trigger the sole pressure downstream rejection, with the margin as predicted by the reference.

## Reproduction

Verify the reference from this folder, then launch the Docker test from the repository root.

```sh
sha256sum -c avant-solveur.sha256
python3 -B reference.py | cmp expected.json -
```

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core --test distribution_cascade -- --nocapture
```

The scope is steady state, isothermal, and horizontal. Loads, setpoints, constant friction, and atmosphere are prescribed. This test neither validates the dynamics of pressure regulators, nor their actual full-open behavior, nor a dimensioning optimum, nor the accuracy on an instrumented network.
