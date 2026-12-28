# D6. Adopt GERG-2008

## Context

The legacy engine switches equations of state based on hydrogen content, producing discontinuous or hard-to-reproduce results.

## Decision

GERG-2008 is the default. Ideal and pseudocritical models remain explicit options for analytical cases and comparisons.

## Consequences

L1 serializes the choice. L2 calculates and checks properties against an external reference.
