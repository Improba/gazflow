# Does a change of friction law matter at the scale of the Superpipe pressure discrepancies?

## Evidence and scope

Use the 26 original [Princeton Gas Dynamics Lab Superpipe files](https://swh.princeton.edu/~gasdyn/#superpipe_data)
listed in [the manifest](files.sha256). These are steady, fully developed
air flows in a nominally smooth pipe. Compare the measured streamwise
pressure loss per metre with a local prediction from GazFlow's friction
closure. Each profile is one operating point. There is no transient clock,
independent actuator sequence or outlet pressure history.

[Zagarola & Smits (1998)](https://collaborate.princeton.edu/en/publications/mean-flow-scaling-of-turbulent-pipe-flow/)
describe the pressure-drop and velocity measurements. The lab labels the
online profiles uncorrected and flags a subsequent static-pressure study.
Use the published header means unchanged. Their precise reduction history
is unclear. Bulk speed is a reduced measurement, not an independent flow
meter reading. Velocity and pressure measurements may share errors.
The headers include the answers. Files were inspected for suitability
before scoring. This is a fixed comparison with no calibration or claim
of blinding. No redistribution licence was found on the lab page.
Keep the source and both extracted tables outside GazFlow.

## Frozen calculation

Run [the offline extraction](prepare.py). Check these SHA-256 fingerprints
on the manifest and on the two generated ASCII files with LF line endings.

| File | SHA-256 |
|---|---|
| files.sha256 | `861a14b50b31c11c999fcc5eee32da49370fe4193a620aebaa4b51719f177990` |
| inputs.txt | `e6796ac4de5a9b107d066146b225c8d74c8f91efb3d51307819af9c99035d3d3` |
| observations.txt | `958a7ec2482570747a56073fab6c6c0c3748bef7f219dc8bbf10b5e6711b1489` |

1. Keep profile order by increasing published Reynolds number. Send only
   diameter D, mean speed U, density ρ and dynamic viscosity μ in SI units
   to the calculation. Use the tabulated Reynolds number as an identifier
   and consistency check only. Require ρUD/μ within 0.03% of it, allowing
   for rounding of five quantities to five significant digits. Reject
   missing, nonpositive, nonfinite or unordered inputs. Reserve the negative
   of the signed pressure gradient as the positive observed loss G in Pa/m.
   Never use the published friction factor, friction velocity or wall units
   for prediction.
2. With speed v equal to U and separately 0.99U and 1.01U, form
   m = ρvπD²/4. Use the core `darcy_mass_weight` for smooth Colebrook-White
   and Hofer with roughness fixed at zero. Divide by m to recover Darcy λ.
   Predict H = λρv²/(2D) in Pa/m. Hold ρ, μ and D fixed. No EOS, viscosity
   correlation, wall roughness fit, efficiency adjustment, acceleration
   term or network solver enters this diagnostic. Cross-check all 156
   predictions against independent scalar formulas (bisection for
   Colebrook) to 10⁻¹¹ relative, a numerical consistency check allowing
   ample room for rounding in double precision.
3. [McKeon, Zagarola & Smits (2005), section 2](https://authors.library.caltech.edu/records/yn6nj-pkr96)
   report significant static-pressure corrections above Re = 3 million
   and a friction factor change reaching 1.6% relative to the earlier
   analysis. At fixed gradient this corresponds to roughly 0.8% in U by
   the inverse-square scaling of λ. Use ±1% in U as a rounded sensitivity
   test, without applying a correction or assigning statistical coverage.
   Separate profiles at published Re ≤ 3 million and Re > 3 million.
   The higher group can also be sensitive to residual surface roughness.
4. For each law and group report nominal signed bias and largest absolute
   error H − G in Pa/m, mean and maximum absolute percentage error relative
   to G, and counts where both perturbed predictions remain above G or
   both below G. At each nominal point compare the absolute difference
   between laws against the absolute Colebrook discrepancy. Expect that
   switching formulas changes the gradient by less than this discrepancy
   on a majority of profiles in **each** group. Test strictly more than
   half, with ties counting against the prediction. This descriptive
   comparison answers whether the formula spread is generally large
   enough to account for the discrepancy. It sets no operating tolerance.
   No gradient uncertainty specific to these files has been established.
   Report failures unchanged.
