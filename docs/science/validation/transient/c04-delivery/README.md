# C04 · Delivered gas mixture and quality

The transient calculation can audit the constituents and the mass origin of delivered gas. A mixing station here is an internal junction of the network, without dedicated storage. Incoming flows are mixed by mole per component. Hydraulic conditions, valve controls, and, if activated, the enthalpy balances of C03 apply normally. H₂ limits from a study produce a diagnosis without altering flow distributions or organ control settings.

## API v2 declaration

In a command `POST /api/v2/simulate/transient`, activate `model_options.quality`, provide `closure.quality`, and the molar recipes of injections. The following object is added at the first level of the command.

```json
{
  "delivery_audit": {
    "injection_nodes": ["a", "b"],
    "mixing_nodes": {"mix": {"maximum_hydrogen_mole_fraction": 0.20}},
    "delivery_nodes": {"out": {"minimum_hydrogen_mole_fraction": 0.00,
                              "maximum_hydrogen_mole_fraction": 0.20}}
  }
}
```

The identifiers refer to existing nodes. `mixing_nodes` designates internal junctions and `delivery_nodes` designates outlets. Both bounds are optional and inclusive, expressed in molar fractions within `[0,1]`. The calculation treats values differing by at most 16 machine epsilon as equal to account for numerical normalization. A junction with negligible flow or an outlet without withdrawal over the interval does not generate a measurement for that interval. If a boundary becomes injective upon inversion, its node must be listed in `injection_nodes` and its acceptance test must be available. The transport plan may modify this acceptance test via `injection_composition_knots`.

`quality.balance.delivery_audit` provides the ratio of the accepted physical step. `quality.delivery_audit_cumulative` accumulates all accepted steps up to the published sample. The final result `delivery_audit` and the terminal WebSocket frame reproduce this accumulation. A publication filter does not remove intermediate steps from the accumulation. The ratio remains absent until at least one step has been accepted. Result exports and the study dossier preserve the results or inputs necessary for replay.

## Measurements and bases

- `delivery.mass_kg`, `component_moles`, and `origin_mass_kg` describe the integrated sampling. Components follow the GERG order. Tracing follows the **mass** and assigns shares per injector node, including when multiple acceptance tests are identical. The origin of the initial inventory remains `initial_stock_kg`. Attribution by source and by constituent would require additional tracers. Tracing begins at the physical injection point of the studied network.
- `gross_energy_j` is the integral of the mass PCS multiplied by the withdrawn mass flow rate. `gross_calorific_value_j_kg` is its quotient divided by the delivered mass. `gross_energy_balance` preserves the initial and final linepacks, injections, withdrawals, and fuel on the same basis. The chemical accounting of the PCS is distinct from the thermal enthalpy balance, which includes heat, pressure work, and station flows.
- `reference_volume_m3` is the integral of the volume at 101 325 Pa absolute and at the declared counting temperature. `gross_wobbe_j_m3` contains the minimum and maximum values encountered, determined at each front subinterval. When volumetric method is unavailable on at least one subinterval, the volume and Wobbe range of the accumulated balance are stored in `null`. The calculation does not average Wobbe indices to produce a representative index.
- `hydrogen` indicates extreme fractions and durations strictly above or below bounds, limited to flow intervals. The concentration at the mixing station uses the incoming flow rate. Delivery uses the actual gas withdrawn, after transit time within the network. Durations follow transport and its temporal integration, without claiming to date a measured signal.

