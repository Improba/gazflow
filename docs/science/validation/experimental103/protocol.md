# Test 11, decisions during a rapid pressure drop

Frozen before scoring. The [laboratory pressures](../transient/e06/tube49/mesures/README.md)
and [simulated pressures](../transient/e06/tube49/paroi/README.md) have
already been studied. No blind data, calibration or solver changes.
This retrospective test asks whether the previously reported pressure
errors change the first decision of a sampled detector.

## Inputs

* Use all 16 SINTEF nitrogen channels PT201 to PT216 and all 51 dates,
  ranks 70 through 120 of the original ideal return calculation. Preserve
  local baseline subtraction and medians over ±100 µs. Use bar for
  pressure drops and milliseconds for time.
* Run the GazFlow isolated tube CLI on the existing ideal case with
  reflection, using its original positions, pressure and time grid.
  Separately use the archived HEOS solution with friction, 2,048 cells
  and 32 steel layers. Verify the input hashes and nominal per-channel
  pressure scores against both published records. Preserve failures and
  missing comparisons.
* No interpolation or alignment. Read each record at nominal time and
  at its two existing shifts (−1 and +1 ms at fixed calculation dates).
  Never choose a different shift to improve a prediction.

## Decision and diagnostics

Start with an empty counter at rank 70. At each channel test every
multiple of 5 bar from 5 through 40 bar inclusive, about 10% increments
of the 51.3 bar initial pressure covering the reported excursion. Latch
at the third consecutive sample with drop ≥ threshold. Any sample below
threshold resets the count before latching. Three samples reject isolated
spikes and span two output intervals. This is a hypothetical detector,
not the rig's controls or a proposed trip setting.

For each model count both triggered, neither, only predicted and only
observed by the last sample among all 128 channel and threshold pairs.
For common triggers separate pairs where either series triggers at the
earliest possible rank 72 (pre-window history unknown). On the remaining
pairs report the mean absolute and signed extreme timing discrepancies
(prediction minus observation), and how many differ by more than one
sample. A missed trigger has no assigned time. No inference about
continuous crossing times or actual onset before the window.

Repeat the comparison with the full set of clock shifts and additive
perturbations of the measured drops of 0, ±0.6 and ±1.2 bar. The
[metrology review](../transient/e06/azote/README.md) cites 60 kPa
per pressure. Twice this amplitude explores opposed errors in baseline
and current pressure. A constant common bias cancels in a drop. These
are sensitivity scenarios, not a probability model or guaranteed bounds.

For clock variation alone and with each increasing pressure amplitude,
record the earliest and latest observed trigger rank, ordering absence
after all samples. Classify occurrence as certain, absent or ambiguous
within the tested scenarios. Count predictions that contradict every
scenario on occurrence. For a predicted trigger with all scenarios
triggered, count timing discrepancies exceeding one sample outside
the observed envelope, excluding any earliest-rank trigger as above.
The envelope is descriptive and may span unobserved ranks. Preserve
the individual ranks, including absences, for audit.

## Prediction and interpretation

Expect fewer occurrence disagreements for the steel benchmark than
the ideal CLI at nominal conditions because of the reported ideal
overprediction after reflection. Test this strictly on counts. Report
whether the ordering persists for each of the 15 common perturbations.
A tie does not support a strict advantage. One output step is a
resolution diagnostic, never an operational tolerance. No safety,
rupture, thermal, network or independent transfer qualification follows.
