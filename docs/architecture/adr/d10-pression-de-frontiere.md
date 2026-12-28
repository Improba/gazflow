# D10. Declare boundary pressure

## Context

Prescribing flow alone does not always determine the absolute pressure level.

## Decision

Simulation requires a declared pressure condition. NoVa retains the bounds and can search for the pressure level.

## Consequences

Input validation in L3 and L4 must name the underdetermined component.
