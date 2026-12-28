# D4. Share cell equations

## Context

Two independent laws can cause a steady state to drift as early as the first transient step.

## Decision

Both regimes use the same momentum equation and device laws. The time derivative activates transient behavior.

## Consequences

L6 must recover the equilibrium produced by L4 on the same mesh.
