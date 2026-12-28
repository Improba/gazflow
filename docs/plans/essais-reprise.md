# Which decisions still hold after a failure or a setpoint change?

As of 22 December 2026, GazFlow has **22 reproducible workflows across 23 use cases**.
These tests can be repeated on their reference cases, including rejections.
Some remain limited to a benchmark. R21, a pipe rupture in a network, remains
open. Of the 54 work packages with an initial implementation, **B13, B14,
C10, C12, D02 and E08** remain incomplete. None of the four families has
passed its acceptance test for replacing SIMONE.

[Register of 23 use cases](parite-donnees-publiques.md) · [First campaign](six-chantiers.md) · [Scientific model](../science/README.md) · [Limitations](../science/limitations.md)

[Latest reliability checks](#measurements-for-the-next-decision) · [Earlier tests](#additional-measurements)

## Evidence still needed

| Use case | Additional test on 22 December | What remains to be established |
|---|---|---|
| R05 | [Two delays over 24 s](../science/validation/transient/regulation49/README.md). With only fallback delayed by 400 ms, case A meets demand at 16 s and then reaches its minimum before 16.174 s. | Actual measurement and actuation delays, valve characteristic and network flow. |
| B14 | [Two precision settings on the 11-node network](../science/validation/transient/b14/precision50/README.md). At peak demand, pressure support alone leaves a shortfall of 26,544 Pa at both settings. | Other initial conditions and availability of speed support. |
| R08 | [Other nominations on the 4197 network](../science/validation/transient/c05/nomination50/README.md). Continuation reaches the target flows with 6, 2 and 19 limits still exceeded at startup. For 1590, adjusting source 11 and increasing precision meets the benchmark pressure and balance criteria. The last setpoint restores linepack. With [published bounds](../science/validation/transient/c05/isolement55/README.md), 1590 and 2476 pass at step ends over 24 h. | Original decisions and limits. Separate any tuning based on the results from the transfer test. |
| R11 and R13 | [Next-day replay](../science/validation/planning/replan50/README.md). Both restarts on the integrated engine reproduce the historical choices. Comparison at 150 s confirms the choices for the initial profile at all three declared tariffs. Shifting the peak changes modes and timing despite the [corrected balance](../science/validation/planning/bilan52/README.md). The ranking is rejected. Even with [common times](../science/validation/planning/regimes54/README.md), a mass defect of 103.74 µg still prevented ranking. [Carrying the defect forward](../science/validation/planning/report55/README.md) reduces it to 0.85 µg and the ranking passes on two grids. The simulated outcome with isothermal storage confirms a [decision at 6 h](../science/validation/planning/matin55/README.md) after postponing a peak, including [from an estimated state](../science/validation/planning/estime56/README.md). Recalculation with thermal relaxation on 25 December 2026 confirms it again. The midnight inventory difference between sequences accounts for at most a tenth of the decision margin. | Independent demand, gas parameters, intraday decision from an estimated state. |
| C12 | [Engine refinement](../science/validation/planning/newton50/README.md) preserves modes and fingerprints of the 24 default synthetic steps. | Transfer to other stations and measurement of overhead at identical load. |
| R15 | [Storage media loss after transfer](../testing/reprise50/README.md). All 62 actions are restored, including 38 exported separately. [Three interruptions before the marker](../testing/reprise50/interruption.md) require a new export. | Permanent loss of the primary during transfer, continuous collection and cross-site failover. |
| R21 | [Air blowdown](../science/validation/transient/e06/branches50/README.md). All nine small-orifice crossings occur too early at 0.80 and [too late at 0.62](../science/validation/transient/e06/branches51/README.md). With the [flow-dependent law](../science/validation/transient/e06/branches53/README.md), all 24 occur too late. | Discharge from both sides of the break, recorded opening and simultaneous measurements at tees. |
| R23 | [Methane and CO₂ mixtures](../science/validation/hydrates-e08/melanges50/README.md). Using measured pure-gas pressures, the simplified model overestimates pressure for 29 of 29 mixtures on a single isotherm. | Validation with other compositions and an actual dew point. |

## Decisions on 22 December

| Question | Conclusion |
|---|---|
| Is storage sufficient after fallback? | [Two synthetic 16 s cases](../science/validation/transient/regulation47/README.md) maintain service after demand reduction. The second opening still occurs too late on the grid. |
| Can flows be used without meter registers? | Across [35 scenarios](../testing/surveillance47/README.md), all 12 losses without alarms produce discrepancies worth investigating. A shared instrument fault produces two false discrepancies. |
| Should forecasts be corrected? | Distinguish [simulated interruptions](../testing/prevoir47.md) from a [delay known at issue time](../testing/prevoir47b.md). Recalibration from January through March 2023 meets the criteria in 11 of 28 cases. Delay-triggered correction from October through December 2023 meets them in 4 of 28. No replacement selected. |
| When does a vessel reach the target? | In the [50 L example](../science/validation/transient/e06/cuve/etude/README.md), the 20 W/K case reaches the target in 24.37 s, after both references at 19.83 and 24.17 s. |
| Can we simulate a rupture yet? | We can [prepare the layout and orifice](../science/validation/transient/e06/README.md#scientific-scope). [Reflections](../science/validation/transient/e06/retours47/README.md) remain imperfectly reproduced even at small amplitudes in air. |

## 1. How reliable is the next day's plan if overnight conditions change?

On [GasLib-582](../science/validation/planning/replan42/README.md), carrying forward the 21 h state overestimates midnight
inventory by 770 kg. Replay recovers all 72 steps in 13.55 s from an exact
backup and three simulated pressures. The last rounded measurement alone
would have sufficed here. The ramp start, control profile and setpoint grid
are known.

The first two next-day simulations take 129 and 159 s and deliver the same
mass at all 129 outlets, including 24 active outlets. Raising the setpoint
saves €37.74 at the flat rate. With a surcharge of €0.02/kg from 3 to 9 h,
holding it saves €2.81. These fictitious prices distinguish two schedules
without establishing an optimum. Estimation and both scenarios run
sequentially in 301.85 s, excluding initialization. With these initial
timings, a decision subject to the 60 s freshness rule in D08 would require
an updated state.

**After optimization.** On the [restart benchmark](../science/validation/planning/cache42/README.md), median times for
both day 2 integrations are 6.66 and 6.20 s with identical result rows.
The median time for the three sequential integrations is 15.73 s. The speedup
depends on exact repetition of pressures. Assessing decision freshness
still requires end-to-end timing including acquisition and checks.

## 2. Can monitoring resume, and can we trust the forecast?

- **Transmission.** After restart, the [local journal](../testing/surveillance42/README.md) retains 30 of 30
  messages. Redundant inventories locate three of four losses. The
  computation failure still masks the fourth. In a separate scenario, a
  shared bias still triggers two consecutive false alarms. [Open results](../quickstart.md#check-a-shift-after-an-interruption).
- **Forecasting.** The [two ODRÉ campaigns](../testing/prevoir42.md) comprise 40,992 issued forecasts.
  The first model fails the criteria for the 28 cases, with two series
  almost devoid of targets. Online selection among persistence, the previous
  day and the previous week improves mean error in 21 of 28 cases in a
  separate period. Only three pass all checks. All fourteen cases with
  missing measurements fail. Retain the simple baselines in comparisons.

## 3. How long can peak demand be sustained?

With a [finite-travel valve](../science/validation/transient/regulation42/README.md), every grid rejects both sustained peaks.
Reducing demand allows delivery of 68 and 66 kg respectively in sixteen
seconds. In the held-out test, the minimum is reached around 4.31 s if
the peak persists. The last accepted step can extend beyond the reference
time of first contact. It cannot guarantee how long service will last.

## 4. Can pressure limits be met on 4,197 nodes?

The [first allocation of supply](../science/validation/transient/c05/pilotage42/README.md) reduces the maximum linepack deficit
from 556 to 267 tonnes. It ends with 179 tonnes more than at the start.
The run takes 620 s and leaves pressures out of bounds at 178 of 386 step
ends, even with modified limits. The original 38 nodal caps and flow bound
remain incompatible with these controls.

The best trial activates source 10 and adjusts pressure at source 11.
The full day takes **409.59 s**. Pressure violations fall from 212 of
302 step ends in the reference to **zero of 325** under the study limits.
The linepack deficit reaches 170 tonnes during the day. The final difference
falls from +316,224 kg to **+2.10 kg** on an opening inventory of 34,323,546 kg.
The separate restart from 23 h predicted less than one gram. It starts with
a 300 s step versus 229.78 s in the continuous calculation. Use continuous
replay for the decision.

This additional inventory corresponds to the difference between inflows
and outflows. The internal conservation defect is 8.12 × 10⁻⁸ kg. This
distinction matters when assessing replenishment. The first check using
published totals exceeds 10⁻⁷ kg at 77 step ends, including the last.
After [correcting inventory summation](../science/validation/transient/c05/pilotage42/README.md#inventory-published), there are no violations at any
of the 325 step ends. The reconstructed final defect is +8.01 × 10⁻⁸ kg.
Inventory change remains +2.10 kg. Recorded pressures, flows and internal
balances remain identical. Corrected replay took 252.94 s in a single
measurement. No result establishes that both sources are available on site,
that the original limits are met or that pressure remains admissible between
observations.

**Mixture transport.** For [two 150 s snapshots](../science/validation/transient/c05/lu42/README.md), median transport times
fall by 16.5% and 22.8% over ten pairs. The solver retains the mixing
factorization as long as flows and supplied nodes remain unchanged. This
optimization was evaluated separately after the 409.59 s daily run. The
[full replay](../science/validation/transient/c05/pilotage42/README.md#second-measurement-of-the-day) takes 356.91 s with identical recorded outputs. Two runs on a
shared machine cannot isolate the effect of this change over the whole day.

## 5. Can we infer dew point and extend the hydrate diagnosis?

Two [additional tests](../science/validation/hydrates-e08/rosee42/README.md) on methane give calculated dew point temperatures
that are too low by 3.08 and 4.03 K. In the first case, substitution
reverses the condensation diagnosis over a simulated range of 2.74 K.
Mixture tests also show why the pure methane boundary cannot be transferred.
Retain the supplied dew point and product exclusions.

## 6. Does the expansion model also reproduce temperatures?

For nitrogen with 2,048 cells, the [mean absolute temperature discrepancy](../science/validation/transient/e06/detente/experience42/README.md)
after arrival falls from 27.90 K without heat transfer to 14.01 K with a
steel wall of finite heat capacity. A wall at prescribed temperature gives
12.31 K. These values assume instantaneous sensor response. The best
agreement in pressure therefore does not guarantee the best thermal
agreement. In a separate pulsating air experiment, computed heat transfer
is too low under the assumptions used to read the data. This comparison
does not validate wave reflections in a branched network. The engine
continues to reject rupture scenarios.

## Additional measurements

- **Forecasting during an outage.** Across [39,648 ODRÉ forecasts](../testing/prevoir45.md) in
  January and February 2022, the backup method passes 12 of 28 cases
  versus 7 for the previous fallback. It improves mean absolute error
  during interruptions in ten of fourteen comparisons, but only two of
  the fourteen cases with interruptions meet all criteria. Keep this
  variant experimental.
- **Understanding an alert.** When genuinely independent, [mass registers](../testing/surveillance45/README.md)
  eliminate sixteen minutes of false alarms in eight scenarios. They
  leave more minutes indeterminate. In the six failures targeting the
  registers, all twelve losses go undetected.
- **Interpreting a reflected wave.** Two [pneumatic benchmarks](../science/validation/transient/e06/ondes45/README.md) and an
  [engine test](../science/validation/transient/e06/ondes45/moteur/README.md) allow comparison of the response after several reflections.
  After two periods, measured excursions retain 51 to 56% of their initial
  amplitude. The finest grid with quasi-steady friction retains about 69 to
  101%. Sensors, operating regime and geometry differ from those of the
  rupture network.
- **Speeding up the daily run on 4,197 nodes.** [Ordered column traversal](../science/validation/transient/c05/colonnes45/README.md#pilot-day)
  reduces times from 252.09 to 186.34 s and from 267.78 to 153.08 s in
  two pairs. All 325 step ends are identical. The 39 original limits
  remain violated. These historical timings cover integration only.

## Measurements for the next decision

- **Review a pressure decision.** The [Tables appendix](../architecture/import-tables.md#transferring-reviewed-minimum-pressures) preserves all six
  GasLib-39 interpretations after exchanging the study file. The check confirms
  neither authorship nor the supplier's intended meaning.
- **When must vessel flow be reduced?** For [case B at 7.5 kg/s](../science/validation/transient/regulation46/README.md), the last
  time served is at least 3.269 ms after continuous contact. Fallback at
  4 s precedes this contact by at least 308.989 ms. This result assumes
  instantaneous fallback and ends before the valve affects the vessel.
- **Identify a period without a balance.** Across [35 scenarios](../testing/surveillance46/README.md), all
  700 messages arrive, including 70 after 60 s. The twelve losses missed
  during targeted failure coincide with an unavailable balance. The first
  indication of unavailability arrives 67 or 127 s after the physical start
  of the loss. The new view distinguishes these gaps from loss detection.
- **Anticipate a measurement outage.** In [March and April 2022](../testing/prevoir46.md), the
  backup method trained on simulated delays meets the criteria in only
  one of 28 cases. During data loss, coverage improves at the cost of
  often wider intervals.
- **Explain damping.** [Viscous and thermal diffusion](../science/validation/transient/e06/ondes46/README.md) gives ratios
  compatible with all four reading ranges from the oscillograms. The
  choice of cycle and inlet conditions remain uncertain. Calculations
  cover two air networks and small disturbances.
- **Test the junction.** The [eleven pressure windows](../science/validation/transient/e06/te46/README.md) cannot distinguish
  the two laws for the first jump. On return along the short arm, the
  sign distinguishes open and closed terminations.
- **Verify parallel computation.** Across [four commands](../science/validation/transient/c05/stabilite46/README.md), all 325
  observations agree apart from timing and memory. The command with a
  prepared initial state takes a median of 144.51 s with two threads and
  140.95 s with four. The maximum is 144.97 s. The two pairs comparing
  full transport show slowdowns of 8.35% and 1.06% during integration.
- **Find the dominant cost.** On the [instrumented 4,197-node run](../science/validation/transient/c05/profil46/README.md),
  transport consumes 138.18 s of 183.30 s. The 20 rejections cost 8.62 s
  including transport. Potential savings from rejections alone are limited.
