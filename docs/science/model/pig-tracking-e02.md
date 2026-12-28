# E02 · Kinematic tracking of a pig

[Rust Study](../../../back/crates/gazflow-study/src/pig_tracking.rs) · [Acceptance Test R17 and public data](../../testing/pig-tracking-e02.md)

This offline calculation describes a material point on the physical pipes of a validated `Network`. The pig speed is provided as input. The geometry, identity, and endpoints of components are read from the network. The study modifies no hydraulic state. It does not compute thrust, slip, pressure drop, or mechanical stop. A zero velocity represents a prescribed pause. A reversal of gas flow alone does not imply a reversal of the pig.

## Quantities and equations

Time origin is launch. Each step provides a deadline `until_s` in seconds and a signed velocity `speed_m_s` in m/s, constant from the previous deadline. Dates strictly increase. The first movement goes from the launch node toward the interior of the selected pipe. A positive velocity continues along its initial direction. A sign change between two non-zero velocities reverses the physical direction on the current pipe, even after a pause.

For a pipe of length $L$ in meters, $x$ is the abscissa from end `from`. Let $d=+1$ go toward `to` and $d=-1$ go toward `from`. For a prescribed non-zero velocity $v$, the time until the next node is

$$ \tau = \begin{cases} (L-x)/|v| & d=+1,\\ x/|v| & d=-1. \end{cases} $$

The calculation advances by $h=\min(\tau,t_{\mathrm{fin}}-t)$, with $x'=x+d|v|h$ and $D'=D+|v|h$. The accumulated distance $D$ includes returns. At node passage, the calculation sets the abscissa to 0 or $L$ and accumulates the remaining distance. Unused time from the step is carried over to the next pipe. Null steps preserve $x$ and $D$. A progression not representable in double precision is rejected.

The trace preserves the start, node passages, step ends, and the last known point. At a node, the position carries the identifier of the incoming pipe. The next pipe receives its abscissa according to its declared orientation, independently of the previous component's orientation. Arrival at the requested reception terminates the calculation, even mid-step.

## Decisions and observability

- The launch node and launch pipe are provided. The reception node must be distinct. Its name selects no path.
- Transition to the next component is examined only if movement continues beyond the node. An exact stop at a node followed by a reversal allows restarting in the incoming pipe.
- If only one component remains after excluding the incoming pipe, the calculation follows it only if it is a physical pipe. All other components, including a short connection or a valve, terminate the tracking with `unsupported`. An end without successor gives `dead_end`.
- If multiple devices are possible, tracking requires an observation specifying the node, the inlet pipe, and the outlet pipe at the exact moment of departure. The two pipes must be distinct and incident to the node. Without this information, `ambiguous` returns the candidates in order of identifier, including equipment whose crossing would be out of domain.
- Timestamps are compared to calculated values in seconds, without interpolation, instrumental tolerance, or clock offset. Observations are strictly ordered and fall within the time horizon. A delayed, future, or reversed observation does not resolve ambiguity. A return to the same junction requires a new reference case. `used_observations` records the routing indices, starting from zero. Other observations do not validate the trajectory.
- Tracking stops with `cycle` before a new traversal of the same pipe in the same direction without inversion. The calculation assumes no number of loops. `horizon` means that velocity is no longer provided. Only `received` identifies a kinematic arrival at reception.

The list of adjacent devices does not consider valve positions, diameter constraints, or curvature radii. Uniqueness of a path in the graph does not guarantee traversability. To compare with an observed operation, at least a calibrated arc length, synchronized passage sensors, independent velocity, and proof of route are required. Real-world measurements that are noisy or delayed require a separate uncertainty model.
