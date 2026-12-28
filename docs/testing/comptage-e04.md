# E04 · Energy delivered for a validation count

[Check of sixteen published days by Foothills](../science/validation/comptage-e04/foothills/README.md)

Test R19 reconstructs the corrected volume by interval and multiplies it by the declared PCS at the same reference. It preserves origins, quality, substitutions, uncertainty bounds, and periods without exploitable measurements. The tool reads local files. The count is used for validation. All regulatory or billing metering authorizations remain outside the program. [Equations and conventions](../science/model/comptage-energie-e04.md)

## Replay R19

From the repository root, use Python 3.10 or higher with the system time zone data.

```sh
python3 -B -m unittest discover -s scripts/comptage-e04 -v
python3 -B scripts/comptage-e04/comptage.py scripts/comptage-e04/r19.json
python3 -B scripts/comptage-e04/odre.py docs/testing/corpus/synthetic/odre
```

The reference case supplies 100 m³/h at the same reference and a PCS of 11 kWh/m³ for two hours. The first hour starts from 50 m³ at double absolute pressure, with identical temperature and `Z` factors. The second hour uses an explicitly declared volume reference substitution. The result is 2,200 kWh over 200 m³. Test bounds of ±1 m³ and ±0.1 kWh/m³ per hour yield an envelope of 2,158.2 to 2,242.2 kWh. A counter-test removes one hour. It displays a known subtotal of 1,100 kWh and an energy coverage of 3,600 s over 7,200 s. The total window is then `null`.

## Prepare an archive

- `scope` identifies the delivery boundary. `grid` contains the start UTC, end UTC, and the time step in whole milliseconds. Provide intervals aligned to this grid. The order of entries may vary. Duplicates and overlapping intervals are rejected.
- `basis` contains `metering_pressure_pa_abs`, `metering_temperature`, `gas_basis` equal to `dry`, `combustion_temperature` and `calorific` equal to `gross`. Temperatures use identifiers `c0`, `c15`, `c20`, `f60` and `c25`, with the latter reserved for combustion.
- Each observation declares `source`, `quality`, `value` and `absolute_bound`. Quality is `good`, `suspect`, `bad` or `missing`. The first two can contribute to the calculation with their origin indicator. For `missing`, the value and bound are `null`. For `bad`, a raw value may be retained with a bound `null`. The registry `sources` describes for each identifier the category, reference, and method version. A source `substituted` requires additionally a pattern. Categories `measured` and `synthetic` distinguish input data.
- The volume originates either from `reference_volume_m3` paired with `volume_basis`, or from the five fields `volume_m3`, `pressure_pa_abs`, `temperature_k`, `compression_meter` and `compression_reference`. `pcs_kwh_m3` carries the PCS of the delivered volume and requires an object `pcs_basis` identical to the base study. The report separately displays volume and energy coverage. It cites the fingerprints of the files read and the reconstruction version.

## Perform a C04 audit

`comptage.py ARCHIVE --c04 RÉFÉRENCE` accepts an object `gazflow-comptage-c04-reference/v1` with `scope`, `start_utc_ms`, `end_utc_ms`, `gas_basis`, `source` and `audit`. Place in `audit` the cumulative `delivery_audit` of C04. Indicate how the dry gas character and UTC bounds were established. The cumulative duration must cover the window to within one microsecond. The bridge requires the same perimeter, the same window, a volume at the same reference, identical combustion temperature, and complete E04 coverage. The differences E04 minus C04 are published in kWh and m³. In case of unavailability of volume C04, the volumetric difference remains `null` and energy can be compared. [Transient Audit C04](../science/validation/transient/c04-delivery/README.md)

The [archived reference case](../../scripts/comptage-e04/c04-reference.json) reproduces the delivery of dry pure methane at `sink`, over 40 s, with counting at 15 °C and combustion at 25 °C. The test starts from the prescribed purge rate of 10 kg/s and uses the molar constants of methane to recover 6,168,214434278367 kWh and 588,387661086398 m³. The deviations from C04 are −1.22 × 10⁻¹² kWh and +7.33 × 10⁻¹⁴ m³. This is a comparison between two calculations sharing the gas constants on this synthetic reference case. The native request carries the fingerprint `b42104bc5c05991bcd358501b3bc41ba86933cf22cb1b058233d89b97903dc01`. The native result carries the fingerprint cited in the reference case.

## Compare the ODRÉ aggregates

The script checks the CSV fingerprint, the perimeter, the date, and the 24 time slots of each profile. The manifest documents for the two aggregates the MWh PCS unit at 0 °C. The distribution day starts at 06 h local time and the central day at 00 h local time. Bounds are reported in UTC. The differences below originate from the two published aggregates and are preserved without adjustment. The corpus provides aggregated energies. A comparison with a volume or a local PCS meter would require additional data. [Fixed Corpus and Origin](corpus/synthetic/odre/README.md)

| Profile | Sum of hours (MWh PCS) | Total published (MWh PCS) | Difference between sum and total (MWh PCS) |
| --- | ---: | ---: | ---: |
| Distribution, 14 January 2025 | 1 610 554 | 1 610 565 | −11 |
| Distribution, 16 August 2025 | 94 680 | 94 693 | −13 |
| Central plants, 14 March 2025 | 136 518.453494 | 136 518.453494 | 0 |
