# Controls and balances of a station

This sheet defines the observable quantities and validation cases for work package L5c. The laws of head, power, and temperature are listed in the [machine sheet](04-stations.md).

## Flow rates and pressures

A suction-to-discharge oriented station has two network ports. The inlet flow rate is positive in this direction. The balance at the upstream node includes the inlet flow rate, and the downstream node balance accounts for the outlet flow rate. In the model with suction withdrawal, their difference is the mass flow rate of fuel gas. The withdrawal uses the combustible power and the mass-based heating value of the consumed gas. A recycling branch is internal to the station. Its flow rate is added to the flow rate passing through the machine and does not contribute to any net boundary flow rate. The machine's power, temperature, and margins use the flow rate passing through it. The return mixture must conserve mass and enthalpy at the suction point. [Plan §4.5](../../plans/plan-noyau-v2.md) · [Koch et al., chapter 2](https://www.ifam.uni-hannover.de/fileadmin/ifam/ordner/steinbach/publications/final/MO-21-Chapter-2.pdf)

Within a stage, parallel machines have the same suction and discharge pressures. The stage flow rate is the sum of their individual flow rates. In series, the discharge port of one stage feeds the next. Temperatures propagate with the discharge states and declared coolers. The GasLib configuration identifies machines, stages, and nominal speeds. Identical machines with symmetric control share the flow equally. Different machines can operate at multiple speed pairs for the same total flow and same pressures. A calculation with imposed controls must identify the individual setpoints that define this distribution, or indicate the remaining degrees of freedom. [Schmidt et al., §2.2.2](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=14) · [Domschke et al., configuration equations](https://link.springer.com/article/10.1007/s00186-016-0533-5)

### Modeling levels

The [public presentation of SIMONE](https://www.simone.eu/simone-simonesoftware-simulation.asp) distinguishes free compression studies, generic envelope, and detailed simulation. GazFlow exposes the three levels in hydraulic modeling with fixed controls. Selection is explicit. The absence of a catalog never transforms a detailed control into a simplified model.

| Control | Data and laws | Interpretation |
|---|---|---|
| `simplified` with `model.kind = free` | No map. Hydraulic setpoint and port bounds, unit efficiency. | Ideal reversible power. |
| `simplified` with `model.kind = generic` | Fixed adiabatic efficiency in ]0, 1]. Curves of minimum and maximum mass flow rates and maximum shaft power. | Mechanical power of an equivalent unit, without consumption of its drive. |
| `in_service` | Installed configuration, stages, velocities, limits, drives and auxiliaries from the catalog. | Machine points and fuel calculation according to specified laws. |

For simplified models, the ratio is that of internal pressures after accounting for port losses. The height H and temperature are calculated using the suction compression law from [machine reference](04-stations.md). The power is equal to `m H / η` in W. No fuel withdrawal is modeled. The delivered flow rate is thus the inlet flow rate. Envelope values are linearly interpolated between consecutive ratios. The first ratio must be 1. The last is a control limit. For iterations outside the grid, terminal values extend the solution, while ratio and height margins retain their sign. A flow below the minimum is flagged out of envelope. No automatic recycling occurs.

A configuration identifier distinguishes each set of assumptions in the balance. Only the setpoint of an unchanged configuration can be interpolated. A model change requires a stepwise transition. Speed commands and auxiliary commands are reserved to the catalog. The CSV v1 format does not carry the simplified command. The NoVa search and verification excludes the deviation to avoid assigning a machine cost or feasibility to a pre-defined power level.

### Parallel network stations

Several stations whose suction and discharge ports occupy the same two zones after contraction form a group if their pressure absolute setpoint or ratio setpoint is identical. The first station among those regulating retains the pressure setpoint. The residual control of the others imposes `ṁ_i = w_i·Σ_j ṁ_j`, in mass flow rate input. Each station may declare a positive relative weight `load_sharing` in its control. The default weight is 1. The calculation normalizes the weights among stations sharing the load at the current iteration, and preserves the same number of lines.

A stopped station, bypassed, or one whose operation is piloted by a control equation resumes its own station control law. The remaining compression flow is shared among the other stations. The `station_load_sharing` report publishes the leader and normalized weights when at least two stations share a flow. In NoVa, a discrete configuration declares which stations are in service. The NLP enforces the distribution on this group before replaying the point with its common pressure setpoint.

