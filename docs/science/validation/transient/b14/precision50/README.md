# GasLib-11 with fixed service, sensitivity to Newton tolerances

**The nominal and peak cases with pressure and velocity support pass the B14 checks at both precision levels. The peak case with pressure support only is rejected.** At outputs 02 and 03, the defect appears at 4:55 and reaches 26,544.30 Pa at 7:05. Tightening the tolerances does not resolve this pressure deficit.

The [protocol](protocole.en.md) compares two settings on each of the three already published schedules. The nominal and peak cases have different demands. Service equality is verified **between settings of the same schedule**. The [mesh benchmark](../maillage11.md) varied the discretization. Here, 28 cells per pipe and 288 TR-BDF2 time steps of 300 s are kept.

## The balances do not improve uniformly

The [in-service configuration](../service11.md) uses relative and continuity tolerances of 10⁻¹⁰ and 10⁻¹². The tighter configuration uses the values from [variant C](../../../planning/replan49/README.md), 2 × 10⁻¹³ and 10⁻¹⁴. On the [generalized engine](../../../planning/newton50/README.md), the second configuration allows a final correction with active devices. Both tolerances change together, starting with the steady-state calculation. These measurements therefore cannot isolate the effect of this correction.

| Schedule | Minimum pressure margin at both settings (Pa) | Signed service balance (kg) | Tightened signed balance (kg) |
|---|---:|---:|---:|
| Nominal | +13 951.86 | +5.340 × 10⁻⁸ | −2.177 × 10⁻⁹ |
| Peak with both supports | +11 110.60 | +6.973 × 10⁻¹⁰ | −8.841 × 10⁻¹⁰ |
| [Peak with pressure only](../pointe11-bis.md) | −26 544.30 | −9.071 × 10⁻¹⁰ | +7.389 × 10⁻¹¹ |

The six 24-hour balances respect the 10⁻⁷ kg threshold. For the peak case with both supports, the final defect slightly increases in absolute value. The sum of absolute defect values per time step decreases from 7.810 × 10⁻⁹ to 7.632 × 10⁻⁹ kg. The signed balance also depends on inter-step compensations.

## Service verification

The [two executions](resultats.json) agree on all six full result lines. The three service adjustment paths recover historical trajectory fingerprints. The [reader](compare.py) restarts the [B14 controls](../journee.md) and interpolates hourly values to reconstruct the three demands, inlet pressure, and velocities at the two stations. Over the 289 states of each day, including the initial state, the maximum error reaches 1.43 × 10⁻¹⁴ kg/s for demands, 2.85 × 10⁻¹⁴ tr/s for velocities, and 1.87 × 10⁻⁹ Pa for prescribed pressure. The three pairs maintain the same active modes and limits.

Maximum deviations between the two service adjustments at the 288 common time steps, across the 11 nodal pressures, the 11 arc inlet flows, the two instantaneous fuel consumptions, and the inventory levels of the eight pipes.

| Schedule | Pressure (Pa) | Flow rate (kg/s) | Fuel (kg/s) | Inventory (kg) |
|---|---:|---:|---:|---:|
| Nominal | 4.63 × 10⁻⁵ | 5.03 × 10⁻⁹ | 2.46 × 10⁻¹¹ | 1.82 × 10⁻⁶ |
| Peak with both supports | 6.05 × 10⁻⁹ | 2.56 × 10⁻¹³ | 9.99 × 10⁻¹⁶ | 4.19 × 10⁻⁹ |
| Peak with pressure only. | 2.79 × 10⁻⁹ | 2.27 × 10⁻¹³ | 7.77 × 10⁻¹⁶ | 2.33 × 10⁻⁹ |

The control applies to observed states. It does not guarantee consistency between time steps. The days and commands are synthetic. Their deviations neither measure error relative to reality nor quantify economic savings.

## Reproduction

With the local corpus of [B14](../journee.md), create a new writable directory under `/out` within the backend container limited to two CPU cores. From `/app/back`, launch the [probe](../../../../../../back/crates/gazflow-io/tests/support/pointe11.rs) in two separate processes. The probe preserves each rejection. The reader requires the two pressure rejections from the reference case and success in all other cases. Also compare the ratio to the archive. Exact fingerprints depend on the platform.

```sh
set -eu
export RAYON_NUM_THREADS=2 CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=1
for n in 1 2
do
  cargo test --locked --offline --release -p gazflow-io --test transient_day_active pointe11::speed_support::precision_days -- --ignored --exact --nocapture --test-threads=1 2> "/out/precision$n.log"
done
d=/app/docs/science/validation/transient/b14/precision50
python3 -B "$d/compare.py" /out/precision1.log /out/precision2.log > /out/resultats.json
diff -u "$d/resultats.json" /out/resultats.json
python3 -B -m unittest discover -s "$d" -v
```
