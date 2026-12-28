# R21 · Nitrogen spreadsheet audit for test 11

**The spreadsheet enables quantitative re-reading of instrumented pressures and temperatures. Three pressure cadences are sequentially present in the delivered data. R21 remains open.** [Criteria E06](../README.md)

Data from S. T. Munkejord, A. Austegard, H. Deng, M. Hammer, H. G. J. Stang, and S. W. Løvseth, SINTEF Energy Research, deposit v1 dated 31 August 2020, DOI `10.5281/zenodo.3928227`. The spreadsheet `Exp11_N2_51.3bar_10.0C.xlsx` is under CC BY 4.0 license, indicated in `Overview`. The [derived result](observations.json) preserves both fingerprints and original references. [Zenodo notice](https://zenodo.org/records/3928227) · [Test 11 spreadsheet](https://zenodo.org/records/3928227/files/Exp11_N2_51.3bar_10.0C.xlsx?download=1) · [CC BY 4.0 license](https://creativecommons.org/licenses/by/4.0/)

## Inventory and clocks

The spreadsheet indicates an initial state of 51.3 bar and 10 °C, an internal diameter of 40.8 mm, and a length at 10 °C of 61.654 m. The 52 paths total 1,468,263 measurements. Each measurement has a date on its axis. The 15 temporal columns are strictly increasing, with zero internal empty rows and zero missing sensor values on timestamped lines. Empty cells at the end of the series reflect distinct column lengths. Nominal and 10 °C positions remain associated with each internal sensor.

| Pipes | Samples per pipe | Archived time steps outside transitions |
| --- | ---: | --- |
| 16 internal pressures `tPT`, in bar | 58 197 | 8 to 11 µs until 0.348165 s, then 0.990 to 1.001 ms, then 33.338 to 33.341 ms |
| 23 fluid temperatures `tTT`, in °C | 18 287 | 0.998 to 1.001 ms until 7.697103 s, then 33.998 to 34.001 ms |
| 11 wall temperatures, in °C | 8 763 | 11.110 to 11.112 ms, then 44.443 to 44.451 ms |
| External pressure `PT200B`, in bar | 1 830 | Approximately 200 ms, with an interval of 400.090 ms between 7.769778 and 8.169868 s |
| External temperature `TT200`, in °C | 18 287 | Same axis as `tTT` |

`tPT` and `tTT` cover approximately −0.05 to 366 s and coincide at 400 exact dates. Their first non-negative timestamps are respectively +1 and +161 µs. The physical origin of zero remains to be specified in the processing metadata. Excel row positions do not synchronize the measurements. Cadence transitions, occurring at 0.505 and 17.168 ms on `tPT` and at 18.501 ms on `tTT`, are preserved in the JSON. The isolated interval of `PT200B` is compatible with a skipped sample according to the dominant cadence, the cause of which remains undetermined. The cadence described in the article refers to acquisition and filtering. The sheet cadence is the one to use for reading the delivered data. [Article by experimenters, §2.2 and §2.4](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf)

## Extrema, metrology, and acceptability

Internal pressures range from 0.805326 bar (`PT201`, 1.779666 s) to 51.453733 bar (`PT216`, 0.169889 s). Fluid temperatures range from −77.580596 °C (`TT273`, 2.549143 s) to 10.828296 °C (`TT214`, 365.868416 s). The minima and maxima per pipe are timestamped in the JSON. The label for pressures in the sheet is `bar`. A pressure comparison in absolute terms requires explicit documentation of the instrumental reference.

The article estimates the pressure uncertainty at 60 kPa. It distinguishes the metrology sampling rate and documents thermocouple responses from a separate test. The precision of exported values and microsecond intervals characterize the file. The uncertainties on passage times and temperatures from test 11 remain to be established before comparison. The inventory contains pressures and temperatures, with distinct fluid, wall, and external pathways. It remains to demonstrate the compatibility of boundaries, flow regimes, and mass and energy balances with E06. The external pathway `PT200B` has a sampling rate too low to directly document the onset of the transient at the internal pressure steps. [Article, §2.4, §4.1 and §4.3](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf)

## Replay and rejection

Starting from the root of the deposit, define `AZOTE_XLSX` with the original folder path. The Python 3.10+ reader processes the XML in read-only mode, verifies the published SHA-256 and MD5 sums, and preserves timestamps in whole microseconds if their conversion to seconds respects binary representation precision. Step families are descriptive. Tests perform rejections for fingerprint mismatch, unit inconsistency, formula error, finite number absence, orphaned measurement, and inconsistent date. The reader returns error code 2 along with a message in case of rejection.

```sh
A=docs/science/validation/transient/e06/azote
nice -n 18 python3 -B "$A/audit.py" "$AZOTE_XLSX" > observations-rejouees.json
cmp "$A/observations.json" observations-rejouees.json
nice -n 18 python3 -B -m unittest discover -s "$A" -p 'test_audit.py'
```
