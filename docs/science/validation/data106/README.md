# Public measurements for gas transport validation

[Validation matrix](../README.md) · [Requirements for a reserved sequence](../series/README.md) · [Earlier search](../transient/independant66/laboratoire.md)

**Review of 2 January 2027.** The most useful new network archive we
could inspect contains five pressure channels on a physical test bench.
It supports a comparison with the authors' digital twin. No source
verified here supports a full GazFlow replay of an operating gas network
with synchronized pressure, flow, temperature, gas composition and
actuator histories. Industrial parity remains open.

The search covered operator portals, journal tables and supplements,
DataCite, IEEE DataPort, GitHub, Zenodo, Mendeley Data, Figshare and
university repositories. We looked for transmission and distribution
measurements, pressure transients, valve and compressor changes, hydrogen
blending, storage and heat transfer. This is a targeted inventory.
A catalogue description alone cannot establish that channels exist,
share a clock or represent measurements.

## First priority for field data

[Uwah, Multiple Gas Sale Pipeline Parameter](https://ieee-dataport.org/documents/multiple-gas-sale-pipeline-parameter)
([DOI and metadata](https://api.datacite.org/dois/10.21227/fmfa-2a57)).
The author describes CSV logs from industrial gas sales and transmission
instrumentation. The abstract lists line and differential pressures, flow,
volume, temperature, valve position and compressor status. The instructions
qualify the channel list and recommend checking time alignment. The site
requires login for files. We read only the public record.

Before using this candidate, verify actual coverage, sampling intervals,
clock offsets, pressure and volume bases, topology, sensor locations,
pipe dimensions and uncertainties. Check whether a position is measured
or commanded, and whether status can be linked to setpoints, shaft power
and fuel use. DataCite lists CC BY 4.0, while section 5 of the author's
instructions restricts use to non-commercial purposes unless otherwise
specified. Clarify permitted use before importing or redistributing data.

## Pressure measurements available now

Jiaqi He, [IEEE DataPort, 2025](https://ieee-dataport.org/documents/digital-twin-driven-condition-monitoring-gas-pipeline-network),
[DataCite record](https://api.datacite.org/dois/10.21227/j769-p811).
The author's [public repository at the reviewed revision](https://github.com/HeNightPorter/Digital-Twin-Driven-Condition-Monitoring-for-Gas-Pipeline-Network/tree/0d83dad3f3ca48f56707d1e4bd46ac2d05f5d138)
links this study to a small pressure archive and a separate 3D model.
Count the two listings as one study. The IEEE download requires a
subscription. Its metadata lists CC BY 4.0. The GitHub tree has no
separate licence file and we could not compare the two distributions.
The archive is excluded from GazFlow.

We read all three members of the GitHub ZIP. According to
`README_DATA.txt`, `actual_pressure.csv` contains physical sensor
readings and `virtual_pressure.csv` contains GPN-DT estimates. Each has
1,000 complete rows of five finite values in kPa at a stated 10 Hz.
The nominal first-to-last interval is 99.9 s if no sample was dropped.
There are no timestamps or sample identifiers. We pair rows in file
order and match channel suffixes, for example `Pao1` with `Pvo1`.
No time shift or offset is fitted.

### Comparison with the authors' model

These are **GPN-DT discrepancies**. GazFlow was not run. Excursion
is measured maximum minus measured minimum. Bias is the mean of
virtual minus measured pressure. The final column divides the largest
absolute discrepancy by the measured excursion in that channel.

| Sensor | Excursion (kPa) | Bias (kPa) | Mean absolute error (kPa) | Peak absolute error (kPa) | Peak / excursion (%) |
|---|---:|---:|---:|---:|---:|
| Pai | 10.656 | -0.939 | 1.044 | 1.863 | 17.5 |
| Pao1 | 12.158 | -1.592 | 1.592 | 3.003 | 24.7 |
| Pao2 | 10.070 | -1.252 | 1.284 | 2.079 | 20.6 |
| Pao3 | 7.579 | -1.289 | 1.289 | 1.921 | 25.3 |
| Pao4 | 3.407 | -0.210 | 0.231 | 0.540 | 15.9 |

The largest discrepancy in kPa occurs at `Pao1`. Relative to the
measured excursion, `Pao3` is the most affected. These differences
could matter when comparing pressure margins of a similar size.
The archive gives no operating limits, measurement uncertainties,
clock verification or evidence of a test sequence withheld from the
authors' model updates. It does not resolve phase error or permit
a decision on actual switching.

The CSV headers do not distinguish absolute from gauge pressure.
The archive lacks gas properties, boundary flows, temperatures,
actuator states and a sensor-to-pipe map. We verified the listing
of `3D_model.glb` only. No hydraulic geometry was inferred from it.
Pressure traces alone cannot check mass balance, power or heat exchange.

### Offline reproduction

Obtain the [48,675-byte ZIP](https://raw.githubusercontent.com/HeNightPorter/Digital-Twin-Driven-Condition-Monitoring-for-Gas-Pipeline-Network/0d83dad3f3ca48f56707d1e4bd46ac2d05f5d138/PressureData.zip)
outside the repository. From the repository root, run the
[reader](check_pressure.py) with Python 3.10 or later. It checks SHA-256
`d98e433fd764c9841f00f9ed412d6da5f92325aad0503a95c17173faf91a4184`
and reads both tables in memory without network access or extraction.

```sh
python3 -B docs/science/validation/data106/check_pressure.py /tmp/PressureData.zip
```

## Laboratory priorities for hydrogen and heat transfer

| Source and access checked | What to use | Limit of inference |
|---|---|---|
| [Betken et al., 2024](https://doi.org/10.1007/s10765-023-03328-6), CC BY 4.0, article tables, [protocol 107](../viscosity107/protocol.md) | Tables 2, 10 and 12 give composition and viscosity measurements with expanded uncertainties. The 18 main blend states cover 89.6111 mol% H₂ in CH₄ at about 298, 323 and 348 K and 3 to 15 MPa. Another 18 main states cover pure H₂. | The starred pure H₂ series reuses observations. Density is calculated. This study extends the [earlier viscosity comparison](../cases/viscosity-owuna/README.md) to a hydrogen-rich blend, with no measured network pressure drop. |
| [Owuna et al., 2024](https://doi.org/10.1016/j.ijhydene.2024.04.244), [open PDF](https://researchportal.hw.ac.uk/files/130166447/1-s2.0-S0360319924015428-main.pdf), CC BY 4.0, [protocol 108](../density108/protocol.md) | Tables 10 to 12 give vibrating-tube densities and uncertainties for 5.32, 8.58 and 20.31 mol% H₂ in CH₄, spanning approximately 278 to 398 K and up to 56 MPa. | A different density experiment from [C01](../h2-binary-thermophysics/README.md). Check pressure bands and model applicability separately. Derived compressibility and published EOS deviations do not supply independent measurements. |
| [Gryboś, AGH](https://doi.org/10.58032/AGH/K6DHO6), [public README](https://agh.rodbuk.pl/api/access/datafile/3261) and catalogue, CC0 metadata, restricted CSVs in v1.1 | Five compressed-air expansion scenarios with a 1 m³ tank, piston chambers and a nominal 100 Hz PLC acquisition of pressure, temperature, airflow, position and electrical quantities. | The README gives inconsistent control coefficients and repeats a scenario label. Resolve these and verify timing, pressure basis and calibrations before replay. A piston expander has different boundaries from a gas pipeline. |

These observations can test individual properties or equipment.
Agreement between implementations of GERG-2008 supplies a separate
software check. None of the three sources demonstrates the propagation
of a changing blend through a heated or cooled pipe during flow reversal.

## Other sources and duplicates

| Source | Evidence inspected and reason for lower priority |
|---|---|
| [LEADI compressed air](https://doi.org/10.5281/zenodo.22255804) | Metadata and file listing only. Two campaigns on one asset report pressure and flow every 2 s. Relative time is reconstructed. No synchronized machine settings or temperatures are described. The record lists both CC BY 4.0 and custom terms. |
| [SGN](https://www.sgn.co.uk/open-data-sharing-portal) | The operator describes distribution mapping and portal registration. No matching local time series were verified. A pressure class on a map is insufficient. |
| [Guo, v1](https://data.mendeley.com/datasets/x8zkds4fyn/1) and [v2](https://doi.org/10.17632/x8zkds4fyn.2) | Two versions of one record. The v1 description, CC BY 4.0, concerns concentrations outside a leaking buried pipe. It does not establish an in-pipe blend front. |
| [Qu et al.](https://doi.org/10.17632/km852pjxtw.1) | The catalogue combines experiments and simulations under CC BY-NC 3.0. File-level separation, calibration and clock information remain unverified. |
| [Portuguese blending corridor](https://doi.org/10.17632/568k39mky7.1) and [compressor optimization](https://doi.org/10.17632/6zth8gytm4.2) | The first record describes hourly steady-state optimization. The second uses simulated flows. Both are computational evidence, as are [H₂-SimNet](../series/h2-simnet/README.md) and [TransHyDE](../transhyde/README.md). |
| [Existing nitrogen test](../experimental103/README.md), [Leeds](../transient/mesures57/README.md) and [ODRÉ](../../../testing/corpus/synthetic/odre/README.md) | Earlier evidence already reviewed. Reusing the nitrogen pressure traces cannot create a fresh holdout. Leeds measures heat transfer with water. ODRÉ supplies real demand scaled to a fictitious pipe without field pressures. |

## Next validation decision

For a qualifying source, reserve a complete manoeuvre **before tuning**.
Separate imposed inputs from internal measurements, keep native timestamps
and flag unresolved intervals. Verify uncertainties and align clocks using
independent information. Freeze geometry, control rules, initial inventory,
thermal boundaries and flow reference conditions. Compare free pressure,
signed flow, temperature, composition, switch timing and their margins.
Check constituent and energy balances across the entire replay and restart.
If only a subset is measured, report its scope and keep the remaining
checks on predetermined independent references. This inventory introduces
no solver changes or acceptance thresholds.