The combustion reference (`c25` in reference cases) is independent of the volumetric reference (`c15`, 288.15 K). The existing calculation uses ISO 6976 methodology, starting from a known molar composition. Global values such as PCS, density, or Wobbe index generally do not identify this composition. The `delivery_audit` pathway rejects pseudo-components described solely by global properties or by active injection without an acceptance test. These diagnostics do not constitute authorization for metering or billing. [ISO 6976:2016](https://www.iso.org/standard/55842.html)

## Conservation and restart

The origin shares the same withdrawals, transfers, and feedings as the parcels. The nodes mix tracer masses with the matrix of instantaneous transfers. The C02 fusions preserve origin masses and do not fuse significantly distinct tracers. The audit adds to policy C02 the declared H₂ limits, with appropriate inclusive sides. If the requested ceiling makes it impossible to maintain a composition or origin front, the step is rejected with a capacity diagnosis. The restart point preserves the parcel and node shares, the model, and the cumulative values. A rejected step does not contribute to the cumulative values. The tracer memory is proportional to the number of retained parcels and declared sources. Tracers add a mixing system to be solved when the audit is activated. No significant memory or time gain is derived from these reference cases.

The source-based balance, in kg, independently compares the final inventory against the initial inventory and all injected, withdrawn, and consumed exchanges. The residual remains visible. The constituent-based balance tracks moles of each species, ensuring that the chemical energy account remains additive even if mass PCS, volume, and Wobbe indices evolve differently.

## Reference cases

The synthetic small network first receives 8 mol/s of CH₄ and 2 mol/s of H₂ for 10 s, then 6 mol/s and 4 mol/s for 10 s. The gas flows through a pipe initially containing 0.5 kg of methane. The imposed flow rates are computed from molar masses, without field measurements. The initial methane tracer remains distinct from the injected methane. The mixture reaches exactly 20 % then 40 % of H₂. An independent oracle uses mass translation within the pipe, molar PCS additivity, and the volumetric and ISO Wobbe formulas for the binary mixture. Tests compare delivered mass, origins, transport durations, energy, and extreme Wobbe values. A second benchmark uses identical acceptance tests to verify that they are insufficient to identify the origin.

The test with C03 imposes the same flows at two injection temperatures and includes heat storage in the wall and the soil. Its perfect gas uses a constant synthetic specific heat capacity that remains above `R` for both pure recipes. It compares the energy content ratio to the isothermal scenario and separately checks the enthalpy and solid balances. The reduction test C02 selects a ceiling that would prevent maintaining a crossing if ignored and requires rejection of the step.

The reference case delivers 2,3668972 kg and 138,496,578.095 J over the 20 s period. The pipe contains 0.5 kg. The first mixture arrives at 3.777250 s. After the flow rate change at 10 s, the second mixture arrives at 14.793024 s and the overrun lasts 5.206976 s. The Wobbe extremes reach 45.735597 and 50.671094 MJ/m³ based on the defined counting method. Both HTTP publication modes and the study dossier replay return the same cumulative report in the service reference case.

### Active compressor, inversion and expansion

The second test combines C02, C03 and C04 over 48 s in 24 Euler steps of 2 s. Nodes `a` and `b` inject toward `mix`. `a` stays at 3 MPa absolute and feeds the junction through an electrically driven reciprocating compressor. An exit `e` withdraws 22 kg/s at `mix`, allowing flow in pipe `mix→d` to reverse without reversing the compressor. The 100 m pipe has an internal diameter of 0.5 m and is divided into two cells. The radial parameters match those of synthetic reference case C03, with far-field soil at 290 K. Sources `a`, `b` and then `d` inject at 297, 310 and 300 K. The ideal gas has a constant mass-specific `c_p` of 2 200 J/(kg·K) over this mixture range and its specific gas constant varies with molar mass. The case uses physical tolerances consistent with this range, without extrapolating CP to pure H₂.

At 24 s, the discharge setpoint drops from 4.20 to 4.18 MPa absolute, `b` increases from 2 to 3 kg/s and reaches 20 to 40% molar H₂, and `d` transitions from a 5 kg/s withdrawal to a 1 kg/s injection at 50% molar H₂. The electric motor drives compression without any fuel gas withdrawal. The test verifies the setpoint pressure, the direct flow rate at the station, and the presence of the compression enthalpy flow.

The independent oracle maintains its own queue of moles per kilogram, initializes its inventory from the declared state and takes the **simulated** port flows and discharge flow as inputs. It computes the mass displaced up to the front and the moles withdrawn at both outlets. Pressure work is recomputed by geometric integration of pressure changes at the ends of each cell. Injection enthalpy is recomputed at the prescribed temperatures. The thresholds set for this case are 10⁻⁷ mol for delivered composition, 0.02 J for higher heating value and 10⁻³ J for the combined thermal balance at each step. The restart test serializes the full state at 24 s and compares every remaining step with the uninterrupted run.

The maximum deviation in the calculated mole delivery amounts to 1.364×10⁻¹² mol. The largest defect in the gas, wall, and soil balance is 1.989×10⁻⁵ J. At the transition in operating mode, the pressure work amounts to −374,574 J and the flow rate at the outlet of the pipe at `mix` is −2.471 kg/s. The pipe utilizes a maximum of 26 parcels. These values, since December 25, 2026, follow the default pipe storage setting, the [thermal relaxation with coupled heat exchange](../../../model/02-pipe.md#coupled-thermal-analysis); in isothermal storage, previously published and consistently obtained with `pipe_storage: isothermal`, they were 9.095×10⁻¹³ mol, 2.620×10⁻⁵ J, −375,607 J, and −2.096 kg/s, with 26 parcels. The flow rate at the transition in operating mode is the most sensitive parameter to the storage law (+18%); this reference case lacks an external benchmark to resolve the two values. The restarted steps reproduce the continuous steps. The flow rates and pressures used by the oracle are numerical outputs. The reference case monitors their usage and the coupled balances within the synthetic network. It does not validate these hydraulic trajectories through an external solution and contains no field measurements.

### Reproduce

```sh
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-core \
  --test transient_delivery_audit --test transient_delivery_coupled -- --nocapture
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-server \
  --test api_v2 gas_delivery_audit -- --nocapture
```

## R07 · Arrival time and balance during composition change

Test `r07_each_delivery_matches_the_displaced_masses_across_a_restart` completes command `transient_delivery_audit` above. It subdivides each of the two injections of 10 s into 1, 7, and then 40 equal parts. At 10 s, the state is exported in JSON and then re-read for the second injection. The reference is analytical in terms of mass displacement. For a withdrawn mass M, the first 0.5 kg comes from the methane storage. The subsequent masses originate from the first acceptance test within the limit of 10 q₁, then from the second. The cumulative time above 20% H₂ is the maximum of zero and t − 10 − 0.5/q₂ in seconds. The flow rates q₁ and q₂ are the sums of molar flow rates multiplied by the molar masses of each species.

On December 20, all three subdivisions pass, totaling 96 observations, with a threshold of 10⁻¹⁰ s for the duration of exceedance and 10⁻⁵ J for the accumulated chemical energy. The separate thermal control recovers a maximum deviation of 0.003544 K over three days at a time step of 150 s. These reference cases assume known flows. They do not measure physical dispersion. The [uncertainties in mixture properties](../../h2-binary-thermophysics/README.md) remain distinct from transport errors.
