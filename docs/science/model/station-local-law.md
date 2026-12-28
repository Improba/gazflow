# Local equations at the controlled station

The local law receives the absolute pressures at the two ports and the mass flow rate at the inlet. The first residual line carries the station control command. The other lines close the machine laws, the load distribution, and, depending on the equipment, the fuel and recycling. The velocities, intermediate pressures, and split flow rates are among the unknowns in SI units. The solver normalizes the residuals using the scales of each quantity. The pressure and flow rate scales come from the study. The numerical references for station-specific quantities are 100 kJ/kg for the height, the product of this height by the reference flow rate for the power, 300 K for the temperature, and the declared maximum speed of each machine for its speed.

In operation, the internal suction pressure is the upstream pressure minus the inlet loss. The internal discharge pressure is the downstream pressure plus the outlet loss. Each end adopts either a fixed loss from GasLib or ζ·ṁ·|ṁ|/(2ρA²) with the density at the network port, taken at the suction temperature, including at discharge (a dynamically induced loss underestimated by approximately 10%, see [limitations](../limitations.md)). Terminal resistances belong to the compression path. The bypass of a native station is a valve with no intrinsic loss and satisfies 0 ≤ ṁ ⟂ p_aval − p_amont ≥ 0. At zero flow and differential, the ratio indicates the contact point between the two regions of the valve. The bypass valve of an imported station from GasLib enforces p_aval = p_amont. Its signed flow remains determined by network balances within the link limits. A chosen CDF direction explicitly intersects these limits with ṁ ≥ 0 or ṁ ≤ 0. The ratio preserves the flow derived from balances, identifies any violated bound, and records the bypass characteristic and the requested direction. The active compression branch remains in direct flow. Shutdown imposes zero flow and releases both pressures. A discharge setpoint below suction activates the declared bypass or shutdown. The same applies when the maximum discharge pressure is below suction: the limit then prohibits any compression and would result in a negative required head. The bypass of a native station operates with no loss and thus never results in negative head lifting. [Schmidt et al., §2.2.1, figures 13 and 14](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=11) · [Pfetsch et al., §2.3 and equation (12)](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=6)

## Control in service: complementarity with flow rate

Notation: `m` is the net flow delivered by the station (input flow minus suction fuel), `c = min(r₀, …, r_k)` is the smallest of the normalized control margins (setpoint, minimum suction, maximum discharge, maximum input flow, high speed, choking, available power). The in-service control is represented by complementarity `0 ≤ m ⟂ −c ≥ 0`. In residual form, with function `min` of `complementarity.rs` and `r = −min(m, −c) = max(c, −m)`. The Fischer-Burmeister form, `r = −φ(m, −c)`, has the same roots. As soon as `c ≥ −m`, which holds for all points in service, `r = c`: the in-service operating behavior is that which preceded.

| `m` | `c` | Reading |
|---|---|---|
| `m > 0` | `c = 0` | In service: one margin is zero and the others are positive. Compression or recycling mode. Only one root with a direct flow. |
| `m > 0` | `c > 0` | No root. No limit is reached, yet the station could still act. |
| `m > 0` | `c < 0` | No root. A point violating a limit is no longer a solution. |
| `m = 0` | `c ≤ 0` | Closed by law. No margin can vanish at positive flow. Shutdown mode; the active equation equals the most negative margin. |
| `m = 0` | `c > 0` | No root. The setpoint can be served: the station does not shut down. |
| `m < 0` | Any case | No root. The machine's valve prevents any reverse flow. |

### Start and stop by ramping: fraction `ramp_fraction`

The optional field `ramp_fraction = w ∈ [0, 1]` of the control command in the service module limits only the setpoint margin `r₀` (`setpoint_margin`), not the limits. With `p₁` and `p₂` the pressures at the ports and `m` the inlet flow rate:

| Setpoint | Margin at `w` |
|---|---|
| Downstream pressure `p*` | `p₁ + w(p* − p₁) − p₂` |
| Ratio `ρ*` | `(1 + w(ρ* − 1))·p₁ − p₂` |
| Upstream pressure `p*` | `p₁ − (p₂ + w(p* − p₂))` |
| Input flow `q*` | `w·q* − m` |
| Speed | Rejected if `w` is declared (no speed card at zero) |

Absent and `w = 1` recover margins without bit-level fraction (the code retains original expressions). Declared value outside of `[0, 1]`, or infinite: rejection named `ramp_fraction`. At `w = 0`, the target has no height: for the three pressure setpoints, with `p₂ > p₁` the margin `p₁ − p₂` is negative and complementarity closes the station at zero flow, without singularity. With `p₂ = p₁` exactly, the margin is zero: the point lies on the boundary of the closure rule (strictly negative margin required), which no guarantee resolves. For the flow setpoint, `w = 0` imposes `m = 0` in service, without closure by law. The transient schedule interpolates `w` (absent equals one); see the document on the [piloted organs](10-organes-pilotes.md), section 5.3, case C8, test `station_ramp.rs`.

