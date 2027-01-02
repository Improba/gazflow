# 108. Independent binary density comparison, protocol before computation

At prescribed pressure, temperature and composition, how far does the
inventory inferred with direct GazFlow GERG-2008 depart from laboratory
density times volume? Test whether one observation from
[C01](../h2-binary-thermophysics/README.md) transfers to another laboratory
sample. **Prediction** for the 96 points up to and including 12 MPa,
no absolute discrepancy exceeds the corresponding published expanded
uncertainty. A single exceedance refutes this sample prediction. The
uncertainties differ sharply between studies. Keep every result above
12 MPa as a separate diagnostic, without assuming the previous exceedance
rate transfers. Neither outcome sets a physical tolerance.

## Experimental source and reuse

F. J. Owuna, A. Chapoy, P. Ahmadi and R. Burgass, *International Journal
of Hydrogen Energy* 68 (2024), 979–997,
[DOI 10.1016/j.ijhydene.2024.04.244](https://doi.org/10.1016/j.ijhydene.2024.04.244).
© 2024 the authors, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
[owuna.csv](owuna.csv) is a numeric extract under the same license from
the [university PDF](https://pure.hw.ac.uk/ws/portalfiles/portal/130166447/1-s2.0-S0360319924015428-main.pdf).
We added column names, table numbers, one-based row numbers and the
hydrogen mole fraction from each table heading. We retained the first
four quantities at printed precision, including near repeats and
continuations, and excluded calculated properties and model comparisons.

| Table | H₂ mole fraction | CH₄ mole fraction | Rows |
|---|---:|---:|---:|
| 10 | 0.0532 | 0.9468 | 80 |
| 11 | 0.0858 | 0.9142 | 91 |
| 12 | 0.2031 | 0.7969 | 134 |

The authors measured these binary densities with a vibrating tube after
gravimetric preparation. The experiment postdates GERG-2008. Its authors
compare other models including one with a modified binary pair. Those
predictions are excluded from the reference. These data are distinct
from the Hernández-Gómez densities in C01 and the
[Owuna viscosity measurements](../cases/viscosity-owuna/README.md).
They are new to this comparison at GazFlow revision `cfe92867`. The paper
and measurements were inspected before this protocol, without computing
GazFlow densities or adjusting parameters. Shared apparatus and mixture
preparation preclude treating all rows as independent statistical trials.

To reproduce the extract with Python 3 and Poppler (24.02.0 used), run
from this directory with the downloaded PDF as argument. The
[extractor](extract.py) checks the source SHA-256, headings and counts.

```sh
python3 -B extract.py /path/to/1-s2.0-S0360319924015428-main.pdf | cmp - owuna.csv
sha256sum owuna.csv
# da68093e602e36ef41eccbe6d793159aab240bfd93a1eebfe3c340f893865731
```

Use absolute pressure as implied by Eq. 6. Reconstructing it with the
published Z, temperature and mass density converted to molar density
using 16.04246 and 2.01588 g/mol for CH₄ and H₂ gives a maximum difference
below 0.014 MPa. This checks units and the pressure convention within the
paper's 0.02 MPa pressure uncertainty. Z derives from the same measurements.

## Uncertainty caveat

Use the reported Uc(ρ) in kg/m³ directly (k = 2). Section 3.3 includes
calibration, measurement, composition and repeatability terms. Do not
add the 0.03 K and 0.02 MPa terms again. There is an unresolved conflict.
Taken literally, Eq. 7 and the stated CO₂-based systematic term of
1.21 kg/m³ imply Uc ≥ 2.42 kg/m³. **291 of 305** published values are
smaller, with a minimum of 0.75 kg/m³. Preserve all printed values.
An exceedance count describes the table only. It cannot certify coverage,
a model accuracy class or a measurement uncertainty budget.

## Frozen calculation and checks

Use the public [GERG adapter](../../../../back/crates/gazflow-core/src/gas/eos/gerg.rs)
directly on each printed state, converting MPa to Pa by multiplication
by 10⁶. Temperature is in K. Methane is the mole fraction complement.
Require the frozen input digest, all rows, positive finite densities
and the expected coordinate range. Any failure makes the comparison
incomplete. Keep the software checks separate from the sample prediction.

For every row compute d = calculated − measured in kg/m³ and
r = 100 d / measured in percent. Report arithmetic mean r,
nearest-rank p95 of |r| (rank rounded upwards), maxima of |r| and |d|,
maximum |d| / Uc and count of |d| > Uc. Use equal weight per observation,
overall, by mixture and by pressure. Preserve C01's cuts at 5 and 12 MPa
and split the last interval at the GERG normal coordinate limit of
35 MPa. In ascending order, the four right-closed intervals contain
37, 59, 114 and 95 rows. All temperatures are in the normal range.
Identify the worst states and scale density differences to kg per
1,000 m³ of uniform gas at actual conditions, alongside experimental
uncertainty. No transient, operating margin, flow, acoustic or field
measurement is available here.
