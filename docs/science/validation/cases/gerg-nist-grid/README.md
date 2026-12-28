# GERG-2008 NIST mesh (V2)

The reference calculation is the C++ provided by the NIST with AGA8 Part 2, at commit `3bdb9ab8ff317c618b0b59d1b704c2c86ddc5fce`. The probe calls `SetupGERG`, `DensityGERG` with flag 0, `PropertiesGERG` and `MolarMassGERG`. Only the numerical outputs converted to SI are versioned. [NIST Publication](https://pages.nist.gov/AGA8/)

The mesh covers 7 absolute pressures (1 to 250 bar), 6 temperatures (250 to 350 K) and 7 compositions. It includes methane, two natural gas recipes (NIST1 and GU1 from Table 8.1), and dry methane-hydrogen mixtures at 10%, 20%, 50% and 100% H₂. NIST1 uses the exact ratios of the tabulated fractions, whose sum is 100.001 due to rounding in the table. [Monograph GERG TM15, Table 8.1](https://www.gerg.eu/wp-content/uploads/2019/10/TM15.pdf#page=284)

The 294 states are compared on ten properties, with a relative tolerance of `1e-6`. This tolerance applies to agreement between two GERG implementations, excluding uncertainty between the formulation and real gas. The test verifies the input fingerprint and compares the Rust output against the C++ calculation output. [Test V2](../../../../../back/crates/gazflow-core/tests/gas_validation.rs)

To regenerate the reference, mount the official NIST repository read-only under `NIST/` and execute command `provenance.command` of `oracle.json` within the Docker Rust image. The command uses the reference C++ code without invoking the Rust code from `aga8`.

## Inversion accuracy

An observation on the [C12 benchmark](../../nominations/c12-day582/README.md) triggers a pointwise check of the gas density of H at 288.15 K. At 5,000,032.5 Pa, transitioning from the immediately lower floating-point pressure increased the molar density by twelve units in the last digit. The local slope predicts a change of approximately one unit. The density at the boundaries directly influences the cell linepack differences between consecutive time steps.

The [decimal calculation](precision.py) reads the constants from the locked version of `aga8`, verifies the archive fingerprint, and preserves the binary values of the coefficients and inputs. It reconstructs the pure and mixing terms of the residual free energy at fixed temperature. For a term `A δⁿ exp(Σ bₖ δᵏ)`, its contribution to `Z − 1` is this term multiplied by `n + Σ k bₖ δᵏ`, where δ is the reduced density. Pressure is evaluated in Pa. The script reinserts each of the nine historical molar densities into this equation, then inverts the pressure using the false position method between 39 and 40 kg/m³. A centered difference at ±10⁻¹² kg/m³ yields the pressure gradient, whose inverse provides `∂ρ/∂p`.

| Central pressure (Pa) | Recalculated pressure minus requested value at initial molar density (Pa) | Reference mass density (kg/m³) |
| ---: | ---: | ---: |
| 4 999 994.25 | +4.646 × 10⁻⁹ | 39.104703679907736 |
| 5 000 000.125 | −1.105 × 10⁻⁹ | 39.10475468103222 |
| 5 000 032.5 | +4.075 × 10⁻⁹ | 39.105035730001056 |

The two binary neighbors of each point complete the test. At the pressure immediately below the third point, the initial defect is −5.306 × 10⁻⁹ Pa. The sign change already exists before the conversion of molar density to mass density. This independent algorithmic inversion control shares the GERG coefficients with the engine. It neither measures the model uncertainty nor the network balance.

The script verifies identity after binary64 rounding of two calculations performed at 50 and 70 digits. The [Rust test](../../../../../back/crates/gazflow-core/src/gas/eos/gerg.rs) compares the nine values against these references, requires a reduction in the sum of absolute mass density errors, and checks the slopes. It also monitors the sensitivity of direct pressure to molar density perturbations and the domain bounds. The NIST mesh criteria remain unchanged.

From the root of the depot, specify the local Cargo archive path.

```sh
python3 -B docs/science/validation/cases/gerg-nist-grid/precision.py "$ARCHIVES/aga8-0.6.1.crate"
```

In the backend container, from `/app/back`, execute the two checks.

```sh
cargo test --locked --release -p gazflow-core --lib gas::eos::gerg
cargo test --locked --release -p gazflow-core --test gas_validation
```

## Expanded check of density and its variations

The nine local sondes have triggered the change. A second mesh excludes their pressures and temperatures. The protocol covers two acceptance tests: pure methane and the H NIST1 gas, at 265, 280.15, 305.15, 325, and 345.15 K. The ten absolute pressures in kPa are 125, 1 250, 2 500, 3 750, 6 250, 7 500, 8 750, 12 500, 17 500, and 22 500. Each central state is completed by its two immediate binary neighbors in Pa. The hundred centers and two hundred neighbors form a deterministic set of 300 observations.

The [Rust example](../../../../../back/crates/gazflow-core/examples/gerg_precision.rs) replays the previous operation `D × M` on the direct output of `aga8` at flag zero. It compares this value to the public output of GazFlow within the same executable. The [reader](check_inversion.py) verifies the ordered coverage and the two merged roundings. It rejects a non-finite point or a correction outside the first-order guard band on this mesh.

The decimal reference solves the pressure equation by the secant method between two fixed initial values, 0 and 300 kg/m³, independent of the Rust result. Convergence requires a residual below 10⁻³⁰ Pa. The slope is derived from a centered difference at ±10⁻¹² kg/m³. The neighboring densities are obtained via the tangent and then reinserted into the equation. The residual must remain below 10⁻¹⁹ Pa. The precision checks at 50 and 70 digits require that the two calculations differ by less than 10⁻³⁰ in SI units for each density and slope. These requirements apply exclusively to the decimal reconstruction.

Two absolute errors are reported with respect to the binary64 spacing of the central reference volumetric mass density, in units of the last significant digit (ulp).

* At the center, the computed density is compared to the decimal reference before its rounding to binary64.
* On each neighbor, the density variation from the center is compared to the corresponding decimal variation. A computed variation of zero is still counted in the error. A variation of opposite sign also contributes to the inversion count of the slope.

The `smaller_means` indicator requires a strictly lower average for each of the two errors and each of the two acceptance tests. The reader retains the number of degraded points, the worst deviation of each version, the largest increase, and the maximum relative slope error at the center. An average improvement does not guarantee point-wise improvement. Neighboring values are correlated to their center. The mesh does not cover critical zones nor all compositions or phases of GERG. These metrics do not constitute acceptance thresholds for a hydraulic study.

In the backend container, since `/app/back`, save the pairs into a proof directory mounted on `/evidence`.

```sh
cargo run --locked --release -p gazflow-core --example gerg_precision > /evidence/gerg-grid.jsonl
```

From the root of the depot using Python 3.10 or a more recent version, specify the local paths of the evidence and the locked archive.

```sh
grid=docs/science/validation/cases/gerg-nist-grid
python3 -B "$grid/test_inversion.py"
python3 -B "$grid/check_inversion.py" "$ARCHIVES/aga8-0.6.1.crate" "$EVIDENCE/gerg-grid.jsonl"
```

## Results on 300 states

The [precision measures](precision.json) compare the two calculations at the same pressures, with 50 centers per gas and two neighbors per center. The averages are absolute errors in ulp of the central density.

<!-- chiffres:precision -->
| Gas | Density before | After | Increments before | After | Wrong-sign changes before and after |
|---|---:|---:|---:|---:|---:|
| Pure methane | 3.754 | 0.721 | 3.492 | 0.550 | 12 then 1 |
| H-gas | 5.441 | 3.058 | 3.285 | 0.613 | 10 then 2 |
<!-- fin:precision -->

The four averages decrease. However, the center error increases in 4 out of 50 cases for methane and 14 out of 50 for hydrogen gas. Among increments, 9 and 16 deviations increase out of 100 respectively. The three remaining sign reversals preclude concluding to a strict monotonicity between numerical neighbors. See also the [balances on 582 nodes](../../nominations/c12-day582/README.md). The decimal reference shares the library coefficients. It controls the numerical computation and does not constitute an experimental test.

## Speed of sound and constant enthalpy expansion

On the same 294 states, the [identity test](../../../../../back/crates/gazflow-core/tests/gas_validation.rs) verifies properties and derivatives at constant composition. The volumetric density ρ is that returned by the adapter; the specific heat capacities are mass-based. The relations used are those of the [isentropic speed of sound](https://shepherd.caltech.edu/EDL/PublicResources/sdt/doc/ShockDetonation/ShockDetonation.pdf#page=333) and the [Joule-Thomson coefficient](https://chem.libretexts.org/Bookshelves/Physical_and_Theoretical_Chemistry_Textbook_Maps/Supplemental_Modules_%28Physical_and_Theoretical_Chemistry%29/Thermodynamics/Real_%28Non-Ideal%29_Systems/Real_Gases_-_Joule-Thomson_Expansion).

```text
a² = Cp / [Cv (∂ρ/∂p)T]
μJT = (∂T/∂p)h = −[1 + (T/ρ) (∂ρ/∂T)p] / (ρ Cp)
μΔ = [T(p+Δp, h) − T(p−Δp, h)] / (2 Δp)
```

The test fixes h at the center and then solves for temperatures on both sides using the same gas. The secants represent 1,176 enthalpy inversions. The μ deviations are absolute to remain interpretable near a sign change. The conversion from K/Pa to K/MPa multiplies the result by 10⁶.

| Check | Maximum deviation | State of the maximum | Limit |
|---|---:|---|---:|
| a², relative | 6.66 × 10⁻¹⁶ | h50-p70-t300 | 10⁻¹⁰ |
| μJT by slopes, K/MPa | 9.64 × 10⁻¹³ | h50-p1-t350 | 10⁻¹⁰ |
| μΔ with Δp = 2 000 Pa, K/MPa | 5.02 × 10⁻⁸ | gas-h-nist1-p100-t250 | 10⁻⁵ |
| μΔ with Δp = 1 000 Pa, K/MPa | 1.26 × 10⁻⁸ | gas-h-nist1-p100-t250 | 10⁻⁵ |

The maximum on the secants decreases by a factor close to four when the step is halved. The identities and inversion share the same equation of state. These values verify internal consistency. The [experimental comparison on H₂](../../h2-binary-thermophysics/detente-h2/README.md) evaluates the deviation from measurements separately.

From `back` in the computation container, execute `cargo test --locked --release -p gazflow-core --test gas_validation gerg_acoustic_and_isenthalpic_identities_on_nist_grid -- --exact --nocapture`.
