# Rapid nitrogen expansion-what effect does steel cooling have?

On SINTEF test 11, the calculation with thermal exchange and finite wall capacity recovers the **42 observed passages**. It predicts no passage in the other 13 windows. The mean absolute delay error drops from 0.994 ms for the [adiabatic benchmark with constant friction](../paroi_reelle/README.md) to **0.352 ms**. At PT213, the 15 bar drop erroneously predicted by this benchmark disappears. The calculation using variable friction alone degrades the result.

This external benchmark describes the first trajectory in a single tube. The [branching network model](../../rupture40/README.md) relies on different assumptions. No rupture measurement on either branch links these two experiments. The [motor rejection](../../README.md) remains in force.

![Error after the first 2 bar passage on each reached path](pressions.svg)

## Compare times and pressures

The [first test](protocole.en.md) preserves the 55 pairs of [position and pressure drop](../trajet/README.md). Five levels, from 2 to 20 bar, are followed on eleven paths. Each delay starts at the crossing of the same level at PT201. A censored observation means the level was not reached before the window ended. The average over 55 bounds the delays by this window. It thus includes thirteen zero differences if neither signal crosses the threshold. The average over 42 is also provided.

| Calculation over 2,048 cells | Passages recovered | Predicted only | Error on 42 (ms) | Error capped on 55 (ms) |
|---|---:|---:|---:|---:|
| Darcy 0.010 without heat exchange | 42 | 1 | 0.994 | 0.958 |
| Smooth tube, no heat exchange | 42 | 2 | 1.324 | 1.907 |
| Assumed roughness, no heat exchange | 42 | 2 | 1.235 | 1.607 |
| Same roughness, metal at imposed temperature | 42 | 0 | 0.351 | 0.268 |
| Same roughness, 32 layers of steel | 42 | 0 | 0.352 | 0.269 |

The [second test](controle.en.md) was defined after reviewing the first result. It imposes a single temporal origin to all paths and all levels. It compares the relative drop of each path's pressure with respect to the median between −45 and −5 ms. The time offset between the simulation clock and the test clock arises solely from the first passage from 2 bar to PT201, approximately −78 µs. The 186,714 samples of PT206 to PT216 include the period preceding the arrival of the wave. After the first observed passage of 2 bar on each path, 118,833 samples remain. PT216 does not exceed this threshold. All samples are equally weighted.

| Hypothesis with 2,048 cells | Mean absolute error over the entire window (bar) | Pressure after arrival (bar) | Errors exceeding 1.2 bar over the entire window |
|---|---:|---:|---:|
| Darcy 0.010 without heat exchange | 0.596 | 0.925 | 38 195 |
| Assumed roughness, no heat exchange | 0.842 | 1.311 | 65 799 |
| Same roughness, metal at imposed temperature | 0.144 | 0.214 | 0 |
| Same roughness, 32 layers of steel | 0.141 | 0.211 | 0 |

At PT207 after arrival, errors decrease from 0.446 bar to 0.603 bar with imposed temperature, then to 0.451 bar with finite capacity. The last calculation improves nine out of ten paths. The maximum instantaneous deviation reaches 0.863 bar across all paths combined. The reference of 1.2 bar adds two uncertainty amplitudes of 0.6 bar. It has no associated confidence level. The temporal samples are correlated. These tests use identical measurements, including for variants decided during the work.

[Passages and balances](resultats.json) · [Chronological data per sensor](courbes.json) · [Finite wall](acier.json)

## Model and calculation

