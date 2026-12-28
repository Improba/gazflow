# Time and composition resolution on the network

## Startup and abrupt control changes

In the core Rust API, `TransientConfig::post_jump` is empty by default.
Setting it to `Some(PostJump { span_s: 300., max_seconds: 18.75 })`
caps the time step at startup and at each boundary discontinuity
recognized by the schedule. A continuous ramp does not retrigger this
rule at every hourly breakpoint. Each new discontinuity restarts the
window at the actual maneuver time, even if a condition delayed the
command. A spontaneous flow reversal alone does not trigger the rule.

For a step starting at $t$ and a window last started at $t_0$, the cap
applies when $0 \leq t-t_0 < \Delta$. The last step may therefore end
after the window closes. The rule adds no physical stop. The smallest
active cap applies. The solver also anticipates the next scheduled jump
to respect the maximum ratio between consecutive steps at restart.
An incompatible stability floor can prevent the run. An unresolved
event interval precludes validation of the event time even if the
simulation reaches the end. Refinement studies bound the rule by the
global time step and include this option in the input fingerprint.

To enforce specific times, `maneuver_windows(duration_s, events,
span_s, max_seconds)` generates windows for `step_windows`.
The function includes startup, merges overlapping windows and truncates
windows at the end of the study. Window boundaries become mandatory
stops. The schedule still enforces the other maneuver times.
The [Y-shaped network](../validation/transient/independant66/README.md) illustrates the difference between the
departure of a front and its passage at the sensors.

## Initial selection of composition classes

`ParcelRefinement::from_stationary(network, initial, outlet_count,
horizon_s, subdivisions)` applies to a steady-state starting point
with its transport columns. Pipes with nonzero flow are ranked in
descending order of $|p_{amont}-p_{aval}|\,|q_m|$, then by identifier.
This empirical indicator uses the upstream and downstream pressures.
It does not have the dimensions of power and provides no error bound.

The downstream ends of the top-ranked pipes serve as starting points
for a backward traversal. Transit time is the initial mass divided by
the absolute mass flow rate. Components without storage have zero
transit time. Dijkstra’s algorithm retains the shortest travel time
to each node. A pipe is selected in full if its outlet can reach a
starting point in less than `horizon_s`. Zero-flow links are excluded.
An empty selection returns `Ok(None)`. The benchmark uses 1% of the
column count rounded up, 24 h and ten subdivisions.

The selection remains fixed throughout the day. Late reversals, the
opening of a valve initially closed or the arrival of gas with a very
different composition may make it unsuitable. The study must check
sensitivity to grouping at a fixed grid separately from sensitivity to
the time step with fixed classes. See the [GasLib-4197 benchmark](../validation/transient/c05/calcul66/README.md).

These settings are available through the Rust core and validation
launchers. No study interface profile enables them implicitly.
