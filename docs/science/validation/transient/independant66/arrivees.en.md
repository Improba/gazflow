> English translation. [Original evidence file](arrivees.md) preserved verbatim.

# Refinement windows based on wave travel times

This supplement was defined after the 204-step window test failed and before the two tests below. The [protocol](protocole.en.md) criteria remain unchanged. Retain all variants. No engine trajectory is used to estimate arrival times or wave speed.

The source profile changes slope between 2 and 8 s. Analytical travel times from the source are 0, 4 and 12 s. For each probe with delay τ, reserve the interval from 2 + τ to 8 + τ, adding one coarse step on each side to cover neighboring steps. Treat the ramps and intervening plateau together. Retain Δx = 12.5 m, maximum Δt = 250 ms and local Δt = 62.5 ms.

* **Wave arrivals.** Merge overlapping intervals. The two windows run from 1.75 to 12.25 s and from 13.75 to 20.25 s, giving 288 steps in total.
* **Propagation.** Also include travel between probes. A single window runs from 1.75 to 20.25 s, giving 306 steps in total.

Check all times and all fine-grid criteria for each variant. Count steps and implicit stages to measure computational work. Run time and generalization of travel times to other storage laws are outside the scope of this check.
