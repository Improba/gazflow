# D3. Use explicit SI units

## Context

Legacy reference flows mix several metering temperatures.

## Decision

The core uses absolute Pa, kg/s and K. Conversions name their units and volumes retain their reference conditions.

## Consequences

Interfaces handle conversions and the source gas supplies its reference density. L1 tests cover conversions and invalid inputs.
