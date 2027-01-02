# Transfer protocol after the single-pipe study

The measured pipe mean improved with spatial resolution on the original
geometry. Local pressure defects at the material interface remained large.
Check this distinction on two additional horizontal circuits. Use the
same methane to 10 mol % hydrogen reversal at 285 K, no heat exchange,
the same EOS and 64 equal Euler steps with Correct. Start with methane
at 300 K, a fixed 3 MPa source and steady withdrawals. Close the source
and reverse every withdrawal for 10 s. Flow rates are imposed in kg/s.

* A fork has a 60 m, 0.6 m trunk and two arms of 80 m by 0.5 m and
  40 m by 0.4 m. Withdraw 3 and 1 kg/s respectively. Both arms admit
  gas on reversal.
* A diamond connects the source and a single 4 kg/s withdrawal by
  paths of 40 + 60 m at 0.5 m and 80 + 40 m at 0.4 m. The flow split
  is part of the solution. A material interface can enter each path.

Compare a single box per pipe with a common cap of 2.5 m. No changes
to time stepping or nonlinear criteria. Use volume-weighted pressure
and total geometric volume in the [same slow-fill reference](protocol.md)
initialized from each steady state. Check total mass, hydrogen and
methane moles, and hydraulic energy after each step at the 101 relative
tolerance. Cross-check each pipe's integrated defect within 1e-5 Pa.
Report refusals. For transfer require the absolute final network mean
defect D and segregated reference gap E to decrease on both circuits.
Report the final and peak 1 kPa screens separately. Do not extrapolate
the 1 kPa decision scale to a bound on local defects or pressure in
operating networks. No pressure correction is proposed.
