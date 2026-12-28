# D2. Solve for pressures and flows

## Context

Computing flows by taking a square root depends on the sign of the pressure difference and behaves poorly at zero flow.

## Decision

The unknowns in the v2 system are nodal pressures and signed mass flow rates. A steady-state segment carries one flow rate and a transient pipe carries one per point.

## Consequences

Continuity becomes a linear balance in the flow rates. L4 and L6 introduce the corresponding system assemblies.
