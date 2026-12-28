# Core v2 conventions

The constructors and accessors of `gazflow_core::units` name the unit. Internal pressure is absolute and strictly positive. Conversion of a relative pressure requires the local atmospheric pressure. Thus, 2.50 barg with an atmosphere of 0.82 bar yields 3.32 bar absolute.

| Quantity | Internal representation | Convention |
|---|---|---|
| Pressure | Pa | 1 bar equals 100 000 Pa. |
| Temperature | K | 0 °C equals 273.15 K. Absolute zero is excluded from the gas domain. |
| Mass flow rate | kg/s | Positive from origin to element endpoint. |
| Node injection | kg/s | Positive at network entry. |
| Distance | m | Finite, positive, or zero value. The element enforces its geometric bounds. |
| Composition | Molar fraction | The [21 molar fractions](01-gas.md) must sum to 1 within 10⁻¹². |
| Reference volumetric flow rate | m³/s | The signed value travels with the reference temperature and pressure. |

Unit conversions use the [SI Brochure, BIPM](https://www.bipm.org/en/publications/si-brochure). The default normal flow refers to 273.15 K and 101 325 Pa (Section §3.2). A flow at 15 °C carries its own reference and is denoted Sm³/s.

## Normal flows and GasLib data

The formulation reference for the published GasLib nomenclature is **273.15 K and 101 325 Pa**, with `Q₀ = ṁ/ρ₀`. Schmidt et al. specify that the flows in files `.net` and `.scn` are normal volumes, and mass conservation can be written in volume when the normal density is uniform. [Pfetsch et al., §2, p. 4](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=4) · [Schmidt et al., §2.2.4](https://doi.org/10.3390/data2040040)

The values `normDensity = 0,785 kg/m³` and `molarMass = 18,5674 kg/kmol` from GasLib-11 yield approximately 288 K when derived from temperature using the ideal gas law at 101 325 Pa. This inference depends on the choice of equation of state. The conversion in the file uses the actual value declared in `normDensity`. For a network with multiple densities, converting volumetric envelopes into mass bounds requires an explicit density. A fixed withdrawal setpoint may remain in normal volume and use the calculated mixture density from the steady-state quality. [Data model](../../architecture/data-model.md#reference-flow-conversion) · [Quality calculation](06-quality-energy.md#pcs-wobbe-and-nomenclature)

The atmospheric reference for conversion of `barg` is a distinct parameter from the volumetric reference. The GasLib schema indicates the default unit choice. GazFlow exposes the benchmark convention at 101 325 Pa and allows providing a local atmospheric pressure. [GasLib schema documentation](https://gaslib.zib.de/documentation.html)

## Serialized options

The following values pertain to the [Rust kernel](../../../back/crates/gazflow-core/src/options.rs). In an options structure, a missing field takes its default value. Unknown fields are rejected. The [units and reference conditions](../../../back/crates/gazflow-core/src/units.rs) also apply to explicit values.

| Field of `model_options` | Default | Sensitivity |
|---|---|---|
| `eos` | `gerg2008` | [Gas equation of state](01-gas.md). |
| `friction` | `colebrook_white` | Required friction law. |
| `convective_term` | `false` | Convective momentum term. |
| `thermal` | `false` | Hydraulic-thermal coupling. |
| `quality` | `false` | Composition transport. |
| `pipe_storage` | `thermal_relaxation` | Pipe storage law in transient mode: `thermal_relaxation` (temperature difference between relaxed gas and wall with calculated exchange time: `c_s` for rapid variation, `c_T` for slow variation), `isothermal` (wave speed `c_T`) or `isentropic` (no exchange, fixed origin, rejected with `thermal`). With `thermal`, relaxation follows the thermal model exchange of the study, starting from lot temperatures ([coupled thermal model](02-pipe.md#coupled-thermal-analysis)). The fingerprint always names the law, including `isothermal`; a fingerprint without this field, prior to default relaxation, indicates isothermal storage. Outside the fingerprint, a serialized entry omits the law by default; the study folder always names it, and an archived request without this field is reinterpreted as isothermal. [Thermal relaxation storage](02-pipe.md#thermal-relaxation-storage) |
| `reference_conditions` | 273.15 K, 101 325 Pa | Absolute temperature and pressure for the reference volume. |

| Field of `solver_options` | Default | Sensitivity |
|---|---|---|
| `relative_tolerance` | 10⁻⁸ | Threshold on element equations and scaled step norm (§5.1). |
| `continuity_tolerance` | 10⁻¹² | Relative threshold for continuity (§4.3). |
| `ncp_switch_residual` | 10⁻⁴ | Threshold for switching from Fischer-Burmeister to minimum or projection form. |
| `max_iterations` | 80 | Numerical budget per nonlinear solution. |
| `integrator` | `implicit_euler` | Euler implicit. Option `tr_bdf2` selects two implicit stages. |
| `step_control.adaptive` | `true` | Allows adaptive step size based on error balance. |
| `step_control.min_seconds` | 0.1 s | Required lower numerical bound. The [Courant inverse floor](07-numerics.md#first-transient-euler-step) depends on the mesh. |
| `step_control.max_seconds` | 300 s | Required upper numerical bound. |
| `step_control.max_step_ratio` | 2 | Initial step ratio limit, subject to physical floor. A reduction after rejection may exceed this. |
| `step_control.relative_tolerance` | 10⁻⁴ | Allowed local relative error. |
| `step_control.absolute_density_kg_m3` | 10⁻⁶ kg/m³ | Absolute local error scale on density. |
| `step_control.absolute_flow_kg_s` | 10⁻⁶ kg/s | Absolute local error scale on flow rate. |
| `step_control.absolute_temperature_k` | 10⁻³ K | Absolute local error scale on gas, wall, and ground temperatures monitored by thermal dynamics. |
| `step_control.error_estimator` | `step_doubling` | Doubling of time step. The `embedded` option requires the conditions from the [adaptive control TR-BDF2](07-numerics.md#schedule-and-time-step-control) to be used. |
| `composition_coupling` | `predicted` | The hydraulics reads the composition and temperature [predicted at each stage's date](06a-transient-quality-coupling.md#predict-composition), then corrects them with the resolved flows. The `lagged` option retains those from the last accepted state and is used to replay previous calculations. |

Tolerances and durations are finite and strictly positive. The maximum duration must reach at least the minimum. The maximum ratio is finite and greater than or equal to 1. The maximum number of iterations is non-zero.

The [fingerprint `ModelStamp`](../../../back/crates/gazflow-core/src/result.rs) preserves the model and solver options, the version of `gazflow-core`, the evaluation mode of the EOS, and two distinct SHA-256 fingerprints of the network and boundary conditions. At serialization, the absence of the field `step_control.error_estimator` means `step_doubling`. The field `composition_coupling` is always written. Its absence indicates a calculation prior to prediction, thus `lagged`. Reading a fingerprint and the [replay of a historical folder](../../contracts/study-v1/README.md#reading-earlier-versions) apply this convention. A new request omitting this field uses `predicted`.

Here is the JSON representation of `SolverOptions::default()`.

<!-- solver-defaults -->
```json
{
  "relative_tolerance": 1e-8,
  "continuity_tolerance": 1e-12,
  "ncp_switch_residual": 1e-4,
  "max_iterations": 80,
  "integrator": "implicit_euler",
  "step_control": {
    "adaptive": true,
    "min_seconds": 0.1,
    "max_seconds": 300.0,
    "max_step_ratio": 2.0,
    "relative_tolerance": 1e-4,
    "absolute_density_kg_m3": 1e-6,
    "absolute_flow_kg_s": 1e-6,
    "absolute_temperature_k": 1e-3
  },
  "composition_coupling": "predicted"
}
```

A `Solution` result contains three convergence norms, the number of iterations, and the equation most distant from its target. A norm that is infinite, negative, or above its threshold produces `NotConverged`. A poorly posed topology or boundary condition produces `IllPosed` with the affected objects. These contract tests are located in [the foundation tests](../../../back/crates/gazflow-core/tests/foundations.rs).

### Local setpoint of GasLib regulator

In `Gas.xsd`, the type `controlValveType` allows for a local regulator with `pressureSet` or a regulator controlled within a differential interval. The import preserves the local setpoint in `pressure_set_pa_abs`. A value in barg uses the import's atmospheric reference. The simultaneous presence of a local setpoint and differential bounds triggers an error naming the regulator. [GasLib Schemes](https://gaslib.zib.de/format.html)
