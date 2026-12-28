# B05 · Independent transient references

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

## Inventory verified on files

The original files remain at their public URLs. [sources.json](sources.json) freezes the complete URLs, revisions, licenses, and SHA-256 values of the six downloads from December 16 2026. The script recalculates fingerprints, examines the content, and verifies that the entries at t = 0 for each pair match the corresponding initial state.

```sh
B05=docs/science/validation/transient/b05
python3 "$B05/verifier-sources.py" --fetch
# Avec les six fichiers déjà téléchargés
python3 "$B05/verifier-sources.py" --files /chemin/vers/les/fichiers
```

| Piece | GasLib-11 | GasLib-40 | Scope |
| --- | --- | --- | --- |
| TRR154 boundaries `.bcd` | 3 constant pressures, 3 withdrawals | 3 constant pressures, 29 withdrawals | Withdrawals sampled at the 1,441 instants from 0 to 86,400 s, at a step of 60 s. Inlet pressures in bar and negative outlet flows in kg/s. |
| TRR154 `.state` state | 11 nodes, 11 components, 96 positions along the pipes | 40 nodes, 45 components, 283 positions along the pipes | Single initial time and spatial profiles in m: pressure, flow rate, and, depending on the component, pressure difference or valve state |
| CSV PADM results | 44 lines | 28 lines | One line per optimization and decomposition configuration. Computation time, objective, iterations, and summarized residuals. No series per object and no timestamp. |

The two author pairs' storage indicate a wave speed of 340 m/s. The GitHub pair 11 has a file date of December 22, 2021, in both files. Its state indicates `ISO2`. For the 40-node case, the file dates are November 9, 2021 (conditions) and December 10, 2021 (state), without a `pipemodel` field. Section 2.2 of the report describes the construction of steady-state states by the ISO4 model. The discrepancy between the GitHub 11 metadata and the report text requires precise definition of the closure condition prior to any comparison. The FAU [replay GazFlow at t = 0](../trr154_gaslib11/README.md) repository has different fingerprints than the decompressed XML GitHub files. Thus, both versions are identified separately. [TRR154 Data](https://github.com/TRR154/InstationaryGasNetworks/tree/73cebf521e89187a3583aa1baf173d12214d95fc) · [TRR154 Report, Section 2](https://www.trr154.fau.de/wp-content/uploads/2022/01/Report.pdf#page=7)

