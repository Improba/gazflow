# Air tanks: how does discharge time affect them?

[Finite thermal exchange](echange53/README.md) · Three wall scenarios compared against the two limits below, on the same 96 observations.

[Study in GazFlow](etude/README.md) · Compare the first passage of a pressure in graphical mode or via CLI, then verify it independently by quadrature.

[Physical model](../../../../model/blowdown-e06.md) · [Accident domain](../README.md) · [Protocol](protocole.md) · [Results](comparaison.json)

**A rapid discharge leaves little time for heat to enter the tank.** The gas cools and its pressure drops faster than it would if temperature remained constant. During a slow discharge, heat exchange with the wall becomes significant.

![Pressures on small and large tanks. Rapid measurements are close to adiabatic calculation, while slow ones approach isothermal calculation.](../../../../../assets/decharge-cuves.svg)

## Comparison with two experiments

The symbols originate from [Dutton and Coverdill, Figure 4](https://www.ijee.ie/articles/Vol13-2/ijee924.pdf#page=7). Each panel uses its characteristic time V/(A a₀). Pressure and its errors are normalized by the initial pressure. A deviation of 0.01 thus corresponds to 1% of this pressure, regardless of time.

<!-- chiffres:cuves -->
| Blowdown | Assumption | Bias | Mean absolute error | Maximum absolute error | Intersections | With reading allowance |
|---|---|---:|---:|---:|---:|---:|
| Fast | Adiabatic | −0.01248 | 0.01300 | 0.02272 | 46/48 | 48/48 |
| Fast | Isothermal | +0.04107 | 0.04107 | 0.08000 | 18/48 | 22/48 |
| Slow | Adiabatic | −0.05548 | 0.05548 | 0.09311 | 13/48 | 14/48 |
| Slow | Isothermal | −0.00349 | 0.01666 | 0.03469 | 34/48 | 45/48 |
<!-- fin:cuves -->

The bias is signed from calculation to measurement, i.e., calculation minus measurement. An intersection means that the calculated curve crosses the uncertainty rectangle published for the symbol. The widened column adds the reading margin indicated in the [protocol](protocole.md). The initial time instant is excluded. Uncertainties may be correlated between points.

The adiabatic curve falls below the 48 central discharge observations of the slow discharge. The maximum error amounts to 9.31% of the initial pressure. Even the isothermal model misses three expanded rectangles. No assumption describes the entire domain. The two experiments simultaneously vary both the volume and the diameter of the throat. They do not allow all discrepancies to be attributed to heat exchange. The actual valve opening law, losses, and raw values are not identified by these measurements. Neither case qualifies for pipe rupture, shock, nor phase change. The network rejection remains in effect.

## Control of sonic transition and equilibrium

The [Atkinson Science calculation case, §6](https://atkinsonscience.co.uk/PDFs/WebApps/Discharge%20of%20a%20Pressure%20Vessel%20Theory%20Guide.pdf#page=21) uses a 50 L tank at 10 bar absolute, an outlet of 5 mm, and a back pressure of 1.01325 bar. The gas is air, with γ = 7/5. The example fixes the initial temperature at 298.15 K. The module detects the sonic transition at 16.91025 s. On the first ten pressure values after the origin, the deviation from rounded tables is less than 9.48 Pa.

The last point warrants separate verification. The guide [extrapolates the end of discharge](https://atkinsonscience.co.uk/PDFs/WebApps/Discharge%20of%20a%20Pressure%20Vessel%20Theory%20Guide.pdf#page=25) and gives 27.593 s. GazFlow obtains **28.16321 s**, which is 0.570 s longer. At 27.593 s, the calculated pressure exceeds the last tabulated value by 226.57 Pa and the back pressure by 221.57 Pa. Near equality, the flow rate tends toward zero. Extending the tangent may advance the contact time.

To control the integration without using this extrapolation, the [Python reader](compare.py) employs the adiabatic law primitive, independently of the numerical step in the [Rust code](../../../../../../back/crates/gazflow-core/src/blowdown.rs). Let b be the backpressure ratio, τ the reduced time, and P the reduced pressure. The first branch gives P = (1 + k τ)⁻⁷ with k = (5/6)³/5. In the second branch, set z = √((P/b)²⁄⁷ − 1). Energy conservation and the nozzle law give

```text
dτ/dz = −√5 b^(−1/7) (1 + z²)^(3/2)
F(z)  = [z √(1+z²) (2z²+5) + 3 asinh(z)] / 8
τ(z)  = τ_sonique + √5 b^(−1/7) [F(√0,2) − F(z)]
```

Equality corresponds to z = 0. Inverse dichotomy applies the same relation for any intermediate time. Over the eleven time points, the largest deviation from this solution is less than 10⁻⁸ Pa, and the two times differ by less than 10⁻¹¹ s. This agreement is based on the same physical assumptions.

## Reproduce the calculations

From the backend container, in `/app/back`, launch

```sh
cargo test --locked -p gazflow-core --test blowdown
cargo build --locked -p gazflow-core --example vessel_discharge
D=/app/docs/science/validation/transient/e06/cuve
python3 -B "$D/compare.py" target/debug/examples/vessel_discharge
```

The [program](../../../../../../back/crates/gazflow-core/examples/vessel_discharge.rs) reads a JSON study from its standard input. The end times increase from zero. Each line of output from table `states` provides the inventories at the end of the interval, the masses and energies discharged, and the heat received **over this interval**. Events are given in seconds since the start of the study. The maximum time step pertains to the subsonic adiabatic phase. The isothermal model imposes temperature and computes the required heat. It does not predict wall heat transfer.

```json
{
  "thermal": "adiabatic", "volume_m3": 0.05, "gas_constant_j_kg_k": 287.053,
  "gamma": 1.4, "pressure_pa_abs": 1000000, "temperature_k": 298.15,
  "max_step_s": 0.01,
  "segments": [
    {"until_s": 30, "area_start_m2": 0.000019634954084936207,
     "area_end_m2": 0.000019634954084936207, "back_pressure_pa_abs": 101325}
  ]
}
```

For the second hypothesis, replace `adiabatic` with `isothermal`. A backpressure exceeding the tank pressure on an open outlet results in a rejection. The calculation does not account for filling.
