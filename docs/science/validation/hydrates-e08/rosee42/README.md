# R23 · When the calculated dew point changes the diagnostic

**Keep the provided dew point at local pressure, reject mixtures, and retain the two excluded bands.** At 4.374 MPa, replacing the reference dew point with the HEOS inverse calculation reverses the condensation response over a range of **2.741 K**. At 6.89 MPa, the same substitution removes the "hydrate possible" response over **8.36 K**. These widths describe a synthetic local temperature sweep. Experiments measure equilibrium in a cell.

[Protocol](protocole.en.md) · [Calculation](propagation.py) · [Detailed Results](resultats.json) · [E08 Rules](../../../model/hydrates-e08.md)

## Two equilibria with liquid water outside excluded pressure ranges

Unlike the [two Folas measurements](../validation40/README.md), both pressures allow for a complete diagnostic test. The measurement intervals, including perturbations, avoid the bands 3.992 to 4.354 and 5.994 to 6.434 MPa. The equilibrium temperature serves as a reference for liquid dew at this pressure. It remains above the hydrate bounds by margins of 3.81 K and then 0.49 K.

| Absolute pressure (MPa) | Water in gas (ppm mole fractions) | Reference (K) | HEOS (K) | Calculation minus reference (K) | Range of 9 calculations (K) |
|---:|---:|---:|---:|---:|---:|
| 4.374 | 313.0 | 283.00 | 279.919 | −3.081 | 278.305 to 281.397 |
| 6.89 | 237.8 | 283.65 | 279.620 | −4.030 | 277.916 to 281.184 |

Even the maximum of each series of nine calculations remains below the lower bound of its reference. At nominal pressure, the [HEOS prototype](../rosee/README.md) matches the reference temperatures at 381.52 and 304.92 molar ppm, increases of 21.89 % and 28.22 %. This inverse calculation uses 28 bisection steps between 70 and 180 % of the experimental content and expresses the same discrepancy in another unit. The calculation uses the original measurements.

### Origin and sensitivity