At the coincidence of a flow limit and a setpoint, multiple distributions may nullify all local equations. The group retains a pressure line. It reintroduces into the weighted sharing a station whose requested share is strictly below its capacity and renormalizes the weights after removing saturated stations. Capacity here is either the upper flow limit or the one derived from the generic power limit for the iteration height. At 6 kg/s requested and equal weights, a 4 kg/s limit leaves the sharing at 3 and 3. At 12 kg/s requested, the flows become 4 and 8.

The sharing concerns stations in the network. In `GasLib-582.cs` (SHA-256 `cbeba2ec201f00839c2653e4ec8e43b2fb37793f1eabc356dd68f21f5cdf98df`), `compressorStation_5/config_3` places stations in the same stage `compressor_2` (piston, shaft `drive_2`) and `compressor_1` (turbo-compressor, shaft `drive_1`). Two distinct cards and two independent shafts allow multiple distributions under only a pressure setpoint. The control-imposed calculation requires a speed on one shaft and uses the other to maintain the station setpoint. The nominal speeds from the file are used to initialize the machines. [Configurations GasLib](https://gaslib.zib.de/testData.html) · [Station Data](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=14)

## Control regions and boundaries

Margins are scaled by their unit and a positive reference declared in the calculation. An available upper limit is positive. At the constrained point, the margin of the active limit is zero. All simultaneously reached limits are restored. The numerical residual and physical margins are separately controlled.

| Current situation | Active equation or status | Observation to verify |
|---|---|---|
| Forced shutdown | Zero flow through the station | Each port retains its network pressure. Power and fuel are zero. |
| Native bypass forced available, pass direction | Pressure equality: the station bypass has no pressure loss | Suction setpoint, flow, or speed setpoint requiring a discharge pressure below suction |
| Native bypass against a downstream pressure higher than the setpoint | Valve closed | Flow, power, and fuel are zero |
| Bypass open on an imported station from GasLib | Pressures are equal; signed flow at boundaries and selected decision directions | Reverse flow is possible with machines stopped and fuel flow zero. [Modeling decision](../../architecture/adr/l5c-bypass-station-gaslib.md) |
| Suction setpoint or maximum discharge is below suction | Bypass is active if installed; otherwise, compression stop is signaled | No negative machine head |
| Setpoint or pressure limit unreachable at positive flow (downstream pressure held higher than setpoint by the network, suction imposed below minimum) | Station closed by law: `0 ≤ ṁ ⟂ −min(marges) ≥ 0` gives zero flow | Shutdown mode; limit in cause named by active equation; no reverse flow; power and fuel are zero. [Truth table](station-local-law.md) |
| Suction setpoint, flow rate, or velocity point at service that would require a discharge pressure lower than the suction pressure | At steady state, the state loop closes the station and re-calculates the network | Zero flow and active equation `below_suction`. The result preserves the original setpoint. |
| Setpoint pressure is achievable | Downstream network pressure equals setpoint pressure | Speed, power, and allowable envelope margins are satisfied |
| Available power exhausted before reaching setpoint | Shaft power equals available power of the concerned drive | Downstream pressure below setpoint |
| Suction at minimum | Suction pressure equals its lower bound | Load increase at the station reaches this limit. |
| Maximum velocity, choking or maximal backflow | Zero margin on the corresponding limit | Other margins and unmet setpoints remain visible. |
| Pumping or low speed, recycling available | Recycling flow rate and low complementary margin | Net supply flow, machine flow and recycling flow published separately. |
| Point below lower limit without recycling | Out of envelope with the name of the limit | The point cannot serve as feasibility reference case. |
| External path open without loss around the station | Both ports have the same pressure in the contracted group | Report any undetermined circulation. An incompatible compression ratio cannot produce a publishable circulating flow rate. |

A station that draws fuel gas from a third explicitly declared node must represent the withdrawal at that node. Closing it simultaneously at the suction port would count fuel twice. The station and network files are kept separately to distinguish machine consumption and actual routing.

### Station closure on pressure inversion

The steady-state direct calculation handles closure outside Newton iterations. Two pressures imposed at ports allow a decision prior to assembly. In other cases, a converged point with backflow below suction triggers a new calculation with the station shut. Closure requires a deviation exceeding the solver's relative tolerance applied to the highest port pressure. Reopening a closed station additionally requires a backflow exceeding suction by a relative margin of 1e-6 of that suction value, to prevent solver noise from oscillating the operating mode. The loop allows at most 32 mode switches, independent of Newton iterations. A repeating sequence of modes or reaching this bound is signaled as ill-posed. If closure renders the network ill-posed, no converged result is published for this calculation.

### Closure on pressure inversion in transient mode

The transient applies the closure and reopening criteria to the end-of-step pressures, outside of Newton's method. The state preserves the stations stopped by this rule in `logic_stopped_stations`. At the initial steady state, this set corresponds to the stations under `BelowSuction`. In an older file lacking this information, it is empty.

When an inversion is detected during a ramp, the controller first searches for closer end-of-step points under the previous law. It then restarts the switching interval using Euler with the new set and checks the pressures again. A change in the test date requires restarting the decision from the last accepted state. Beyond two changes of the set for the same end-of-step point, the calculation is flagged as improperly posed and identifies the affected stations. The result of a closed station retains its original setpoint and the `BelowSuction` equation. The [decision intervals for case C10](ruptures57.md#station-closure) provide the actual resolution achieved. In adaptive mode, the limits on slope breaks remain applicable.

A ramp for operation or shutdown (`ramp_fraction`, [piloted components list](10-organes-pilotes.md) section 5.3) coexists with this rule without modifying it: the inversion rule reads only pressures, never the fraction, and applies only to upstream setpoints, either flow or velocity. For an upstream or ratio setpoint, closure at `w` low is achieved via local law complementarity (negative setpoint margin), not by this rule. For an upstream or flow setpoint, both mechanisms may act; this case is not covered by a ramp test (case C8 uses a downstream setpoint).

When a failure occurs with components whose active equation no longer links pressures, the steady-state diagnosis examines the pressure components at the last iteration and identifies the nodes in demand without reference and the works that bound their zone. It describes the state of the calculation at the moment of failure.

## Observation of stations in transient operation

The [balance](../../../back/crates/gazflow-core/src/transient/balance.rs) reads the previously computed ratio at the end of each accepted step, before output filtering. It ignores rejected trials and internal integrator steps. Storage is bounded by the number of distinct stations, modes, and constraints in the study.

- Per node, the dated extrema concern the actual recirculation flow rate and the fuel flow rate, in kg/s. Fuel may originate from another node. Using the outlet flow rate from the model avoids subtracting it twice. An integral of consumption would also require internal time steps.
- Per configuration, equation, topic, and unit, the minimum is the signed margin in its physical unit. In case of equality, the first time instance is retained. The overrun and undershoot counters come from the model's lists. For example, a limit causing a zero-flow closure may have a negative margin without violating constraints. The first observed overrun is dated at the end of the time step.
- For the global summary, each margin is divided by its positive resolution scale before comparison. This dimensionless ratio serves for numerical diagnosis. The physical amplitude of a reserve must be read in detail per constraint. The overall set includes the setpoint.
- A node without evaluable margin renders the global coverage of margins partial if another node provides one, and incomplete if no node provides one. A constraint applicable only over a few time steps retains its own counter. Neither the initial state nor a period without a report counts as a null observation.

[Tests and reference cases B06](../validation/stations/b06.md)

## Derivatives and mixing of temperatures

The station law uses the same gas properties as the pipes. For a thermal table, pressure and temperature derivatives come from interpolated polynomials. An isothermal table rejects a stage temperature different from its reference. For a direct EOS, the kernel uses the density gradient from the EOS, followed by central differences for missing derivatives of κ and enthalpy. The relative steps are ε^(1/3) at first order and ε^(1/4) at second order, where ε is the floating-point precision. The thermodynamic table provides the NIST point reproduced through this interface.

The mixture determines T at the outlet pressure such that the sum of the inlet enthalpy flows equals the outlet enthalpy flow. The inlet flow pressures may differ. The ideal gas test checks temperature and its two derivatives with respect to flow rate. The methane GERG test verifies the balance on two inlets at 60 and 30 bar, expanded to 25 bar. The table test checks the temperature derivatives of height within a mesh cell. [Mixing and height tests](../../../back/crates/gazflow-core/tests/station_state.rs)
