# D03 · Daily flows published by GTS, independent test

**The calendar median fails on both outputs.** On common days, persistence achieves the lowest mean absolute errors. No model is evaluated on the full test set, despite 366 confirmed values for each output. This test focuses on D03 forecasting and remains distinct from D02 sensor estimation.

## Result reserved, year 2024

| GTS output | Common days out of 366 | Persistence MAE | MAE from previous week | Median MAE | Median coverage | Median half-width |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Hilvarenbeek | 259 (70.8 %) | 17.30 GWh/j | 18.59 GWh/j | 22.60 GWh/j | 96.1 % | 77.16 GWh/j |
| Zevenaar | 233 (63.7 %) | 20.70 GWh/j | 23.58 GWh/j | 30.40 GWh/j | 93.6 % | 103.23 GWh/j |

The [protocol](protocole.en.md) required at least 330 common days, an MAE below the two reference values, and a coverage of at least 90% per output. The median satisfies only the global coverage. At Zevenaar, it covers one of the twelve paired points, with a bias of −119.52 GWh/day on these days. No paired point exceeds the calibration threshold at Hilvarenbeek. The [complete result](resultats.json) presents signed errors, weekends, and the number of available days for each method. The 23 h and 25 h days have been retained at both locations.

The observed delay between the end of the slot and the retained availability reaches a median of 75.9 h at Hilvarenbeek and 98.2 h at Zevenaar. The field `lastUpdateDateTime` describes the publication of line content. Previous versions and first publication times remain unknown. Some revisions are dated well after the end of the slots. The reader renders them unavailable until their timestamp is known. Equivalence with the original operational availability remains open. The results pertain to published transported energy and common days, with targets and inputs from the same series at distinct dates. They neither establish accuracy over the entire period nor establish a relationship with H₂-SimNet sensors and controls. [ENTSOG Export Fields, §7.4.6.1](https://transparency.entsog.eu/pdf/TRA158_TP%20Data%20Publication%20Format_%20FINAL.pdf#page=121) · [JRC Scientific Documentation](https://publications.jrc.ec.europa.eu/repository/bitstream/JRC134242/JRC134242_01.pdf#page=32)

## Origin and replay

Provider Gasunie Transport Services, [ENTSOG TP 20-12-2026](https://transparency.entsog.eu/) · [Usage Conditions, art. 5](https://transparency.entsog.eu/pdf/TRA0394_20161115_ENTSOG_TP_Privacy_TC_of_Use_Rev_3.pdf#page=4). The two public JSON exports are stored locally. The platform conditions allow downloading and use with attribution. This proof contains derived calculations. Subsequent downloaded responses may evolve.

The [seal](scelle.json) contains thresholds calculated over 350 common calibration days, fingerprints of calibration data, protocol, and reader. The [pre-opening fingerprints](avant-ouverture.sha256) are timestamped in [the local UTC file](avant-ouverture.utc). A download test followed this check. Two narrow queries were sufficient for the calculation. [Calibration Export, December 2022 and 2023](https://transparency.entsog.eu/api/v1/operationaldatas.json?pointDirection=NL-TSO-0001ITP-00038exit%2CNL-TSO-0001ITP-00259exit&indicator=Physical%20Flow&from=2022-12-01&to=2023-12-31&periodType=day&timezone=UTC&limit=1500) · [Reserved Export, 2024](https://transparency.entsog.eu/api/v1/operationaldatas.json?pointDirection=NL-TSO-0001ITP-00038exit%2CNL-TSO-0001ITP-00259exit&indicator=Physical%20Flow&from=2024-01-01&to=2024-12-31&periodType=day&timezone=UTC&limit=1500)

With Python 3.10+ and the local IANA time zone database, from this directory, keep the names `calibration.raw.json` and `test.raw.json` for exports. The `1` code is expected to be in place. The `2` code indicates a reader rejection, for example an incompatible seal.

```sh
sha256sum -c avant-ouverture.sha256
python3 -B -m unittest -v
python3 -B forecast.py calibrer calibration.raw.json > scelle-rejoue.json
cmp scelle.json scelle-rejoue.json
python3 -B forecast.py noter calibration.raw.json scelle.json test.raw.json > resultats-rejoues.json
cmp resultats.json resultats-rejoues.json
```
