# D5. Differentiate element laws

## Context

A Jacobian written separately from the law can omit the derivative of an active term.

## Decision

Each element operates on a generic scalar. First- and second-order dual numbers propagate local derivatives.

## Consequences

L1 checks analytical gradients and Hessians. L4 and L5 then add tests for their laws.
