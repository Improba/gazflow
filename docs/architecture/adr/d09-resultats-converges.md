# D9. Separate success from diagnostics

## Context

In 0.2.x an Ok return value could contain an unfinished iteration or a partial load.

## Decision

The core returns Result<Solution, SolveError>. Constructing a Solution checks convergence norms. Errors describe the equations or objects involved.

## Consequences

Consumers can use values from a verified solution. Diagnostics remain available on failure.
