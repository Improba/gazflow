# Composition and flow rates solved together, checked against exact solutions

**On a pipe, the default coupling recovers three exact mathematical solutions.** The old coupling, lagged by one time step, also converges there, but at first order with larger errors in both fillings.

These references are manually computed. None comes from GazFlow.

## Result

Error according to time step duration, using TR-BDF2. Since December 25, 2026, both thermal cases follow the default pipe storage, the [thermal relaxation](../../../model/02-pipe.md#coupled-thermal-analysis) with the exchange of the thermal model from the study. The isothermal filling, without thermal effects, maintains isothermal storage (`pipe_storage: isothermal`), which its exact solution assumes.

| Case and exact value | Coupling | 120 s | 60 s | 30 s | 15 s | Order |
|---|---|---:|---:|---:|---:|---:|
| Isothermal filling, 42.88 bar | Lagged | 55 865 Pa | 29 313 Pa | 15 090 Pa | 7 473 Pa | 1 |
| | default | 3 Pa | 3 Pa | 2 Pa | 1 Pa | Not applicable |
| Adiabatic filling, 43.45 bar | Lagged | 7 997 Pa | 3 073 Pa | 1 461 Pa | 700 Pa | 1 |
| | default | 1 721 Pa | 445 Pa | 110 Pa | 25 Pa | 2 |
| Cooling of a closed pipe, 283.045 K | Lagged | 0.0057 K | 0.0015 K | 0.00037 K | 0.000093 K | 2 |
| | default | 0.0057 K | 0.0015 K | 0.00037 K | 0.000093 K | 2 |

During isothermal filling, lot transport is exact at every time step. Only the correction loop termination remains, set at 10⁻⁵ on densities.

In a closed pipe with no flow, both couplings coincide: the hydraulic stage carries its own time-step exchange, and the lag of one time step affects only composition, which is constant here.

For reference, published values prior to December 25, 2026, in isothermal storage lagged by one time step: adiabatic filling 84,167, 42,018, 21,065 and 10,546 Pa lagged, 7,899, 1,976, 496 and 125 Pa by default; cooling 0.640, 0.287, 0.138 and 0.068 K lagged, 0.051, 0.012, 0.003 and 0.001 K by default. These values remain those of `pipe_storage: isothermal`.

## The three cases

- **Isothermal filling.** A 1 km pipe filled with methane at 30 bar, closed at one end, receives a mixture containing 30% hydrogen. The mass flow rate increases from 0 to 8 kg/s over 20 minutes. The final pressure is determined by the number of moles: `p = p₀ + R T m / (M V)`.
- **Adiabatic filling.** Same pipe, with a gas at 340 K entering a gas at 300 K. The first law of thermodynamics gives `p = p₀ + cp r / (cp − r) · T_entrée m / V`.
- **Constant-volume cooling.** A closed pipe loses heat to the ground. The temperature decreases exponentially, with the constant-volume heat capacity `cp − r`.

The gas is ideal and friction is negligible; otherwise, the solution is no longer accurate.

## Sudden change in acceptance test

A pipe with imposed inlet pressure and outlet flow rate receives suddenly 30% then 100% hydrogen. The inlet mass flow rate must immediately follow the new gas density, i.e., 1.475 and 0.251 kg/s instead of 2 kg/s. The default coupling is achieved within the first time step, with less than 2% error, without oscillation.

The previous coupling stabilized at a false value with TR-BDF2, or oscillated. A prediction without correction also oscillated and rejected steps at 100% hydrogen. This is the reason for the correction loop.

## Reproduce

```sh
cargo test -p gazflow-core --test transient_filling_exact -- --nocapture
cargo test -p gazflow-core --test transient_thermal_coupling closed_pipe -- --nocapture
cargo test -p gazflow-core --test transient_quality_coupling a_sudden_hydrogen
```

[Method](../../../model/06a-transient-quality-coupling.md#predict-composition) · [Filling](../../../../../back/crates/gazflow-core/tests/transient_filling_exact.rs) · [Cooling](../../../../../back/crates/gazflow-core/tests/transient_thermal_coupling.rs) · [Change in acceptance test](../../../../../back/crates/gazflow-core/tests/transient_quality_coupling.rs)

## Limits

- These cases verify that the equations are properly solved. They do not confirm whether the model accurately represents a real network: no measurements or SIMONE outputs are involved.
- A single pipe, ideal gas, negligible friction.
- Second-order requires a smooth solution. A sharp front or a sudden flow jump at the initial time reduces it.
