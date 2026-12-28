# C03 · Radial thermal memory in pipe

[Simultaneous contacts](../paroi53/README.md) · When multiple lots or cells share a thermal contact, symmetry and balance are verified separately.

Closing `thermal.dynamic` adds, for designated pipes, a wall temperature and a soil temperature per hydraulic cell. The gas parcels continue to carry mass, moles of each component, and enthalpy. The wall and soil states remain fixed, even after flow reversal. Pipes without an inlet in `dynamic.pipes` retain their historical exchange at coefficient `U` and prescribed soil temperature. Without `dynamic`, previously serialized results and their fingerprints preserve their structure.

## Assumptions and measurable parameters

The inner radius `r_i` is derived from the hydraulic diameter. The outer wall radius is `r_o = r_i + wall_thickness_m`. A homogeneous and isotropic soil annulus extends from `r_o` to `soil_outer_radius_m = r_f`, where the distant temperature is imposed. Boundary `pipe_ground_temperature_k` takes precedence over boundary `ground_temperature_k`. The radius `r_f` is a closure parameter for the annulus and distinct from the burial depth. The model assumes radial transfers, per cell, without lateral interactions between pipes, nor longitudinal conduction. It does not include surface geometry, aquifer, freezing, humidity variation, or distinct contact or insulation resistance. A site study must specify how the effective outer radius and soil properties were obtained.

The representative wall and ground temperatures are set at `sqrt(r_i r_o)` and `sqrt(r_o r_f)`. A layer between radii `r_a` and `r_b` has, per meter, a thermal resistance of `ln(r_b/r_a)/(2πk)` in m·K/W and a thermal capacity of `π(r_b²−r_a²) ρc_p` in J/(m·K). The gas film adds `1/(2πr_i h_g)`. The steady-state calculation uses the sum of these resistances, yielding a total resistance of `U = 1/(πD ΣR)` on the inner surface. Initial solid temperatures come from the steady-state conduction profile for the initial gas in each cell, unless explicitly provided.