Closure: the closed region is where a margin of port (pressure setpoint or ratio, minimum suction, maximum discharge, maximum inlet flow) satisfies `r < −m`. Internal unknowns (velocities, intermediate pressures, splits, fuel, recycling) then have no physical meaning: they are reset to their initial values, no machine or drive is evaluated, and power, fuel, and recycling are zero. A machine limit (velocity, choking, power) never closes the station: at zero flow these margins are positive, and at positive flow the achieved limit fixes the operating point.

Illustrative case, with `a` fixed at 30 bar and the station oriented from `a` to `b`.

| Current situation | Root | Observation |
|---|---|---|
| Discharge setpoint at 40 bar, pipe `b`–`c`, `c` fixed at 50 bar | `m = 0`, `p_b = 50 bar` | `r₀ = −10 bar`. Closed, limit named: setpoint. No reverse flow. |
| Suction imposed at 25 bar, minimum suction set at 30 bar | `m = 0` | Constant suction margin negative. Closed, limit named: minimum suction. |
| Discharge setpoint at 40 bar, `c` fixed at 35 bar | `m > 0`, `p_b = 40 bar` | In service, `c = 0`. Behavior unchanged. |

A closed station does not generate any parameter error: a piston compressor with zero flow rate has zero speed, and the maximum power of a drive is evaluated only for positive shaft power. In the NLP domain (without closure), the maximum power margin of a stopped drive is equal to `−P` (zero at zero power) rather than being absent: the number of lines in the station remains the same at each iteration, which is required by the sparse block of the NLP.

Negative height. A station never operates through a pump or a negative height machine. When the discharge target (setpoint or maximum limit) is below the suction pressure, the station takes the declared bypass; otherwise, it shuts down. When the height depends solely on the network point (suction setpoint, flow rate, or velocity), the sign of the height is not a local property of the law: the ratio then remains outside the height limit, and this point cannot serve as a feasibility reference case. [Plan §4.4 and §4.5](../../plans/plan-noyau-v2.md)

Each turbocharger links its speed and suction flow rate to the isentropic height calculated by the same EOS used for volumetric density. The piston links flow to its nominal displacement and speed. In service, the control closes the minimum of the normalized margins from setpoints and upper limits. These margins cover the minimum suction pressure, maximum discharge pressure, declared maximum inlet flow rate, high speed, choking, available power, and piston torque or rate limits when declared. A reached limit may still leave a positive setpoint margin. The ratio provides margins in SI units, their scales, the first active equation, and all simultaneously reached limits. [Turbocharger Sheet](turbo-gaslib.md) · [Thermodynamic Sheet](04-stations.md)

In parallel, units share the same suction and discharge pressures. The flow rate of the last closed member balances the stage. Units on the same shaft share the same speed. Identical units in parallel on the same shaft also share the flow rate. With multiple free shafts, identical and free units on the same stage also share the flow rate. Other configurations require individually declared speeds to define their load distribution. Nominal speeds from the catalog serve as seeds. Stages succeed one another in numerical order and carry the temperature resulting from the enthalpy balance of the previous stage. The declared cooler may cap the temperature after the last stage. [Schmidt et al., §2.2.2](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=14)

The shaft power is summed via drive. Gas withdrawal occurs only once, after the calculation of the drive energy, based on the declared or calculated mass flow rate on PCI for the study composition. A withdrawal before compression reduces the fresh machine flow rate and the net downstream flow. A withdrawal on another node keeps the station's net flow equal to its inlet flow and adds a consumption at that node. The report publishes both port flows and fuel flow.

If a recycle is declared, its flow rate is complementary to the smallest low-speed or pumping margin. It increases the internal machine flow while leaving the net port flows unchanged. The suction mixture preserves the enthalpy of the fresh gas and return gas, reduced to suction pressure via isenthalpic expansion. The mixture temperature unknown closes this balance. Without recycle, a lower limit breach grants an out-of-envelope status and names the physical margin. Reduced piston displacement modes and missing maximum torques remain flagged by diagnostics.

In local tests, an 8 kg/s piston aspirates at 30 bar absolute. An isentropic temperature ratio of 1.1 yields a height of 52.5 kJ/kg, a real temperature of 337.5 K at η = 0.8, and a power of 525 kW. A power limit of 525 kW and a minimum suction pressure of 30 bar are simultaneously restored when a downstream setpoint remains unattainable. The tests confirm both forms of complementarity: stage temperatures, parallel sharing, common drive, and recycle. [Local Tests](../../../back/crates/gazflow-core/tests/station_law.rs) · [Network Tests](../../../back/crates/gazflow-core/tests/steady_l5c.rs)