* [Chapoy et al., 2005, method and Table 5](https://doi.org/10.1021/je049615s). In the 22 lines of the methane and water block, only line 11 reaches 4 MPa, the lower threshold of the prototype. The gas is reported to contain over 99.995% methane by volume. The water is deionized and degassed. The measured vapor mole fraction by chromatography is 3.13 × 10⁻⁴. Perturbations of ±1.5 kPa and ±0.07 K add half a digit to the last displayed figure at 1 kPa and 0.02 K for the instruments. The authors estimate an accuracy of ±4% for the water detector calibration. This figure does not cover the entire measurement chain.
* [Haghighi, 2009, tables 5.2 and 5.3](https://www.ros.hw.ac.uk/server/api/core/bitstreams/03880303-4c12-444c-9ca0-a25e82e8a24b/content#page=157). Table 5.2 at 3.44 MPa is outside the HEOS window. At 6.89 MPa, the first ten measurements in table 5.3 relate to hydrates. Among the two liquid-water equilibria, 288.15 K exceeds the maximum of R23. The line at 11 at 283.65 K gives 237.8 ppm measured and 248.6 ppm predicted by the authors. The liquid-vapor equilibrium classification is also listed by [Alassi et al., 2022, table 1](https://doi.org/10.1016/j.jngse.2022.104732) under [Chapoy et al., 2010](https://doi.org/10.1016/j.fluid.2009.11.026). These references describe a single reference case. In the absence of half-widths in the table, ±30 kPa and ±0.10 K are assumed for study.

The three pressures and three water contents include nominal values and extreme perturbation values. A choice of ±10% water content is common to both tests. The calculated ranges describe the nine combinations per point, without guarantee on intermediate values or confidence levels. The two reference cases are new in this GazFlow comparison. The publications share common authors, and any potential overlap with data used to calibrate HEOS remains unknown.

## What would the diagnosis be at 281 K?

The existing [diagnostic](../../../../../scripts/hydrates-e08/equilibrium.py) first receives the reference, then the calculated dew point, with identical half-widths. The synthetic local temperature has a half-width of 0.10 K. All other inputs remain fixed. The dew point pressure is always equal to the local pressure.

| Pressure | Hydrate envelope (K) | With reference at 281 K | With HEOS at 281 K |
|---|---:|---|---|
| 4.374 MPa | 278.23 to 279.12 | Condensation possible, above the hydrate boundary | Above both dew point and hydrate boundary |
| 6.89 MPa | 282.05 to 283.06 | Condensation and hydrate possible | Two indeterminate responses, dew point too low to establish phase order |

For each pressure, the central admissible temperature range is swept from 273.59 K to 283.91 K. The program clips this range at each intersection of the local temperature interval with both dew points and with the hydrate envelope. It calls E08 at the midpoint of each open interval. Contact points do not contribute to widths. The [tests](test_propagation.py) verify the contacts and decisions near both ends of each interval.

* At 4.374 MPa, a central temperature above 280.088886 K and below 282.83 K separates the two responses with respect to water. The range between these rounded bounds measures 2.741 K. Hydrates remain on the hot side of the boundary over the entire range.
* At 6.89 MPa, the calculated dew point never satisfies the precondition of liquid condensation before the hydrate region. The reference allowed signaling "possible" from 273.59 K to less than 281.95 K. The indeterminacy excludes no risk.
* By adding to each half-dew point width the maximum displacement around nominal among the nine calculations, one reaches respectively ±1.684 and ±1.804 K. In both cases, E08 abstains everywhere with substitution. The loss of the "possible" designation covers 4.54 and 8.36 K. This sensitivity does not correct the bias.

## Natural gas in the presence of hydrates

[Burgass et al., 2021, tables 3 and 6](https://pure.hw.ac.uk/ws/portalfiles/portal/43152056/DEW_FROST_POINT_PAPER_FPE_07_2020_REVISED.pdf) indicate the cell phases at 283.1 ± 0.1 K and ±0.03 MPa for a gas with 84.13% molar methane content. The compositions originate from a dew point measurement at atmospheric pressure. They provide no local liquid dew point. On the seven points, E08 responds seven times `unsupported_composition`. The three liquid equilibria are within the pressure range, and the last equilibrium with hydrate is above. The other three measurements allow the following comparison.

| Pressure (MPa) | Water (ppmV) | Phase in cell with gas | Methane pure range (K) | Deviation between 283.0 K and the ceiling |
|---:|---:|---|---:|---:|
| 3.56 | 404 | Hydrate | 275.09 to 277.48 | +5.52 K |
| 5.00 | 287 | Hydrate | 279.08 to 280.18 | +2.82 K |
| 6.93 | 217 | Hydrate | 282.05 to 283.06 | −0.06 K |

At the first two pressures, the entire temperature range is above the methane pure ceiling. At the third pressure, the overlap reaches 0.06 K. This interval comparison depends on no dew point. To separately verify the effect of input in E08, a **fictitious dew point** of 283.70 ± 0.10 K is provided for both compositions. Forcing pure methane yields two responses `above_boundary` and one response `indeterminate` for hydrates.

After the series specified in the protocol, an [additional test](test_propagation.py) reuses the two methane mixtures at 86 and 94 % methane from [Haghighi, Tables 5.4 to 5.6](https://www.ros.hw.ac.uk/server/api/core/bitstreams/03880303-4c12-444c-9ca0-a25e82e8a24b/content#page=159). Only the two points at 5 MPa and 283.15 K fall within the R23 window. Both experiments indicate hydrate formation. With ±0.10 K and perturbations of ±30 or ±100 kPa, the minimum temperature remains 2.87 K above the pure methane threshold. Both mixtures are rejected. Water content measurements in the presence of hydrates do not locate the mixture dissociation boundary. They neither quantify the deposit nor the formation delay.

## Replay

With Python 3.12 and CoolProp 8.1.0, starting from the root of the deposit, after [acquisition of SRD 156](../README.md). The table values are transcribed into the script. The calculations use unrounded values, and the JSON rounds floating-point numbers to six decimal places.

```sh
set -eu
D=docs/science/validation/hydrates-e08/rosee42
export E08_CACHE="$PWD/scripts/hydrates-e08/.cache"
(cd "$D" && sha256sum -c protocole.sha256)
nice -n 18 python3 -B "$D/propagation.py" "$E08_CACHE" | cmp - "$D/resultats.json"
nice -n 18 python3 -B -m unittest discover -s "$D" -v
```

Without `E08_CACHE`, five synthetic tests run using only the standard library, and the six archive controls are ignored.
