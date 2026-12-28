> English translation. [Original evidence file](protocole.md) preserved verbatim.

# R12 · Independent forecast of two daily flows

This protocol applies D03 to a separate operator publication distinct from ODRÉ. The target variable is `Physical Flow`, in kWh/day, published by Gasunie Transport Services (GTS) via ENTSOG. Two outputs are fixed prior to test consultation: Hilvarenbeek (`ITP-00038`) and Zevenaar (`ITP-00259`), `NL-TSO-0001`, direction `exit`. Both points appear together in the official ENTSOG request example. The direction is set here identically for both. [Official ENTSOG Example](https://www.entsog.eu/sites/default/files/2019-12/Cheat%20sheet.pdf#page=1) · [API v3.0 Manual](https://transparency.entsog.eu/api/archiveDirectories/8/api-manual/ENTSOG_TP_API_UserManual_v3.0.pdf)

## Dates and inputs

- Startup of the 1er at 31 December 2022. Calibration of the 1er from January to 31 December 2023. Test of the 1er from January to 31 December 2024 inclusive, on 366 expected dates by point.
- Emission at the beginning of each daily gas period, at 06 h local time (`Europe/Amsterdam`). The target is the value published for the entire day. Dates remain civil local dates, with absolute timestamp validation and preservation of 23 h and 25 h days. [Daily gas period, ACER](https://acer.europa.eu/gas/network-codes/balancing/gas-day)
- Only the lines `Confirmed`, numerical, non-negative and finite, in `kWh/d`, are considered. Lines with no value or explicitly not applicable are unavailable. The operator identity, node, direction, indicator, step, and archive status are controlled, as well as uniqueness per node and date and local time bounds. No make-up or correction. Missing dates remain in the denominator of availability.
- A past value becomes visible at the earliest at `max(periodTo, lastUpdateDateTime)`. Equality with the emission is accepted. A value from a test date can only enter a subsequent forecast after this delay. The current export does not retain replaced versions and does not prove the instant of first publication. Reconstruction is conditional on interpreting the latest timestamp as availability of the current version. A pressure, temperature, control, or weather realization does not enter the calculation.

## Models and criteria set

- **Persistence**. The last value visible in the 14 days preceding the current day.
- **Last week**. Local day value from day J−7. Not available if this value is missing at emission.
- **Calendar median**. Median of the visible values from days J−7, J−14, J−21, and J−28, with at least two values. Parameters are fixed and all three models are evaluated on the same dates.
- On calibration, per point, a fixed half-width is computed for each method using absolute errors from common dates. For n sorted residuals, take rank `ceil(0,90 × (n + 1))`. Fewer than 30 common days leads to rejection. The interval is closed and truncated to zero at the lower end. The peak threshold is the 90th empirical percentile (`ceil(0,90 × n)`) of all receivable targets from calibration at the point.
- On the test, require separately for each point at least 90% of common days among the 366 expected, a median MAE strictly below the two references and an interval coverage of at least 90% for the median. The MAE threshold allows for a simple reference as soon as it is met or equal. The two 90% thresholds set experiential criteria, without operational scope. A failure is retained.
- For each method, publish the number of days available before pairing, and on the same paired days per point, the MAE, signed bias of forecast minus measurement, half-width, and coverage. Repeat these statistics on peak days defined by calibration and on Saturdays and Sundays, without additional thresholds. Publish the number of dates without targets and the delays of last update. Scores are not aggregated across points.

Preliminary versions, metrology, H₂-SimNet commands, and local pressures remain outside this scope. Results describe the declared energy flow forecast to interconnections, not the downstream demand or hydraulic operation. [Definition of variables and pairing limits, JRC](https://publications.jrc.ec.europa.eu/repository/bitstream/JRC134242/JRC134242_01.pdf#page=32)
