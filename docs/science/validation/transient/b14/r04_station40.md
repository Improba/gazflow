# R04, work and limits on the three original days of 40

## Scope and criteria before full reading

The [station control](station40.md) and the [output service](service40.py) remain mandatory. The present extension is limited to B14 v1, the three unchanged variants of GasLib-40, and the `ce23221` publication engine in release profile with IPOPT compiled. No call to IPOPT is required. The network comprises 39 pipes, five forced branch stations, and one compression station with imposed speed. It contains no distinct pressure regulator. Limits are controlled at each published step, without interpolation between time points. The [regulation case](../b05/regulateur-r03.md) and the [saturation and mode change tests](../../stations/b06.md) retain their own criteria.

Control links the engine revision and the fingerprints of the nine routes to the B14 file, the three ZIP files, and the three API exports. It verifies the identity of the three local XML files via the published fingerprints in [reference40.py](reference40.py). The network JSON in the ZIP is distinct from its internal typed serialization. Each has its own fingerprint. The reader checks the endpoints, losses, fuel taps, and station terminals for the six stations, the configuration, the machine and turbine 4 coefficients, and the speed units. It requires a steady-state start, a positive equilibrium verdict, and four deviations within the solver tolerances. The exports do not contain the full station profile at zero seconds. The first detailed observation is at 300 seconds.

For this case, the normal flow rates in the network are in thousands of m³/h at 101 325 Pa and 273.15 K. The calculation uses 0.785 kg/m³ normal conditions and 40% of the source 3 nomination. The temperature indicated in the network for this source is 0 °C. The closure B14 separately fixes 288.15 K at the suction, an ideal gas with κ = 1.3, an ambient of 15 °C, and a PCI of 50 MJ/kg. This PCI is a benchmark assumption. The reader does not derive it from the volumetric calorific value in the network file.

The independent calculation of [the station 4](reference40.py) closes the fuel balance at the published suction pressure. Based on the predicted delivered flow rate and this pressure, the reader recalculates Q in real m³/s. The [machine polynomials](../../../model/turbo-gaslib.md) take Q and 7 000 tr/min. They yield H in kJ/kg and the efficiency η. The specific shaft work amounts to 1 000 H/η in J/kg. Multiplied by the delivered flow rate in kg/s, it gives the shaft power in W. The discharge temperature amounts to 288.15 K plus the specific work divided by cp. The turbine [upper limit](../../../model/04a-drives.md) depends on the speed in tr/min and the ambient temperature in °C. The chemical consumption is a quadratic function of the shaft power in kW. These public curves are not site measurements. No value for discharge, power, or delivered flow rate derived from the calculation adjusts the prediction.

Each pressure comparison conserves 1 Pa, each mass flow rate comparison conserves 10⁻⁶ kg/s. For additional quantities, the allowed maximum deviation is 10⁻⁸ times the largest of the values between 1 SI unit and the absolute value of the reference. For speed, the scale remains 11 600/60 rpm/s. It is necessary to recover the thirteen margins of station 4 and the two flow margins of each of the five derivations. No unexpected mode, overshoot, or undershoot is accepted. Only the speed setpoint is active. Each minimum margin is linked to the corresponding first step in the synthesis, with its unit, subject, and count. The station balance verifies both ports, fuel, and delivered flow. The network balance sums the published residuals in order, requires identity of signed and absolute accumulations, and bounds the module of the first to 10⁻⁷ kg as in [B14](journee.md).

The energy at the tree reported by the sum of the powers at the end of each time step multiplied by 300 is an indicator on the grid. Internal TR-BDF2 steps are missing to enable integration by the solver. The internal state is not available to recompute the spatial quadrature of the linepack. The reader neither validates the suction pressure nor the hydraulic trajectory through a second simulation, nor the efficiency of a real installation.

## Result of the re-read on December 18, 2026

**Local agreement on the three days of the 40th.** The three trajectories preserve the setpoint of station 4 and the five branches at the 864 published instants. The reader has checked 5,184 station states, 19,872 margin values, and 25, 056 outlet flows. The initial balance is declared and the four published deviations are acceptable. The three days satisfy the threshold on the signed cumulative network residuals.

| Variant | Tree-specific work (kJ/kg) | Right-hand sum (GJ) | Minimum tree reserve (kW) | Minimum delivered flow to station 4 (kg/s) | Signed cumulative network (kg) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Nominal | 19.403 to 19.418 | 105.806 | 1 497.43 | 63.09216 | −2.025 × 10⁻⁹ |
| Peak | 19.387 to 19.417 | 105.767 | 1 497.52 | 63.09216 | +1.092 × 10⁻¹⁰ |
| Unavailability | 18.783 to 18.806 | 102.446 | 1 535.98 | 63.09417 | −4.228 × 10⁻¹⁰ |

The values in the table are rounded. Among the 864 points, the smallest recalculated pumping and choking margins are respectively 32.913 and 7.818 kJ/kg. The maximum absolute deviations from publication are below 5.14 × 10⁻⁶ W at the tree and 1.35 × 10⁻⁵ W at the inlet chemical. They remain below 2.59 × 10⁻⁶ Pa at the discharge and 1.21 × 10⁻¹³ kg/s for fuel and delivered flow. The largest outlet flow deviation in the network is below 3.91 × 10⁻¹⁴ kg/s.

The small power difference tests two implementations of the same law, conditioned by the same upstream pressure. There is neither independent power measurement on site nor a test of a valve override during these days. Station 4 operates at constant speed. The six other studies in the campaign are not accepted by this result. The global ratio F1 retains `all_checks_passed=false`.

## Reproduction and counter-tests

`TRANSPORT` denotes the directory path of F1 containing `v1-report.json`, `v1-ui.log`, `v1.b14` and the subdirectory `v1/` of ZIP and export files named by their fingerprints. From the repository root, execute the [reader](r04_station40.py) with files `GasLib-40.net`, `GasLib-40.cs` and `GasLib-40.scn` in read-only mode.

```sh
D=docs/science/validation/transient/b14
python3 -B -m unittest discover -s "$D" -p test_r04_station40.py -v
python3 -B "$D/r04_station40.py" "$TRANSPORT" back/dat
```

Exit code 0 indicates agreement within this scope, 1 indicates a calculation or decision discrepancy, and 2 indicates a missing or incompatible proof. The [six synthetic tests](test_r04_station40.py) verify a closed case, port direction sense, rejections on consumption, power, normal conditions, units, permuted coefficients, margin topic, timestamping, and counting. Their data are independent of the 864 points.

| Piece | SHA-256 |
| --- | --- |
| Protocol before evaluation: first 68 lines of this document, UTF-8 and LF | `2434d860f9b56015251e771d359f7fff607afb69480715ca83346ca163fcd826` |
| Reader executed | `3ad71fa3d8ecfee97ef412ecc140392e530cbb08085928fa62080fe2b14b9964` |
| Published binary | `7239699002f47e85538c43e6318f8176aad0f148a27b34fcd9a5bb57dd484aa6` |
| Input F1 report | `a163803daf96cb840fd9203a8e56cc57d630e84482be69371136ecc1b5cbcc40` |
| Reader R04 report | `8fa406d2fb35f7e3b46fae7b8f469cc55aa2596a79ee42ed35c0ee6b1fed5ff2` |

These fingerprints identify the reading of the preserved files. A new execution of trajectories may alter the identifiers and durations.
