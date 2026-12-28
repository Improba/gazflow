# Triangular network of Osiadacz

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

A. J. Osiadacz, *Simulation and Analysis of Gas Networks*, E. & F. N. Spon, London, 1987, ISBN 0-419-12480-2. The consulted notices provide the book reference and a limited preview. The original values and a time series usable for this case were not found in these accesses. [Open Library notice](https://openlibrary.org/books/OL15035571M/Simulation_and_analysis_of_gas_networks) · [Preview of the American edition](https://books.google.com/books/about/Simulation_and_Analysis_of_Gas_Networks.html?id=cMxTAAAAMAAJ)

The [replay against curves attributed to SIMONE](simone.md) compares 343 points per configuration over 24 h. The linepack depends on pseudo-critical parameters, not provided in the original record. Preserve the partial reference V4 and the results of the two hypotheses.

## Published reproduction by Pambour et al.

The Pambour, Bolado-Lavin, and Dijkema model compares its pressures against the results attributed to Osiadacz, Ke and Ti, and to SIMONE. Figure 4 and Tables 4 and 5 provide the parameters below for the Pambour reproduction. [Pambour et al., §4.1](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=12)

| Pipe | Diameter (m) | Length (km) |
| --- | ---: | ---: |
| 1 → 3 | 0.600 | 80 |
| 1 → 2 | 0.600 | 90 |
| 2 → 3 | 0.600 | 100 |

Inlet 1 is maintained at 50 bar. The calculation starts from a steady-state state with withdrawals of 20 and 40 Sm³/s at nodes 2 and 3, respectively. Figure 5 shows the profiles over a 24-hour period. Table 5 specifies 273.15 K and 1.01325 bar as reference conditions for volumes, a relative density of 0.6, and a gas temperature of 278 K. The model parameters include one mesh cell per pipe, a time step of 180 s, and a roughness of 0.012 mm. The article attributes to Osiadacz ten mesh cells per pipe and a constant friction factor of 0.012. [Pambour et al., §4.1, Tables 4 and 5, and Notes 9–11](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=12)

The withdrawals in Figure 5 follow linear segments between 0, 4, 12, 20, and 24 hours. The values are respectively 20, 30, 10, 30, and 20 Sm³/s at node 2, and 40, 50, 30, 50, and 40 Sm³/s at node 3. [Pambour et al., Figure 5](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=13)

[`reference-input.json`](reference-input.json) provides for L6 the geometry, model, time step, and interpolation of Pambour's conditions. The topology follows the orientation specified in Table 4. A common datum is set to zero for the horizontal pipelines referenced in §4.1, prior to the study of inclinations in §4.2. The pressures in bar used in the state equations are absolute values. The withdrawals remain positive and are expressed in standard volume. In terms of mass flow rate, `ṁ = −ρₙ Q` must be applied at the withdrawal boundaries. [Pambour et al., §3.1, §4.1 to §4.2, and Equation (A.3)](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf)

## Closures and data required for replay V4

- **Pambour.** The §4.1 uses the isothermal STE system from §3.2, which preserves accumulation in continuity and neglects local and convective inertia in the momentum equation. The pressure drop is based on flow rates, compressibility, and friction averaged per pipe segment. Equation (10) describes the Papay EOS, which requires `p_c` and `T_c`. Table 5 indicates the relative density of 0.6 and the standard state, without specifying the two critical parameters or providing composition or correlation that determines them. The standard volumetric mass `ρₙ` and specific heat capacity `R` used in equations (A.1) and (A.3) are also not quantified. §3.1 presents the Colebrook-White (6), Hofer's approximation (8), and efficiency correction (9). §4.1 provides the roughness but does not specify the choice between the two laws or the value of efficiency. [Pambour et al., §3.1, §3.2, Table 5 and Appendix A](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf)
- **Osiadacz.** Notes 9 and 10 assign 10 segments per pipe and a constant Darcy factor of 0.012 to the Osiadacz curves. §4.1 suggests that friction and compressibility treatment account for part of the discrepancy, without specifying the compressibility law, its parameters, or the original integration step. The 180 s step from Table 5 belongs to the Pambour reproduction. The Osiadacz book remains the reference source for these parameters. [Pambour et al., §4.1 and Notes 9 and 10](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=11)
- **SIMONE.** Figures 6 to 8 allow independent graphical readings. §4.1 does not document the version or closures used for these curves. [Pambour et al., §4.1](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=11)

## Extraction of pressures from Figure 6

[`figure-6-osiadacz.csv`](figure-6-osiadacz.csv) contains 49 time points spaced at 30-minute intervals and the pressures in bar for nodes 2 and 3. [The extraction script](extract_figure_6.py) selects the two red dashed curves identified by the legend "Osiadacz", then reads the start and end points of their 48 Bézier segments. It scales the abscissa from 0 to 24 h and the ordinate across seven grid lines ranging from 50 to 47 bar. At a rendering resolution of 180 dpi, the 3 bar occupy approximately 374 pixels. One pixel corresponds to approximately 0.008 bar. The CSV is rounded to the nearest hundredth of a bar, and its graphical reading tolerance is ±0.01 bar. It neither quantifies the discrepancy between the reproduced version in the original publication nor establishes a validation threshold with GazFlow. [Pambour et al., figure 6, p. 684 of the journal](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=14)

```bash
python3 extract_figure_6.py pambour.pdf > figure-6-osiadacz.csv
```

The script uses PyMuPDF 1.21.1. The university PDF used had a SHA-256 hash of `27e9412fd28c529505a9ad1f184809687647f242a53a8d66126bd644c54ca9ee`.

On these same 49 time points, the pressure assigned to Osiadacz differs from that of the Pambour model by up to 0.40 bar at node 2 (6 h) and up to 0.44 bar at node 3 (22 h). These differences are computed from the published curves and are used to characterize discrepancies, without establishing a validation threshold. [Pambour et al., figure 6](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=14)

## Flow rates from Pambour and SIMONE

[`figures-7-8-pambour-simone.csv`](figures-7-8-pambour-simone.csv) preserves 13 time points spaced every 2 hours. For each source, figure 7a provides the **average flow rate along each pipe**, and figure 8a shows the injected flow rate at node 1. The columns `pambour_*` follow the solid lines of the authors' model. The columns `simone_*` follow the mixed lines of SIMONE. The measurements are in Sm³/s. Section 4.1 specifies that Osiadacz did not provide these results. [Pambour et al., figures 7a and 8a](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=14)

A range of 60 Sm³/s occupies approximately 372 pixels at 180 dpi, equivalent to 0.162 Sm³/s per pixel. Values are rounded to 0.1 Sm³/s, with a graphical reading tolerance of ±0.3 Sm³/s. The retained peaks occur within one second of the nominal hours. The pipe flow curves are compared only to average flows over pipes in L6.

```bash
python3 extract_figures_7_8.py pambour.pdf > figures-7-8-pambour-simone.csv
```

The institutional repository distributes the publisher's version under Taverne. This record preserves the numerical data, units, sources, and extractor. The PDF and figures remain accessible through the institutional repository. [University notice and access conditions](https://research.rug.nl/en/publications/an-integrated-transient-model-for-simulating-the-operation-of-nat/)

This scenario remains a **partial reference V4** in the matrix. L6 has published inputs and graphical controls, but qualification awaits closure and documented mass balances. The input file remains outside the harness of executable cases.

## Reproduction of Hafsi, Ayed and Elaoud

Section 4.2 reuses the triangular geometry and provides parameters for its own linear state equation. Equations (1) and (2) use Darcy friction. The temperature is 278 K, the molar mass is 16.04 g/mol, and the density for volume withdrawals conversion is 0.7096 kg/m³. The printed friction coefficient is 0.001. The compressibility parameters are α = −1.9025 × 10⁻⁸ Pa⁻¹ and β = 0.9929 for Z(p) = αp + β. [Hafsi, Ayed and Elaoud, equations (1) and (2), section 4.2, tables 1 and 2, figures 5 to 7](https://www.scientificbulletin.upb.ro/static/pdfs/rez387_675315.pdf)

At equilibrium, the integral of p/Z(p) between downstream and upstream pressures equals λRLṁ|ṁ|T/(2D A²), with R as the specific gas constant. For three pipes of identical diameter and friction, the sum of losses around the loop determines the flow distribution. With the two published withdrawals (14.192 and 28.384 kg/s), the independent calculation yields 22.40908, 20.16692, and 5.97492 kg/s in pipes 1, 2, and 3, respectively. The maximum deviation from table 2 is 0.000485 kg/s. The balance of this table itself shows deviations of 0.0003 and 0.0006 kg/s at the outputs.

| Pressure at t = 0 | Value derived from equation (2) and the printed λ | Red curve from the authors | Difference |
|---|---:|---:|---:|
| Node 2 | 49.9012 bar | 48.99 bar | +0.91 bar |
| Node 3 | 49.8915 bar | 48.91 bar | +0.98 bar |

The retained reading uncertainty is ±0.04 bar. At 120 dpi, a vertical pixel represents approximately 0.010 to 0.013 bar. The selection covers three columns and accounts for line thickness. The legend covers the curve at node 2 at 14 h, resulting in an empty case. The printed parameters fail the pressure control at the initial state. The cause of the discrepancy remains open. The flow rates from the table remain a distinct check. [Copy of figures 6 and 7](hafsi-figures-6-7.csv) · [Reproducible calculation and extraction](check_hafsi.py)
