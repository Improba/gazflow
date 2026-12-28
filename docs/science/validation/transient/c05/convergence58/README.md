# GasLib-4197: what pressure maintains a pocket without storage?

## Campaign of December 27, 2026

With core `5a9a71d8`, **all four series out of four** meet both strict decrease criteria. Both laws retain the same controls and starting state at each maximum step size. The [full report](campagne.json) covers 16 days of 86 400 s. Each comparison uses pressures at the 24 hourly marks. The columns show, in order, 300 versus 150, 150 versus 75 and 75 versus 37.5 s.

| Case | Maximum deviation, 100,728 values (Pa) | Root-mean-square deviation excluding fixed nodes (Pa) | Last maximum |
|---|---:|---:|---|
| 2476 isothermal case | 27.166 / 11.582 / 3.101 | 3.703 / 0.331 / 0.226 | `innode_3167` |
| 2476 relaxation case | 26.122 / 7.881 / 4.212 | 3.301 / 1.018 / 0.128 | `innode_1758` |
| 1590 isothermal case | 31.038 / 10.921 / 3.732 | 3.053 / 0.783 / 0.207 | `innode_1405` |
| 1590 relaxation case | 43.789 / 21.841 / 20.731 | 2.933 / 0.855 / 0.291 | `innode_1758` |

The decay is weak on the last pair of 1590 in relaxation. A maximum of 20.731 Pa occurs at 19 h. These measurements neither establish the asymptotic order of the method nor provide a bound on extrema between round hours. For this case, the linepack discrepancy between the two last grids is +0.832 kg. Pressure refinement does not guarantee linepack recovery.

The [pocket checks](poches.json) cover 17,715 accepted steps. Both measured flows are zero, pressures at both ends of the pocket coincide, and no rise is observed. The computed upper bound violation per step remains below 6.45 × 10⁻⁷ Pa. For the 2476 relaxation at 75 s, the pilot increase of 9.766 Pa disappears over the 1,172 steps of replay. Boundary and balance checks pass over the sixteen days. The accumulated defect recalculated reaches 1.91 × 10⁻⁸ kg. The logs report 110 pivot failures in the Faer library, intercepted by the solver over the sixteen days. Attempted solutions and accepted steps are counted separately.

The [launcher](lanceur.json) identifies the binary and input files. On Intel Core Ultra 7 155H, under Docker, each campaign comprises two distinct CPUs and two Rayon threads. The [direct mixing](../../../../model/transport58.md) and native compilation are used together. The daily runtime on 300 ranges from **279.90 to 296.52 s** compared to 434.96 to 447.40 s in the previous campaign. The timer covers the transient integration and observations, excluding steady-state preparation and JSON writing. The tests do not separate algorithmic gains, compilation options, and host load. The margin of 3.48 s for the slowest case is too small to guarantee the deadline. Finer meshes take between 399.85 and 1 202.76 s.

The historical controller retains its global verdict `gates_pass: false` and return code 1. Frozen commands do not restore the inventory below 1 kg. The [four 300 s settings](../stock58/README.md) each have their own evidence. The [cross-test](test_resultats.py) links the fingerprints of the three reports and independently verifies the thresholds.

## Starting point

The [sixteen days from December 26](../relaxation57/corrige.json) to revision `9293b12c` show two pressure plateaus at node `innode_3133`, from 4 h to 11 h and from 20 h to 24 h during observed hours. The maximum deviation between 75 and 37.5 s occurs on this node in the three series that fail the decay criterion.

| Nomination | Storage | Maximum pressure deviation, all nodes, in Pa | Location of the maximum deviation between 75 and 37.5 s |
|---|---|---|---|
| 2476 | Isothermal | 27.17 / 23.57 / 3.10 | `innode_3167`, 2 h |
| 2476 | Relaxation | 26.12 / 66.14 / 69.38 | `innode_3133`, 20 h |
| 1590 | Isothermal | 31.04 / 10.92 / 16.41 | `innode_3133`, 4 h |
| 1590 | Relaxation | 93.60 / 21.84 / 24.07 | `innode_3133`, 20 h |

These deviations compare the step boundaries of 300 / 150, 150 / 75, and 75 / 37.5 s across the 100,728 node-hour pairs. The archives provide neither the pressure at intermediate steps nor the regulator modes for each step. The difference of 21.19 Pa at `innode_1758` at 19 h arises from a [comparison between engines with the same step size](../relaxation57/README.md). This value does not measure temporal convergence.

## Physical benchmark and network diagnosis

