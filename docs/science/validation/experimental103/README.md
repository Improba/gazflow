# Would a simulated pressure drop trigger the same alert as the laboratory trace?

**At nominal readings the ideal CLI disagrees with 25 of 128 decisions
and the steel benchmark with two.** The steel benchmark has fewer
disagreements in all 15 scenarios, as predicted. Yet 8 of its 14
comparable nominal alerts differ by more than one sample in time.

## Experiment and decision

[Protocol frozen before scoring](protocol.md) · [Calculation](check.py) · [Ranks and scores](results.json)

Munkejord et al., SINTEF, [test 11](https://doi.org/10.5281/zenodo.3928227),
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The
[existing extraction](../transient/e06/tube49/mesures/protocole.en.md)
subtracts each local pressure from its pre-opening baseline using medians
before opening and within ±100 µs of each sample time. We reuse 816
pressure drops from 16 taps on a 61.654 m tube of 40.8 mm internal diameter,
initially filled with nitrogen at 51.3 bar and 10 °C. Drops in this window
range from 3.69 to 41.55 bar at nominal timing.

Both calculations assume instantaneous opening against 1 bar absolute.
The [GazFlow CLI](../transient/e06/tube49/README.md) represents the
tube as one half of a symmetric cut with ideal nitrogen and no friction
or heat exchange. The separate [Euler benchmark](../transient/e06/tube49/paroi/README.md)
uses real nitrogen, friction and heat exchange with steel. We rerun
the CLI and read archived drops from the benchmark. We check the mean
absolute pressure error for each channel in both against the earlier
reports. These calculations differ in several physical and numerical
assumptions, so the comparison cannot isolate a single wall effect.

At each tap we ask whether the drop reaches each of eight levels from
5 to 40 bar in 5 bar steps for three consecutive samples. The third
sample latches the alert. Ranks 70 to 120 cover 181.18 to 310.60 ms
at intervals of 2.5883 ms. Persistence spans 5.1766 ms between readings,
with no guarantee about pressure in between. The detector starts empty.
This is a hypothetical decision on a sampled trace. No plant settings,
operating margins or actual trip records are available.

## Nominal alerts

| Calculation | Both alert | Neither | Predicted only | Observed only | Earliest rank in either of two alerts |
|---|---:|---:|---:|---:|---:|
| Ideal CLI | 88 | 15 | 23 | 2 | 83 |
| Euler with steel | 90 | 36 | 2 | 0 | 76 |

The last column counts a subset of common alerts. Their history before
the window is unknown. We exclude these from timing along with any
missing alerts. The two timing subsets therefore differ. A negative
discrepancy means the calculation triggers earlier.

| Calculation | Timed pairs | Mean absolute error (ms) | Signed range (ms) | Beyond one sample |
|---|---:|---:|---:|---:|
| Ideal CLI | 5 | 33.13 | −103.53 to +5.18 | 4 |
| Euler with steel | 14 | 9.06 | −10.35 to +64.71 | 8 |

## Sensitivity to measurement errors

The [metrology review](../transient/e06/azote/README.md) reports
60 kPa (0.6 bar) pressure uncertainty. A common constant offset cancels
in the subtraction. Opposite errors of this size on baseline and
reading would change a drop by 1.2 bar. We shift each trace by
−1, 0 or +1 ms and add a common drop offset of 0, ±0.6 or ±1.2 bar.
The scenarios explore sensitivities. They supply neither a confidence
interval nor a bound on the time of a physical crossing.

For each row, combine all clock shifts and all tested pressure
offsets up to the stated amplitude. An ambiguous pair produces an
alert in some scenarios and none in others. Count a decision conflict
only when the prediction disagrees with **every** scenario. Count a
timing conflict only when the predicted time is more than one sample
outside the observed range, all scenarios give alerts and all ranks
including the prediction exceed 72.

| Amplitude (bar) | Always alert | Never alert | Ambiguous | Decision conflicts, ideal / steel | Timing conflicts, ideal | Timing conflicts, steel |
|---|---:|---:|---:|---:|---:|---:|
| 0 | 90 | 38 | 0 | 25 / 2 | 3 of 5 | 8 of 14 |
| 0.6 | 88 | 33 | 7 | 22 / 0 | 2 of 4 | 0 of 9 |
| 1.2 | 87 | 32 | 9 | 20 / 0 | 2 of 3 | 0 of 7 |

A wider envelope reduces the number of comparable timings. Zero
remaining conflicts for the steel benchmark at ±0.6 bar cannot
establish accuracy. Changing all drops by +0.6 bar creates three
observed alerts absent from that benchmark. Applying −0.6 bar leaves
four predicted alerts absent from the observations.

## What changed at the sensors?

* **PT215 and PT216 at 20 bar.** The steel calculation latches at
  302.83 ms at both taps. At PT215 the last three nominal measured drops
  are 19.831, 19.987 and 20.133 bar. At PT216 they are 19.854, 19.9994
  and 20.144 bar. Only the last reading clears the level in each case.
  The digits explain the comparison in the code and exceed the physical
  precision. Adding 0.6 bar to the measured drops at nominal dates
  produces alerts at ranks 117 and 118. The record ends too soon to
  infer that the physical drop would never persist.
* **PT202 at 40 bar.** This tap is 0.18 m from the opening. Its measured
  drop varies from 39.89 to 41.13 bar. At the observed alert, 204.48 ms,
  the measured drop is 40.112 bar and the steel calculation gives
  39.389 bar. The latter triggers at 269.18 ms, 64.71 ms late. A modest
  pressure discrepancy can therefore move the sampled decision by
  half the comparison window. Subtracting 0.6 bar from the observations
  moves the measured trigger from rank 79 to 103 at nominal dates.
  Subtracting 1.2 bar removes it entirely.

## Engineering scope

For a delayed decision, inspect the pressure margin over all required
samples and how long the trace stays near the level. Near the end of a
record, acquire enough subsequent samples to check persistence. The
readings and thresholds here are correlated, and this one test has
been used before. It provides no independent transfer test or validation
of actual controls, rupture response, discharge rates, or operation of
a gas network. The detector is post-processing only. No production
threshold, solver or runtime path changes.

## Replay

From the repository root with the prepared backend Docker image and
[CPU budget](../../../testing/cpu-budget.md), using Python 3.10+ and
its standard library. The offline tests independently check each
steel and measurement rank using sliding minima. The full command
recalculates the ideal pressure series and compares all results.

```sh
p=docs/science/validation/experimental103
python3 -B -m unittest discover -s "$p" -v
python3 -B scripts/cpu/budget.py --threads 1 -- sh -ec '
  cargo build --locked -p gazflow-server --bin gazflow-back
  d=/app/docs/science/validation/experimental103
  python3 -B "$d/check.py" target/debug/gazflow-back > /tmp/experimental103.json
  cmp "$d/results.json" /tmp/experimental103.json
'
```

In `results.json`, each `observed` array follows the
`scenarios` order, nominal first. Each integer is a rank, multiplied
by `step_ms` to obtain time in ms. A null rank means no alert in the
window. Add `offset_bar` to measured drops sampled at the indicated
`shift_us` relative to the nominal date. The time used for scoring
remains the nominal grid time.
