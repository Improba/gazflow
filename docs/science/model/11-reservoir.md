# Ideal storage in a fixed-volume vessel

To test a delay in suction reduction, see the [bench with pipe and regulation](../validation/transient/regulation49/README.md). The delayed measurement controls the valve. Suction follows its own schedule. Reaching the minimum mass between two reading instants is sufficient to interrupt delivery on this bench.

The [independent reservoir model](../../../back/crates/gazflow-core/src/reservoir.rs) links an absolute pressure to a positive mass. In a rigid enclosure containing an ideal gas at constant uniform temperature, `p = m R T / V`. Usability is limited to the mass range provided by the user. The model assumes that the heat exchange required to maintain T is possible at all times.

Input and output demands, in kg/s and non-negative, remain constant during a phase. The capacities of both ports are linearly interpolated as a function of the inventory. Allowed flows are the minimum of demands and capacities. On each segment of the envelope, intersections with demand are inserted so that the two allowed flows are linear in mass.

On such a segment, `dm/dt = q_entrée − q_sortie = v₀ + b(m−m₀)`. For a duration Δt, the mass increment equals `v₀ Δt` if b is zero and `v₀ expm1(b Δt) / b` otherwise. Both raw transfers are integrated from the average mass over the segment. When the net flow vanishes before the next time step, the solution approaches equilibrium without crossing it. At the lower limit, the maximum suction is limited to the inlet allowed flow. At the upper limit, injection is limited to the allowed suction. A subsequent phase may reverse the motion.

At each time step, the solver checks that the difference between the two transferred masses describes the inventory variation. For very large simultaneous flows, rounding errors in the transfers may render this difference unexploitable. Beyond 64 times the machine epsilon multiplied by the maximum inventory at both ends and by the number of rupture points incremented by one, the solver signals a numerical error. This guard applies to double-precision representation.

The [analytical references and qualification limits](../validation/transient/b07-reservoir.md) distinguish the first contact with a constraint from the first delivery failure. The interval around the contact represents the restitution resolution. It neither covers capacity uncertainties nor model errors. This calculation does not account for pore volumes, actual expansion, stratification, thermal behavior of an isolated enclosure, or network feedback.

## Separate coupling benchmark

The [R05 benchmark](../validation/transient/r05/README.md) connects this reservoir to a steady-state resistance with no volume. The inventory pressure controls the suction flow rate when the downstream pressure is imposed. This example remains outside the general transient calculation and the autonomous HTTP route.

The [pipe with accumulation benchmark](../validation/transient/r05/pipe/README.md) adds the conservation of distributed inventory. The suction flow rate to the reservoir is determined by equating the integrated transfer from B07 to the upstream integrated flow of the common-pressure pipe. The flow delivered downstream may differ. The benchmark checks an affine solution and an acoustic mode up to the reservoir's first contact, outside API.