The linepack includes `innode_4`, `resistor_27` and `innode_3133`. It has neither source, neither withdrawal, nor pipe volume. Two pressure regulators leave the linepack toward nodes 987 and 1785. They operate without setpoint, each with a fixed pressure loss of 1 bar. Positive flow exits the linepack. At zero flow, closure imposes an upper bound on the linepack pressure. The [pressure maintenance law](../../../../model/ruptures57.md#start-of-a-stage-with-composition-correction) provides, at each accepted stage, the absolute pressures in Pa as follows.

```text
p_limite = min(p_987, p_1785) + 200 000
p_3133 = min(p_3133 au début de l'étage, p_limite)
```

The [diagnostic](diagnostic.py) checks the origin and thresholds of [relaxation57](../relaxation57/README.md). It verifies that both flows are within 10⁻⁸ kg/s, the observed operating mode, the equality of the two linepack pressures, and the absence of overshoot in the composition detector [composition56](../composition56/controler.py) at a resolution of 0.001 Pa. This diagnostic resolution does not modify any solver tolerance. Transitions are bounded by two consecutive observations, including at the start. The exact time of a closure remains unknown.

The cumulative minimum of `p_limite` at the **end of time steps** and the initial pressure is an upper bound on the retained pressure. A lower minimum may have been reached by the TR-BDF2 trapezoidal rule. An overshoot above this upper bound or a rise after a minimum is therefore an inconsistency. Maintaining this upper bound does not guarantee capture of the continuous minimum. The diagnostic also verifies equality with the limit of each declared regulator at the closure boundary. The Euler steps in this series without adaptation have only one implicit stage, enabling direct control of the projection from the start to the end of each Euler step.

## Counterexample from December 27, 2026

The [pilot 2476 in relaxation at 75 s](pilote.json) uses an unpublished intermediate version. The composition correction modifies only the Newton initial guess. The reference pressure remains that of the stage start, including for BDF2 which starts from the trapezoidal state. Additional checks on zero-flow contacts are still missing. The SHA-256 fingerprint of the binary is `bac819cf3b6e1136b9fd56de801a742280531679d3238321e9821fd2730c33d3`.

Regulators 40 and 78 have zero flow at the 1,172 end-of-step points. Regulator 40 remains closed. At the first minimum, regulator 78 leaves the closure boundary between 11,550 and 11,625 s. At the second minimum, **the linepack pressure rises by 9.766 Pa** before regulator 78 exits this boundary. This overshoot above the observed minimum persists until 24 h.

| Time (s) | Limit of 78 (Pa) | Pressure of 3133 (Pa) | Mode of 78 |
|---|---:|---:|---|
| 69 000 | 5 484 529.829 | 5 484 529.829 | Boundary |
| 69 075 | 5 484 539.595 | 5 484 539.595 | Boundary |
| 69 150 | 5 484 557.287 | 5 484 539.595 | Closed |

This day reaches 86 400 s with 12 rejections. The limits are satisfied and the maximum accumulated mass defect is 1.604 × 10⁻⁸ kg. The inventory variation of −1 152.441 kg and the duration of 976.84 s exceed historical targets. The journal contains six LU factorization failures intercepted by the [linear algebra layer](../../../../../../back/crates/gazflow-core/src/linalg.rs). Re-reading the pilot with `diagnostic.py` returns 1 due to pressure rise.

On the analytical reference case, the initial guess placed exactly at the boundary of the bounded flow regulator yields 56 bar instead of the expected 55 bar. The [linepack verification](../../../../model/ruptures57.md#start-of-a-stage-with-composition-correction) performed by `5a9a71d8` restores the 55 bar in this test. All four unit tests of `transient::study::tests` pass, including pressure maintenance after the trapeze, downstream regulation, positive flow, and bypass. The pilot remains outside the refinement series of `5a9a71d8`.

## Reproduce

Restart the [relaxation preparation 57](../relaxation57/README.md#reproduce-both-campaigns) using the initial guesses from 26 and the controlled XML corpus. In the disposable copy, starting from the repository root, apply the two instrumentation fixes.

```bash
d=docs/science/validation/transient/c05
e=back/crates/gazflow-io/examples
patch --fuzz=0 --output="$e/relaxation57.rs" "$e/echelle40.rs" < "$d/relaxation57/relaxation.patch"
patch --fuzz=0 --output="$e/convergence58.rs" "$e/relaxation57.rs" < "$d/convergence58/poche.patch"
python3 -B "$d/convergence58/test_diagnostic.py"
```

In the backend container, XML files are mounted read-only at `/archive` and in `dat`, and commands and initial guesses are mounted at `/out/isole`. The [CPU budget](../../../../../testing/cpu-budget.md) applies.

```bash
cd /app/back
export RAYON_NUM_THREADS=2 OMP_NUM_THREADS=1 GAZFLOW_MAX_THREADS=2 CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=1
d=/app/docs/science/validation/transient/c05
b="$PWD/target/release/examples/convergence58"
cargo test --locked --release -p gazflow-core --lib transient::study::tests::
cargo test --locked --release -p gazflow-core --test transient_discontinuities a_regulator_can_trap
cargo test --locked --release -p gazflow-core --test regulation_contract closed_regulator_feeding_a_zone_without_storage
RUSTFLAGS='-C target-cpu=native' cargo build --locked --release -p gazflow-io --example convergence58
sha256sum "$b"
python3 -B "$d/relaxation57/rejouer.py" "$b" /archive /out/isole /out/jours
python3 -B "$d/convergence58/diagnostic.py" /archive /out/isole /out/jours/j*.json > /out/poches.json
python3 -B "$d/relaxation57/controler.py" /archive /out/isole /out/jours > /out/comparaison.json
```

The diagnostic also accepts a single instrumented day. Its return code covers the coverage, limits, balance, and linepack for time steps. Only the relaxation57 controller compares meshes against each other. It distinguishes strict node-wise maximum decrease, mean quadratic deviation outside fixed nodes, restoration below 1 kg, and duration below 300 s. Preserve reports in case of failure. Do not group days from different versions.

The two-node reference case compares the solver against an analytical law. The days on the large network are internal numerical checks driven by synthetic demand. They do not constitute validation on an instrumented network.
