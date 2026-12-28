# F1 · Power limit of the active compression on GasLib-135

**The 29 stations in the November 2021 catalog require each of them more than 88,072 W at the shaft for any feasible operating point under the assumptions of benchmark B14.** Their consumption law provides only 10 W. This contradiction is independent of the choice of setpoints, nomination profile, and search method. It pertains specifically to the active compression mode of the model. Derivation, shutdown, and actual operation are outside the scope of this conclusion.

## Interpretation verification

The three consumption coefficients are 0.01, 0, and 0 for each turbine, without any fuel measurement. The [GasLib schema, driveType, lines 416 to 434](https://gaslib.zib.de/schema/CompressorStations.xsd) specifies a polynomial of increasing order with inputs and outputs in kW. Conversion of its constant yields 10 W. An error in the units of the abscissa would have no effect on the two zero terms. The maximum available shaft power follows a different law. The [reference case R04](../../stations/entrainements-r04.md) already checks units after import using measured couples from other machines.

An ambiguity remains in the [scheme, lines 230 to 233](https://gaslib.zib.de/schema/CompressorStations.xsd). The comments on pumping limits and choking limits refer to an abscissa in tr/min. [Schmidt et al., §2.2.2, pages 12 and 13](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=12) use the suction volumetric flow rate. The [reader](power135.py) compares these two readings against the nine pumping points and the nine isochoric choking points. With flow rate, the maximum error on height is below 4 × 10⁻¹⁴ kJ/kg. With velocity, even the smallest error exceeds 25 841 kJ/kg. The [engine selection](../../../model/turbo-gaslib.md) is therefore consistent with these files.

## Continuous proof

The reader verifies the fingerprints of files `.cs` and `.net`, the 29 connections between stations, machines, and turbines, and the identity of the data used. Each station has a unique machine, zero inlet loss, and a minimum inlet pressure of 3,101,325 Pa absolute. The [benchmark B14](../../../../../back/crates/gazflow-io/tests/transient_day_active.rs) uses ideal gas isothermal behavior at 288.15 K with a density of 0.785 kg/m³ at 101,325 Pa and 273.15 K. The importer disables recycling. These assumptions yield a suction volumetric density of at least 22.77628 kg/m³.

Let Q be the actual suction flow rate in m³/s, n the speed in tr/min, and H the head in kJ/kg. The published coefficients yield H = bn + (g + hn)Q². The head increases with n. At the minimum speed of 3 419 tr/min, the function H₀(Q) is decreasing for positive Q. The pumping limits S and the choking limit C are affine increasing functions. An admissible point satisfies C(Q) ≤ H ≤ S(Q).

1. Until Q = 0.1889 inclusive, H₀ exceeds S, which is sufficient to establish the comparison at this endpoint.
2. Between 0.1889 and 1.8, QH ≥ QH₀. The latter product is concave, so its minimum occurs at one of the endpoints.
3. Beyond 1.8, QH ≥ QC. Both factors Q and C are positive and increasing over this range.

The two crossover points serve only for demonstration. The exact rational comparisons yield QH ≥ 3,8668301085. Any admissible efficiency η satisfies 0 < η ≤ 1. The mechanical power 1 000 ρ QH / η thus exceeds 88 072 W. To allow only 10 W, the density ρ would need to be ≤ 0.002587 kg/m³. The calculation does not use the PCI nor fuel withdrawal data. It rests on no solver initialization point.

In pointwise control, the 72 triplets of flow rate, head, and efficiency from the common map yield a calculated minimum power of 195 812 W at the shaft for a given density level. These powers are derived from published coordinates, without any measured power or fuel input for this turbine. The same points are repeated from one station to another.

## Replay and decision

Starting from the root of the depot with `DAT` denoting the external corpus, execute the two commands.

```sh
A=docs/science/validation/transient/b14
python3 -B "$A/test_power135.py"
python3 -B "$A/power135.py" "$DAT"
```

Code 0 confirms exclusion; code 2 means the bound does not cut, and code 1 signals an impossible or inconsistent check. The reader does not launch any solver. A file change triggers a new review of the data and assumptions.

Maintain the public rejection. A traceable correction requires a documented input power law for the concerned drive, including identity, units, domain, control points, and distinct fingerprint. A selected efficiency or the maximum capacity of a drive does not allow reconstruction of this law. The [derived case](commandes135.md) remains a sensitivity study. No threshold change is proposed.

Data [GasLib-135](https://gaslib.zib.de/download/testData/GasLib-135-v1-20211130.zip), project BMWi 0328006, © 2013 FAU Erlangen-Nuremberg, HU Berlin, LU Hannover, TU Darmstadt, University Duisburg-Essen, WIAS Berlin, Zuse Institute Berlin. [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). Pfetsch et al. (2012), *Validation of Nominations in Gas Network Optimization: Models, Methods, and Solutions*, ZIB-Report 12-41.
