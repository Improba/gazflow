# Hydrogen, pressure, and inventory on the TransHyDE scenarios

**Two local checks, two different input sets.** The first masks a pressure and imposes the flow rate. The second provides pressures and temperatures to examine the gas inventory only. Both use published results from SIMONE, without access to the software. The scenarios provide neither the complete geometry nor a comparable computation time. These exploratory checks do not qualify either R08 nor R18.

[Kuzyaka et al., Next Energy 12, 100629, 2026](https://doi.org/10.1016/j.nxener.2026.100629). The coverage of [Annexes A](https://ars.els-cdn.com/content/image/1-s2.0-S2949821X26001195-mmc1.xlsx) [and B](https://ars.els-cdn.com/content/image/1-s2.0-S2949821X26001195-mmc2.xlsx) identifies the five scenarios. In B, sheets Case_1 to Case_5 provide the object, magnitude, value, unit, and tool. The [reader](lecture.py) and [source controls](comparaison.py) verify the workbook fingerprints, units, and both ends of each pipe by comparison with published pressures and pressure drops. Pressures in barg are converted to absolute Pa, assuming an atmosphere of 1.01325 bar.

## Second node pressure

The [preparation](pression.py) uses case 3 to determine a per-pipe resistance. The [Rust calculation](../../../../back/crates/gazflow-core/examples/transhyde_pressure.rs) calls `PipeCell::residual` on a horizontal isothermal pipe at 283.15 K. Both scenarios declare Nikuradze. In the [momentum equation](../../model/02-pipe.md), a constant friction is assumed. The benchmark fixes the Darcy factor at 0.01, the diameter at 1 m, and uses equivalent length as the sole adjustment parameter. The signed pressure loss is proportional to `L · |ṁ| · ṁ`. The common factor of 1/100 applied to energy flows cancels out between calibration and prediction. This internal variable does not represent a physical conversion of MW into kg/s.

In case 2, the program receives the signed flow rate and the first pressure, then searches for the second pressure between 1 and 150 bar absolute via dichotomy. The target pressure remains outside the Rust program. The second node may be upstream. The inputs have already been used for inventory balance checks. The test remains retrospective. [Report](comparaison-pression.json) · [Counter-check](controle_pression.py)

<!-- chiffres:pression -->
| Calculation | Pipes | Median (Pa) | 95th percentile (Pa) | Maximum (Pa) |
|---|---:|---:|---:|---:|
| All included pipes, GazFlow | 826 | 0.202 | 1.686 | 908.464 |
| All included pipes, Unchanged pressure drop | 826 | 2054.405 | 65569.687 | 1791383.553 |
| Flow change ≥ 10%, GazFlow | 431 | 0.209 | 2.696 | 908.464 |
| Flow change ≥ 10%, Unchanged pressure drop | 431 | 3238.678 | 84310.150 | 1791383.553 |

Of 1691 pipes, 865 were excluded before solving. All attempted solves succeeded. Flow reversed in 82 pipes.
<!-- fin:pression -->

Identification thresholds and exclusion counts are listed in the [protocol](protocole.md). Among 619 pipes, the error does not exceed one single-precision representation step of the target pressure. The median is at the scale of the file rounding. These observations do not measure the physical accuracy of a sensor or the network.

## Two-half-volume inventory

The [first run](resultats.json) uses the pressure representative of steady-state properties. The [next run](ports.py), decided after reviewing the results, calls for [GazFlow linepack calculation](../../../../back/crates/gazflow-core/examples/transhyde_stock.rs) on a 1 m³ cell. Both densities are evaluated separately at the ends and passed to [PipeHistory::linepack_kg](../../../../back/crates/gazflow-core/src/transient/pipe.rs). This experiment imposes the published temperatures. It does not simulate the thermal profile along the pipe.

For each pipe, the calculated inventory is the SIMONE reference case inventory multiplied by the ratio of the cell mass between scenario and reference. This ratio assumes unchanged volume and normal basis. The target inventory appears only in notation. Results pertain to relative variations. Absolute and relative maxima may concern different pipes.

<!-- chiffres:stock -->
| Reference model and case | Test case | Pipes | Maximum relative error (%) | Maximum absolute error (Nm³) |
|---|---:|---:|---:|---:|
| GERG-2008, case 3 | 2 | 1691 | 0.00003438 | 0.4743 |
| GERG-2008, case 3 | 5 | 1691 | 0.00027526 | 0.8148 |
| Papay, case 1 | 4 | 1691 | 55.55555169 | 98695.4418 |
<!-- fin:stock -->

[GERG Report](comparaison-ports.json) · [Papay Report](comparaison-papay.json) · [Independent GERG Check](controle_ports.py) · [Papay Critical Constants](https://coolprop.org/fluid_properties/fluids/Hydrogen.html)

* **Influence of temperature.** By imposing 10 °C everywhere, the deviation of the CS14-CSO^CS14-CVO segment reaches 14.24% in case 2. SIMONE reports 106.85 °C at one end and 10 °C at the other. With these two temperatures, the deviation drops below 0.00001 Nm³.
* **Conserved difference between 2030 and 2045.** On X-0600^TPP-0100, the lines 31726 to 31730 from case 1 and lines 21633 to 21637 from case 4 suggest a change in cross-section. The [diagnostic](section.py) compares the energy flow rate divided by velocity, the calorific value, and the volumetric mass density, at constant conversion. It finds a cross-section ratio of 2.25 without using linepacks. This is the only deviation above 1 % on the 1 450 segments with at least 1 MW and 0.01 m/s in absolute value in both cases. A diameter multiplied by 1.5 at constant length is compatible with these [indices](section.json). The actual geometry remains to be verified. The Papay result preserves this pipe.

## Replay

The reports originate from the `fe2a512` kernel. Check for a new version from the repository root using the prepared backend image, the [shared quota](../../../testing/cpu-budget.md), and the two XLSX editor files in `docs/temp/transhyde` (a git-ignored folder, absent in a fresh clone: these files must be provided by the user), under their original names. The [script](rejouer.sh) creates a new subfolder, compiles the examples from the current copy, and runs them twice. It compares outputs between runs, performs independent checks, and compares the five reports against versioned files. A platform change may affect the last digits. Examine all differences before modifying a reference.

```bash
python3 -B scripts/cpu/budget.py --threads 1 -- bash /app/docs/science/validation/transhyde/rejouer.sh /app/docs/temp/transhyde
```