The published CSV PADM numerical outputs do not provide pressure, flow rate, and linepack at the same object and time. The repository provides the solver code, whose published experiments use solvers such as KNITRO and CPLEX. Published works also show pressure distributions in figures for specific component models and study-specific conditions. On the examined files, the reference for 24 h with active components remains open. [PADM, code and results](https://github.com/RichardKrug/gas-network-opti-padm/tree/5c635952faa3fabf86e6f8fe2bc1d13fa3b5e503) · [Christoph Huck, GasLib-11 and GasLib-40 results](https://edoc.hu-berlin.de/server/api/core/bitstreams/98526992-5082-457e-a5d1-59f64e44df89/content)

## Wave propagation on a frictionless pipe

[onde-cas.json](onde-cas.json) fixes the horizontal pipe of 1 600 m length and 0.8 m diameter, at 3 MPa absolute, with zero bottom flow. The ideal gas isothermal model has `c = √(RT) = 400 m/s`. Convection, friction, devices, thermal transfers, and composition transport are neglected. A pressure perturbation of 1 000 Pa at the closed end represents 0.0333% of the bottom pressure. The inlet pressure is imposed, as well as zero flow at the closed end. The measured values reported at judgment are the internal pressure and at the closed end, the flow rate at the inlet and at the midpoint, and the linepack in the pipe.

With `A` the cross-section and `p′` the perturbation, the equations are `∂t p′ + c²/A ∂x q = 0` and `∂t q + A ∂x p′ = 0`. The characteristic variables `w± = p′ ± c q/A` propagate to ±c. At the inlet with fixed pressure, the reflection reverses the perturbation sign. At the closed outlet, it preserves it. The [independent generator](onde-reference.py) translates these variables with a Courant number of 1 and checks each pressure and flow against the closed mode `p′ = Δp sin(kx) cos(kct)` and `q = −AΔp/c cos(kx) sin(kct)`, where `k = π/(2L)`. It computes the total mass via the analytical integral `M(t) = A/c² [p₀L + Δp/k cos(kct)]`. The two reflections result in a period of 4L/c, i.e., 16 s.

The [fixed file](onde-reference.json) provides 32 time instants over a period from 0.5 s to 16 s. The Rust test solves this same problem in spatial domain using TR-BDF2 with time steps of 0.125, 0.0625, and 0.03125 s. It compares the maximum absolute residuals on the common mesh. The projection onto the fundamental sine and cosine functions over the full period yields the phase difference in radians and the relative amplitude difference. The steady-state linepack is subtracted prior to this projection.

The pre-comparison limits are 1.25% of the perturbation scale for the point-wise error, 0.0125 rad and 1.25% for phase and amplitude. The maximum error of each signal must decrease by at least a factor of `1/0,6` at each refinement. These test limits apply only to this smooth wave, its period, and the described meshes. The initial test at 16, 32, and 64 cells was rejected before the first step because the TR-BDF2 substep violated the inverse CFL condition. The three meshes were refined with unchanged time steps before valid outputs were compared. The tolerances remain identical. All meshes used have `c Δt/Δx = 2` for the full time step.

```sh
B05=docs/science/validation/transient/b05
python3 "$B05/onde-reference.py" > /tmp/onde-reference.json
cmp /tmp/onde-reference.json "$B05/onde-reference.json"
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core \
  --test transient_wave_oracle -- --nocapture
```

The test can record the report and common curves into the file specified by `GAZFLOW_B05_REPORT` within the container. The results below were executed from the repository `af5fb53`, using the B05 code from the folder and a Docker image without network. The three simulations reach 16 s. The errors at the two pressure and two flow points are aggregated by their maximum in the table.

| Cells, size, Δt | Step | Pressure (Pa) | Flow rate (kg/s) | Inventory (kg) | Phase max (rad) | Maximum relative amplitude error |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 64 · 25 m · 0.125 s | 128 | 0.2280 | 3.731 × 10⁻⁴ | 7.777 × 10⁻⁴ | 1.575 × 10⁻⁴ | 7.497 × 10⁻⁵ |
| 128 · 12.5 m · 0.0625 s | 256 | 0.0571 | 9.344 × 10⁻⁵ | 1.945 × 10⁻⁴ | 3.950 × 10⁻⁵ | 1.856 × 10⁻⁵ |
| 256 · 6.25 m · 0.03125 s | 512 | 0.0144 | 2.353 × 10⁻⁵ | 4.914 × 10⁻⁵ | 1.000 × 10⁻⁵ | 4.615 × 10⁻⁶ |

These results verify the linearized isothermal propagation and mass integration for the constructed case. The validation of trajectories with active facilities and their physical qualification remain open.

## Cha09 · Long pipe of morgen

The archive `morgen-1.2.zip` read from Zenodo has the SHA-256 `de7d8f1d526bd5d23cec47f241c5a8ec768d4da830912c5ac904e7fafc0b54f2`. The file `Cha09.net` confirms a length of 363 km and a diameter of 1.422 m. The file `period.ini` provides the four withdrawals: 463.33, 540.55, 386.11, and 463.33 kg/s. `sim_Cha09.m` imposes a time step of 20 s. [Archive morgen 1.2, BSD-2-Clause](https://zenodo.org/records/7157808)

The [Cha09 V4 case from the repository](../../cases/v4_morgen_cha09_period/README.md) reuses the versioned morgen trajectory, with 1,441 instants from 0 to 86,400 s and the SHA-256 `7a549aca04c0f42951a93b9f76edddc084d6e4a74aa8aebeb8c1726521f02b56`. Replaying GazFlow at `af5fb53` preserves the 16 comparisons from the contract at a relative threshold of 1%. The maximum relative deviations at the compared instants are 0.5674% for downstream pressure and 0.0466% for injected flow. The core logs **4 numerical factorizations out of 4,320 accepted steps** and a cumulative global inventory defect signed by `−6,820898e−9 kg`. The stored morgen trajectory provides two boundary observables. The inventory defect and the number of factorizations remain GazFlow diagnostics, distinct from an inventory comparison against an external reference.

```sh
docker compose run --rm --no-deps back sh -ec '
  cases=$(mktemp -d)
  cp -r /app/docs/science/validation/cases/v4_morgen_cha09_period "$cases/"
  cargo --config profile.dev.package.gazflow-core.opt-level=2 run --locked --offline \
    -p gazflow-core --example validation_cases -- "$cases"
'
```

## Independent trajectories over 24 h

The [passive network acceptance test](reseaux-passifs.md) compares GazFlow against a second code on three grids for the 24 hours of 11. It retains the counterexample from 40 at raw boundaries and separately compares a reference case 40 against measured pressures with the unchanged TRR154 withdrawals.
