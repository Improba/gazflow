# D14. Measure performance on proposed branches

## Context

The size of the target cases requires measuring factorization and physical evaluation costs.

## Decision

Compare Criterion benchmarks on the PR base and proposed changes on the same machine. A median increase of more than 20% fails the check.

## Consequences

L1 starts with the saddle-point system. Subsequent work packages add benchmarks for their calculations and application targets.
