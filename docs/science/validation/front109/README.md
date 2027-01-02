# Storage across a thermal composition front

**At the same mesh and time step, using the volume of each parcel
removes all 12 failures of the 1 kPa mean pressure screen in this
experiment.** The largest sampled absolute slow-fill error across the
72 pipe runs falls from 2,012 to 15 Pa. The [fork and diamond](../front104/transfer.md)
also improve at both resolutions. The correction is experimental.

[Protocol fixed at 17f713e0](protocol.md) · [Baseline](../front104/README.md) ·
[All 76 results](results.json) · [Paired checks](compare.py)

## What changes physically

For ideal parcels at common pressure and elevation, the storage law uses
the mass mean of RT, where R is the specific gas constant. Multiplying
the means of R and T instead loses their covariance. The
[volume integral](../../../../back/crates/gazflow-core/src/transient/quality.rs)
uses the actual overlap of each predicted parcel with a cell. It sets
an auxiliary temperature Tᵥ = mean(RT) / R̄ only for storage, the acoustic
bound and density in the replay check. Constant R retains the original
path exactly. Mixing, enthalpy, friction and advection still use the
caloric state. The [derivation](protocol.md) assumes equal compression
work per unit mass in a cell and a common constant heat capacity cp.
The positive pressure derivative requires cp > R for every parcel.

The method takes an extra linear traversal of parcel overlaps for
each predicted or replayed field. The 72 pipe runs require 72 numerical
factorizations in total with either method. This count excludes the
extra traversal and does not establish a wall-time gain.

## Evidence at fixed steps and cell counts

D is the hydraulic mean pressure minus the integral of parcel mRT
divided by the whole volume. E uses the independent
[slow-fill pressure](../../model/coupling101.md) as reference instead.
Dᵢ uses a single cell. The 1 kPa synthetic margin concerns both mean
errors at accepted times over 10 s. It does not bound a point pressure.
All 76 runs pass both the final and sampled peak checks, up from 64.
All mass, component, energy and time-step checks in the original
harness still apply. The maximum absolute accumulated energy ledger
residual in the single pipe was 1.09 µJ. This checks arithmetic, not
the physical distribution of work.

Results at 64 steps, in Pa. Each pair is **original → parcel volumes**.
The blend contains 10 mol% H₂. Both networks use the 285 K inlet.

| Inlet or network | Cells | Final D | Final E | Largest final absolute Dᵢ |
|---|---:|---:|---:|---:|
| Equal inlet density | 1 | 1,798.99 → 0.23 | 2,008.02 → 0.48 | 1,798.99 → 0.23 |
| Equal inlet density | 64 | 97.24 → 0.23 | 108.43 → 0.16 | 6,208.44 → 14.79 |
| 285 K | 1 | 1,067.03 → 0.25 | 1,187.27 → −3.34 | 1,067.03 → 0.25 |
| 285 K | 64 | 59.79 → 0.26 | 66.37 → −0.09 | 3,812.54 → 15.99 |
| 315 K | 1 | −888.29 → 0.30 | −1,006.67 → −14.95 | 888.29 → 0.30 |
| 315 K | 64 | −9.43 → 0.37 | −11.67 → −0.75 | 620.67 → 19.41 |
| Fork | 3 | 762.18 → 0.14 | 848.48 → −1.93 | 1,424.37 → 0.27 |
| Fork | 72 | 48.91 → 0.15 | 54.20 → −0.21 | 3,604.57 → 8.26 |
| Diamond | 4 | 807.54 → 0.17 | 898.83 → −2.21 | 2,109.42 → 0.50 |
| Diamond | 88 | 87.73 → 0.17 | 97.50 → −0.22 | 3,783.49 → 7.27 |

Absolute E decreases in all 58 blend runs including both networks.
Absolute D increases once, from 4.58 to 4.96 Pa with 315 K, 64 cells
and 16 steps. Its sign reverses. The baseline benefited from partial
cancellation. At 285 K, 16 cells and 32 steps, the new final E of
0.026 Pa also hides an earlier 1.34 Pa peak. The worst local final
defect on the new pipe grids still reaches 311.42 Pa. Neither the
coarse-grid success nor the small final means justify ignoring time
resolution, local extrema or changing the default.

## Rust use and replay

Start with the ordinary stationary solution and initial state. On
a [direct stepper](../../../../back/crates/gazflow-core/src/transient/study/parcel_volume.rs)
select `CouplingReplay::Correct` and call
`euler_with_parcel_volumes` at each fixed step. Use direct ideal gas,
predicted molecular composition, thermal transport and
`ThermalRelaxation` on horizontal adiabatic pipes. Active devices,
quasi-steady reductions, wall exchange, real gas, adaptive stepping
and TR-BDF2 are outside this method. No CLI, API or UI default changes.

The returned model stamp records `uses_parcel_volumes()`. The state
also retains the closure to reject a change on restart. Both markers
are absent by default. Restore corrected replay on a fresh stepper.
The [restart test](../../../../back/crates/gazflow-core/tests/transient_coupling_audit/parcel_volume.rs)
requires exact state serialization, checks both ledgers after the next
step and compares all port pressures and flows with the study tolerances.
A cold factorization can change roundoff. In the debug run the largest
port pressure difference was 1.54 × 10⁻⁸ Pa at about 3 MPa.

From `back/` in Docker, run the focused replay.

```sh
cargo test --locked -p gazflow-core --test transient_coupling_audit
cargo test --locked -p gazflow-core --test transient_coupling_audit volume109 -- --ignored --nocapture --test-threads=1 > /tmp/front109.log
python3 -B ../docs/science/validation/front109/compare.py /tmp/front109.log
python3 -B ../docs/science/validation/front109/test_compare.py
```

This tests a constructed segregated interface. A measured front with
synchronized pressure, gas composition, temperature and boundary flows
is still needed to distinguish compression work allocation, diffusion
and real-gas effects.