Chaczykowski documents the need to account for heat storage in the surroundings. GazFlow's two-capacity model provides a synthetic discretization of radial thermal resistance and capacitance here. The paper's measurements and apparatus are outside the scope of the comparisons below. [Chaczykowski, *Applied Mathematical Modelling*, 2010](https://doi.org/10.1016/j.apm.2009.07.017) · [Osiadacz and Chaczykowski, *Chemical Engineering Journal*, 2001](https://doi.org/10.1016/S1385-8947(00)00194-7)

| Field of `dynamic.pipes.<pipe>` | Unit | Reference case |
| --- | --- | ---: |
| `wall_thickness_m` | m | 0.012 |
| `wall_conductivity_w_m_k` | W/(m·K) | 45 |
| `wall_volumetric_capacity_j_m3_k` | J/(m³·K) | 3 600 000 |
| `soil_outer_radius_m` | Distance from centerline | 0.9 |
| `soil_conductivity_w_m_k` | W/(m·K) | 1.6 |
| `soil_volumetric_capacity_j_m3_k` | J/(m³·K) | 2 100 000 |
| `gas_film_w_m2_k` | W/(m²·K) | 8 |
| `initial_wall_temperature_k`, `initial_soil_temperature_k` | Absolute Kelvin, optional | 300 and 295 |

The inner diameter of the reference cases is 0.6 m. These values are synthetic hypotheses, without material calibration or soil moisture data. The seven physical parameters are explicitly defined, finite, and strictly positive. The ground radius must exceed the outer wall radius. A radial pipe without a distant temperature is rejected.

## Transport, control and conservation

The solver preserves the existing hydraulic quadrature and the Eulerian pressure work `V Δp`. During each transport interval, it combines radial exchanges at half-interval positions around advection and adjusts the parcel's coverage of cells according to its mass share. Walls and crowns receive flows opposite to the exchanges they emit. When multiple contacts share gas or a wall, the calculation solves [all gas-wall contacts simultaneously](../paroi53/README.md) by exponentiating the system with frozen capacities. The Poisson sum applies contact exchanges without forming a dense matrix. The step is subdivided such that the product of the maximum relaxation rate and the duration remains less than or equal to 16. Beyond 1 024 subdivisions required for this exchange, the calculation requests a step reduction. Independent pairs on an aligned mesh retain the analytical formula for two capacities. For gas, `c_p` is evaluated by the local EOS and the temperature after transfer is recovered by inverting the enthalpy. Errors in fractionation, freezing of `c_p`, and delayed hydraulic coupling require refinement. A large parcel maintains a representative common enthalpy across its intersections. The uncertainty of this representation increases if the internal thermal front within a parcel becomes significant. The controller separately compares gas, wall, and ground temperatures between full trials and two half-steps.

`dynamic.conditioners.<node>` heats or cools only the gas injected from outside, upstream of the nodal mixing point. The setpoint `target_temperature_k` fixes the required enthalpy together with the composition and injection pressure of the time step. The non-negative power limits `max_heating_w` and `max_cooling_w` separately bound the two directions, setting them to zero disables the respective direction. The thermostat can follow variations in flow rate, temperature, or inlet acceptance test. It remains inactive during a withdrawal. This closure is instantaneous, without heat exchanger inertia, pressure drop, fuel consumption, or autonomous temporal control. The station cooler maintains its control and energy accounting independently.

`thermal.balance.radial` publishes the initial and final wall and soil inventory values, as well as the exchanges from wall to gas, wall to soil, and from remote field to soil. The gas separately publishes `conditioner_to_gas_j`, comprising the gross injection enthalpy and station work. By adding the gas balance in `u + gz` to those of the two solids, internal exchanges cancel out, and the combined residual depends on boundary flows, conditioning, stations, and remote soil flow. Outputs `radial_temperature_k` and `coupled_internal_energy_residual_j` are present when the study activates a radial pipe. The balance corresponds to the accepted interval. Spaced publications alone do not constitute a complete series of balances.

Restart points preserve `radial_cells` and the radial parameter fingerprint, per pipe and in hydraulic mesh order. They reject missing, truncated, or incompatible radial histories. A historical restart without memory remains valid with a historical closure. The remote soil temperature and conditioning setpoints are study conditions and are not included in the local property fingerprint of the pipes. The study stamp and condition log remain essential for exactly replaying the same scenario.

## References for acceptance testing

- Analytical relaxation with a wall thermostat at the boundary of the infinite reservoir. `T_g(0)=310 K`, `T_p=290 K`, `τ=1200 s`, `T_g(τ)=297,357589 K`. A second analytical check verifies the exchange between two finite capacities over two time intervals covering a large time step-to-time constant ratio.
- Three-day cycle on a cell, prescribed gas pressure, no matter flow. The distant temperature alternates between 286 and 300 K every twelve hours. An independent RK4 at 2 solves the entire circuit. Criteria before test at 150: maximum temperature error below 0.15 K and a reduction of more than a factor of two on the time step 600 s. The test restarts the same trajectory at mid-point and compares a recovered step with its continuous counterpart.
- A sealed pipe for one day with ideal gas, constant volume capacity `c_v = c_p − R`, remote temperature at 286 K, no injection or withdrawal. The same independent circuit provides `T`, then `p = p_initial T/T_initial`. The reference enthalpy is compared in J/kg from `c_p ∆T`. Final limits are 3 kPa and 400 J/kg. The combined residual of the step and errors are published for the three tested steps.
- Inversion with expansion and composition change. A 100 m pipe experiences a flow rate transition from withdrawal to hydrogen injection at the same end and suffers a 4 kPa drop in imposed pressure. The test compares results between continuation and restart, the sign of pressure work, the inlet parcel composition, mass and mole balances. Prior to inversion, the heating power of the injection is verified when it reaches 2 kW. The test also checks both signs of thermostat limitation.

The reference circuit code uses geometry and input properties without calling the GazFlow exchange kernel. The test quantifies numerical error in this reduced model. It neither evaluates a field history, nor soil freezing, nor high-Mach expansion, nor mixtures near phase boundaries. For sources with global properties and no composition, the existing restriction excludes thermal coupling. The H₂ reference case uses a detailed mixture with ideal EOS.

## Measurements

Since December 25, 2026, hydraulic measurements follow default pipe storage, with [thermal relaxation via coupled heat exchange](../../../model/02-pipe.md#coupled-thermal-analysis): the hydraulic stage carries pressure work and time-step exchange instead of receiving them with a delayed step. Previously published values, under isothermal storage, are recalled for reference; they remain those of `pipe_storage: isothermal`.

Over the three-day cycle, the largest temperature deviation among gas, wall, and soil temperatures decreases from 0.053456 K at 600 s to 0.003544 K at 150 s (unchanged: pressure is prescribed here). In the sealed pipe, pressure remains the most sensitive variable to coupling. All three steps pass below both acceptance thresholds; under isothermal storage, maximum deviations exceeded 3 kPa at 240 and 60 s, with only the 12 s step passing. The largest combined balance residual at the 12 s step is 5.11×10⁻⁵ J (4.87×10⁻⁵ J previously), below the reference case threshold of 10⁻⁴ J. Soil increments are summed before rounding to absolute temperature.

| Step | Maximum pressure deviation using RK4 | Maximum specific enthalpy deviation using RK4 | For reference, isothermal storage |
| ---: | ---: | ---: | ---: |
| 240 s | 661.94 Pa | 151.01 J/kg | 30 987.96 Pa; 1 374.07 J/kg |
| 60 s | 176.87 Pa | 41.13 J/kg | 10 045.88 Pa; 474.24 J/kg |
| 12 s | 36.75 Pa | 8.41 J/kg | 2 289.00 Pa; 114.88 J/kg |

During the inversion with H₂, the largest residue per component is 4.832×10⁻¹³ mol and the pressure work is −112 944.77 J (1.307×10⁻¹² mol and −112 979.99 J in isothermal storage). The restart reloads the same state and reproduces the same result. The TR-BDF2 test with adaptive time step verifies the transition from heating to cooling when the source heats up, as well as the continuity of wall storage at accepted time steps. This check isolates the accumulation of conditioning difficulties during startup: initial thermal conditions are in equilibrium, the delivered temperature remains at 310 K, and the bulk temperature increases from 309.99 to 310.01 K. An unbalanced startup on the same case required a time step smaller than the CFL inverse-admissible value. The inversion scenario is qualified with fixed time steps.

## Reproduction

From the root of the depot, after preparing the image and the Cargo cache. No external data set is required.

```sh
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-core \
  --test transient_dynamic_thermal -- --nocapture
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-core \
  --lib thermal::radial
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-core \
  --test transient_thermal_coupling --test transient_thermal_transport \
  --test steady_thermal --test steady_quality --test transient_quality_coupling
```
