# R04 · Verify drive laws after XML import

The [read test](../../../../back/crates/gazflow-io/tests/drive_catalog_r04.rs) completes the [core tests](../../../../back/crates/gazflow-core/tests/station_drive_l5b.rs). It verifies the [fingerprints of the corpus](../../../testing/references/gaslib-import.sha256), loads files `.cs` with `gaslib::load_compressor_catalog`, follows the compressor link to training, and then transmits this training to `DriveLaw::from_gaslib`. It does not copy any reference polynomials for measured machines.

## Fixed checks prior to testing

| Catalog and training | Mechanical upper limit | Chemical input |
|---|---|---|
| GasLib-4197, station 8, `drive_1`, turbine | 16 measurements, deviation strictly below 1 kW | 5 couples, including 10,500 kW at the shaft for 46,215 kW of fuel input |
| GasLib-582, station 5, `drive_2`, gas turbine | 3 measurements, deviation strictly below 10⁻⁶ kW | 3 couples with a non-zero quadratic term, including 7,000 kW at the shaft for 20,621 kW of fuel input |

Directly expressed reference case points in SI units control the measurement conversions. The test requires, for each couple, a deviation below 10⁻⁴ W on chemical power and below 10⁻¹² kg/s on fuel flow rate. This latter control divides the published power by the PCI calculated using the core conventions. The resulting flow rate does not constitute an independent measurement. Consumption couples do not specify any speed. The evaluation reuses the core reference case conditions: 4,778 rpm and −5 °C for the turbine, 330 rpm for the engine. The power margin must be positive at both reference case points in the table.

On GasLib-135, the 29 turbines must maintain the consumption triplet `(0,01, 0, 0)` and the absence of fuel measurements. According to the [calculation convention](../../model/04a-drives.md), the first term is in kW and the two power-dependent terms are zero. At 5,300 rpm and 15 °C, station 2 must have more than 1 MW of mechanical power. The control requires 10 W of input power for 10 W at the shaft, and explicitly rejects `InputBelowShaftPower` for a requested 1 MW. The declared PCI of 50 MJ/kg does not alter this power comparison.

## Re-read and scope

In the core calculation container, starting from `/app/back`, with the three catalogs and the manifest mounted in read-only mode, launch the following tests.

```sh
cargo test --locked --offline -p gazflow-core --test station_drive_l5b -- --test-threads=1
cargo test --locked --offline -p gazflow-io --test drive_catalog_r04 -- --test-threads=1
```

If only the core passes and both measured sets fail import or evaluation, first examine file identities, machine association, units, and coefficient ordering. Similarly, inspect any deviation limited to a single set. If all three checks succeed, retain the public reference case rejection on compression at 135. Only a documented agreement for this equipment, a traceable catalog correction, or a justified consumption curve within its operational range would allow re-evaluation of this rejection. The test validates no transient day and does not replace any curve.

Local sources from [GasLib](https://gaslib.zib.de/), under [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). See the [data and law references](../../model/04a-drives.md#control-points).
