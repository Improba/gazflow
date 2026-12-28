# Comparing GazFlow with SIMONE

[Documentation](README.md) · [Performance](performance.md) · [Validation matrix](science/validation/README.md)

## What has been compared?

The [three-pipe study](science/validation/transient/osiadacz_triangle/simone.md) compares GazFlow with values read from published SIMONE plots. The maximum differences are 0.0583 bar for the two pressure traces and 0.787 Sm³/s for source flow. GazFlow gives a lower inventory at every sampled time, with a maximum difference of 1.13% relative to the plot reading.

The reference comes from digitized curves. The study had no access to a SIMONE installation, raw solver output or comparable runtime measurements. It cannot establish a speed ranking or equivalence on an operating network.

## How much of the workflow is covered?

As of 22 December 2026, the [register of 23 use cases](plans/plan-implementation-simone.md#register-of-23-use-cases) lists
**22 reproducible workflows across 23 use cases**. A workflow may cover
only a benchmark and end in rejection. R21 remains open for accidents
on branched networks. All 54 work packages have an initial implementation,
six of them partial. This count measures coverage of the reference cases.
**None of the four use case families has passed the acceptance tests for replacing SIMONE.**
For example, the model detects a valve closure, but downstream pressure
can become insufficient.

| Use case family | Workflows with a reproducible reference case | Example limitation |
|---|---:|---|
| F1 · Study transport over 24 h | 6 of 6 | [Insufficient downstream pressure after closure](science/validation/transient/r03-web/reproduction.md) |
| F2 · Plan and size the network | 5 of 5 | [Ranking sensitive to tariff, fictional prices](science/validation/planning/report55/README.md) |
| F3 · Monitor and forecast | 4 of 4 | [12 of 70 losses without an alarm](testing/surveillance47/README.md) |
| F4 · Study specific phenomena | 7 of 8 | [Rupture on a branched network outside scope](science/validation/transient/e06/README.md) |

The [work plan using public data](plans/parite-donnees-publiques.md) links the 23 use cases to their
evidence and outstanding checks. [Additional tests](plans/essais-reprise.md) revisit the
[six engineering decisions](plans/six-chantiers.md) with new failures, controls and measurements.

## How to assess a proposed use

1. Find the task in the [use case register](plans/plan-implementation-simone.md#register-of-23-use-cases) and check which inputs and outputs the reference case covers.
2. Review [the evidence and its limits](science/validation/README.md#types-of-evidence-and-scope-of-acceptance-tests). Distinguish an analytical check, agreement with another solver and comparison with measurements.
3. Compare the intended network, controls and time resolution with the tested configuration. Record missing observations and failed checks alongside successful runs.
