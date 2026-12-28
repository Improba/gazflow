# At what time does the tank reach the requested pressure?

On [50 L of air](air.json) at 10 bar absolute, the pressure drops to 1.5 bar absolute in **19.832 s if the tank is thermally isolated**, versus **24.166 s at constant temperature**. At 21 s, the assumptions yield two different responses. These are two perfect gas scenarios. They provide neither a safety setpoint nor a general framework for an installation. The [rejection of pipeline accidents](../../README.md) remains active.

[Equations](../../../../../model/blowdown-e06.md) · [Protocol before comparison](protocole.md) · [Measurements](mesures.json) · [Validator](verifier.py)

## Compare two heat exchanges

In **Transient Study → Tank Discharge**, select **Compare Discharges**. The slider traverses the 121 dates, including the start. It allows re-reading of pressure in bar absolute, temperature in kelvins, mass discharged since origin, instantaneous flow rate, and cumulative heat. The example fixes γ = 1.4, R = 287.053 J/(kg·K), T₀ = 298.15 K, and a backpressure of 101 325 Pa. The effective diameter of 5 mm gives a cross-sectional area πD²/4, which already includes assumed losses.

| Result over 45 s | Adiabatic | Isothermal |
|---|---:|---:|
| End of sonic regime | 16.910 s | 20.992 s |
| First attainment of 1.5 bar absolute | 19.832 s | 24.166 s |
| First equilibrium with backpressure | 28.163 s | 32.747 s |
| Mass discharged | 0.47036 kg | 0.52502 kg |
| Final temperature | 155.01 K | 298.15 K |
| Heat received | 0 kJ | 44.934 kJ |

The adiabatic model reaches the target earlier by discharging less gas. The temperature drop contributes to the pressure decline. The very low calculated temperature requires re-examining the assumption of perfect gas with constant properties before any transfer to real applications. In the isothermal case, the displayed energy is that which the wall would need to supply. The actual wall and its heat exchanges are not computed.

## Why does the third time step exceed the isothermal time?

Check **Add finite thermal exchange** and enter **20 W/K**, or run the same command with [air-paroi.json](air-paroi.json). This choice illustrates a physical effect. It does not come from a measurement of conductance.

At 21 s, the gas is at 254.02 K and 1.850 bar absolute. The wall has supplied 18.10 kJ. The gas is already warming up. By the relation pV = mRT, the temperature rise compensates part of the mass decrease. The pressure drops below the isothermal case at the beginning of drainage, then exceeds it. The sonic regime ends at 20.430 s. The target is reached at **24.36949 s**. The independent integration of the balances locates this transition between 24.36949 and 24.36951 s. These decimals serve for numerical checking.

At 45 s, 0.52496 kg has been discharged. The gas is at 297.85 K and the received heat is 25.79 kJ. Pressure still exceeds the counter-pressure by 0.445 Pa. In the response, `finite_exchange.equalization_s` remains `null` even though rounding makes the flow appear zero. This third series exists only if `wall_conductance_w_k` is provided, strictly positive and expressed in W/K. [Comparison to measurements on two other volumes](../echange53/README.md).

## Laboratory measurements

On the [two air experiments](../README.md), the five calculated passages under adiabatic assumption are consistent with rapid readings, whereas only two are observed in the isothermal case. During slow discharge, the counts reverse. The ten comparisons reuse the same 96 observations. Multiple crossings of the same series do not constitute independent tests.

<!-- chiffres:cuvepassages -->
| p/p₀ | Fast test range | Adiabatic | Isothermal | Slow test range | Adiabatic | Isothermal |
|---:|---:|---:|---:|---:|---:|---:|
| 0.80 | 0.042 to 0.563 | 0.280 | 0.386 | 0.047 to 0.583 | 0.280 | 0.386 |
| 0.60 | 0.461 to 0.965 | 0.654 | 0.883 | 0.566 to 1.102 | 0.654 | 0.883 |
| 0.40 | 1.065 to 1.497 | 1.208 | 1.583 | 1.296 to 1.826 | 1.208 | 1.583 |
| 0.25 | 1.772 to 2.295 | 1.892 | 2.396 | 2.222 to 2.856 | 1.892 | 2.396 |
| 0.15 | 2.501 to 3.227 | 2.690 | 3.278 | 3.148 to 3.988 | 2.691 | 3.280 |
<!-- fin:cuvepassages -->

The times in this table are **dimensionless**, τ = t A a₀/V. The ranges use the expanded rectangles of the symbols from [Figure 4 of Dutton and Coverdill](https://www.ijee.ie/articles/Vol13-2/ijee924.pdf#page=7). Diameter and volume change simultaneously with duration. The comparison does not allow identification of the thermal transfer law.

## Numerical check

The [calculation shared by the server and CLI](../../../../../../../back/crates/gazflow-study/src/vessel.rs) reuses the [discharge core](../../../../../../../back/crates/gazflow-core/src/blowdown.rs). The largest adiabatic subsonic step is V/(256 A a₀). In the first interval that reaches the target, each of the 52 bisections starts from the same left-end state. The calculation uses no graphical interpolation. The Simpson check independently integrates the mass to discharge divided by the flow rate. With u = p/p₀ and n equal to γ or 1, the relative mass is u^(1/n) and T/T₀ is u^(1−1/n). The integral runs in increasing u from the target to 1, split at the regime transition. Across 36 crossings, the largest reduced-time discrepancy is 2.1 × 10⁻¹³. Doubling the panels from 4 096 to 8 192 changes the reference by at most 7.4 × 10⁻¹⁴. Both methods use the same flow law. The test checks the integration alone.

## Replay and audit

From the root of the depot, on an authorized local computing node.

```sh
docker compose run --rm --no-deps -T back sh -ec '
  cargo build --locked -p gazflow-server --bin gazflow-back
  d=../docs/science/validation/transient/e06/cuve/etude
  target/debug/gazflow-back vessel "$d/air.json"
  target/debug/gazflow-back vessel "$d/air-paroi.json"
  python3 -B "$d/verifier.py" target/debug/gazflow-back --check
'
```

The **CLI Input** button generates the same request in SI units. `gazflow-back vessel cuve.json` or `gazflow-back vessel - < cuve.json` returns the JSON result on standard output. The exit code is 0 for a complete calculation, 2 for a rejected input, and 1 for an unavailable calculation. A target not reached within the window leaves `target_s` to `null`. A null `sonic_end_s` in the JSON sense may also indicate an already subsonic flow. Date fields use seconds since start. The **Tanks Report** combines input and output into another file.

The [API](../../../../../../contracts/openapi-v2.yaml) exposes `POST /api/v2/studies/vessel`. In protected mode, only the Editor and Administrator roles can initiate the calculation. The CLI rejects this mode. The request is limited to 16 KiB and the duration to 64 V/(A a₀). The target pressure is strictly between the backpressure and the initial pressure. The cross-section remains constant and strictly positive. No network or scenario is created. The [browser test](../../../../../../../scripts/test-vessel-browser.cjs) verifies export, a rejection before transmission, and an overly short horizon for the target.