The [primary source](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=4) provides the metal properties, geometry, and average surface roughness. The SINTEF [spreadsheet](https://zenodo.org/records/3928227) by Munkejord et al. (2020, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)) provides positions at 10 °C and raw data series. The initial benchmark initialized at 5.13 MPa absolute and 283.15 K preserves sonic expansion, geometry at 10 °C, and the integrator from the [reference HEOS](../paroi_reelle/README.md). The [program](thermique.py) constructs a temporary copy of its C++ code after verifying its fingerprint. Each local half-step of friction also receives the wall energy term. The transport table interpolates bilinearly temperature, dynamic viscosity, constant-pressure specific heat, and Prandtl number. Among the 8,192 thermodynamic cell centers, the relative error compared to CoolProp is below 0.0002. This point check does not bound the entire table.

For the [local friction](transfert.hpp), with $Re=|ρv|D/μ$, the product $f Re$ amounts to 64 up to 2 300. Beyond 4 000, the [Haaland law](https://engineering.purdue.edu/~wassgren/teaching/ME30900/NotesAndReading/PipeFlows_PipeSystems_LectureNotes.pdf#page=2) is used. Between these values, the two products are continuously weighted by a linear ramp. The two assumptions for equivalent sand roughness are 0 and 0.25 µm. The surface measurement $R_a$ between 0.2 and 0.3 µm does not provide this equivalence. The kinetic energy loss due to friction heats the gas at constant total energy. Convection alters its total energy.

For $Re>10^4$, the thermal variant uses the recovery temperature and the Colburn correlation described in equations 2.55 and 2.63 of the [City University study](https://openaccess.city.ac.uk/id/eprint/7934/1/Modelling_of_linebreak_in_high-pressure_gas_pipes.pdf#page=78). The recovery factor is fixed at 0.89. Properties are evaluated in the gas cell, approximating those of the film. The turbulent convective term is zero below the threshold. These assumptions of quasi-steady heat transfer near a sonic expansion remain exploratory.

```text
T_rec = T + 0,89 v²/(2 cp)
St = 0,023 Re^(−1/5) Pr^(−2/3)
h = St cp |ρv|
source d’énergie volumique = (4/D) h (T_paroi − T_rec)
```

The [third control](paroi.en.md) replaces the imposed temperature with [radial conduction](acier.hpp) in a 3.75 mm steel layer. The volumetric density is 8 000 kg/m³, thermal conductivity is 15 W/(m K), and specific heat is 500 J/(kg K). The annular volumes exchange through common cylindrical surfaces. Inside, the resistance of half a cell is added to that of the film. The external flow is zero. Explicit integration rejects a half-step if the cumulative conductances multiplied by its duration exceed the layer's capacity. Heat exchange at the boundary enters the gas with the opposite sign to that of the steel.

| Gas cells | Steel layers | Heat received by the gas (kJ) | Maximum cooling of the inner layer (K) | Error upon arrival (bar) |
|---:|---:|---:|---:|---:|
| 1 024 | 8 | 51.120 | 6.04 | 0.21380 |
| 1 024 | 16 | 51.369 | 6.73 | 0.21167 |
| 2 048 | 16 | 51.372 | 6.79 | 0.21127 |
| 2 048 | 32 | 51.433 | 7.20 | 0.21074 |

Over the four calculations, the gas and steel balance defect remains below 4 × 10⁻⁸ J. Doubling the number of layers changes the maximum cooling from 0.41 K to 2 048 cells. Thus, pressure agreement neither validates the thermal field nor the leakage flow rate. A separate verification is required for heat transfer at another opening, at methane, in a mixture, or at a reflected wave.

## Reproduce

In this directory, reinstall Python 3.12, NumPy, and CoolProp 8.1.0, as well as g++ from the [previous benchmark](../paroi_reelle/README.md#replay). Define `ESSAI11` as the absolute path of the [verified spreadsheet](../../azote/README.md). Quick tests verify mass balance identities and negative cases on recorded proofs. The following three programs recalculate the results. The last digits depend on the platform.

```sh
set -eu
export OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 MKL_NUM_THREADS=1
python3 -B -m unittest -v test_thermique.py
out=$(mktemp -d)
python3 -B thermique.py > "$out/resultats.json"
python3 -B courbes.py "$ESSAI11" > "$out/courbes.json"
python3 -B acier.py "$ESSAI11" > "$out/acier.json"
python3 -B figure.py > "$out/pressions.svg"
cmp pressions.svg "$out/pressions.svg"
for fichier in resultats courbes acier
do
  cmp "$fichier.json" "$out/$fichier.json"
done
```
