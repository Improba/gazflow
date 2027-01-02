# Adiabatic ideal-gas storage at a material interface

## Hypothesis before numerical comparison

In a cell at common pressure p, ideal parcels occupy volumes mⱼ Rⱼ Tⱼ / p.
At fixed parcel inventory the **storage** coefficient therefore equals
χ = Σ mⱼ Rⱼ Tⱼ / Σ mⱼ. For a common constant cp and equal elevation
the caloric temperature is the mass mean of T and the mixture specific
gas constant R̄ is the mass mean of R. Their product omits a covariance.
The [104 observations](../front104/README.md) identify this pressure
defect in a single cell, on a finer pipe mesh and on two other networks.

Test a separate fixed-step implicit Euler calculation with the reference
temperature for storage set to Tᵥ = χ / R̄. Keep the physical enthalpy,
composition, friction and advection unchanged. Recompute the moment
from the actual overlap on the predicted cell mass interval and include
it in the corrected stage replay. Retain the solver's distribution of
compression work, equal work per unit mass in a cell. In an adiabatic
uniform-pressure increment this gives

    cp dTⱼ = (V/M) dp = (χ/p) dp
    dχ/dp = R̄ χ / (cp p)
    dρ/dp = (1 − R̄/cp) / χ.

Thus the existing relaxed pressure response can use Tᵥ and R̄. The
storage sound speed follows this derivative. This only tests the
closure of the advected moment. It does not allocate the individual
physical volumes to compression work or predict a diffusion rate.

## Tests and decision

Repeat all [72 pipe runs](../front104/protocol.md) and
[four network runs](../front104/transfer.md) using the same inputs,
fixed grids, Correct replay and independent references. Compare against
the archived [results](../front104/results.json) with no refitting.
Keep the original 1 kPa final and peak screens, component and energy
ledgers, inverse Courant checks, and record failures. Require all
previously passing pressure screens to remain passed. Predict a strict
reduction of both final absolute D and E on all three one-cell blends
at 64 steps, also on the fork and diamond at both resolutions. Check
the finest single-pipe runs for local Dᵢ as well. Report any increases
and near-cancellations even when within budget. A decrease is not a
general error bound. Check that the homogeneous limit matches the
ordinary solve and that the method can resume without changing closure.

The decision concerns a 10 mbar margin in mean pressure over 10 s.
These are constructed tests on horizontal pipes. Physical validation
of pressure work and real-gas mixing remains necessary. The option
cannot become a default on this evidence.
