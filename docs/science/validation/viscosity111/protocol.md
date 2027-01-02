# Lot 111. Pure normal hydrogen viscosity

## Decision and hypothesis

Freeze before calculating the new predictions. Can a user requesting a
pure normal H₂ property reduce the viscosity bias seen in
[lot 107](../viscosity107/README.md) at the same GERG-2008 density?
An error in viscosity affects the inferred Reynolds number at fixed
mass flux and diameter. Compare the explicit candidate with the existing
Lennard-Jones selection. Keep the latter as the default. Do not fit,
adjust a threshold, interpolate, smooth across compositions or substitute
a model on failure.

Use Muzny, Huber and Kazakov (2013), [equations 3 to 7 and 9,
Tables 2 to 4](https://tsapps.nist.gov/publication/get_pdf.cfm?pub_id=912625)
([DOI](https://doi.org/10.1021/je301273j)), with the
[2022 erratum](https://tsapps.nist.gov/publication/get_pdf.cfm?pub_id=934278)
([DOI](https://doi.org/10.1021/acs.jced.2c00523)). Apply all three
corrections, including the stated historical Avogadro constant,
inverse powers of reduced temperature and revised density scale.
The public property accepts only an exact pure hydrogen composition
(assumed normal spin mixture), 200 to 400 K inclusive and positive
mass density up to 25 kg/m³ inclusive. This restricted gas range brackets
the laboratory states and avoids critical conditions. The caller must
supply consistent EOS density within the source pressure range
(up to 200 MPa). No pressure is inferred by this property.

## Controls

1. **Formula verification.** The private calculation must reproduce all
   three erratum checks at 40 K. Densities 0, 50 and 100 kg/m³ give
   1.9772, 5.9905 and 49.034 µPa·s respectively. Use half a unit in the
   last printed place as absolute tolerance. These checks exercise the
   formula outside the narrower public API. They provide no additional
   laboratory evidence.
2. **Trigger.** Use the [lot 107 measurements](../viscosity107/measurements.csv)
   and [published provenance and conventions](../viscosity107/protocol.md)
   unchanged. Score all 18 Table 10 unstarred hydrogen measurements.
   Verify rejection of all 18 Table 12 mixture states by the candidate.
   Check that the ordinary selector still uses Lennard-Jones in both cohorts.
3. **Transfer.** Use a separate capillary experiment, F. J. Owuna,
   A. Chapoy, P. Ahmadi and R. Burgass, *Viscosity of Hydrogen and Methane
   Blends: Experimental and Modelling Investigations*, International
   Journal of Thermophysics 45, 119 (2024), [Table 6, pp. 10 and 11](https://pure.hw.ac.uk/ws/portalfiles/portal/139400298/10765_2024_Article_3394.pdf),
   [DOI](https://doi.org/10.1007/s10765-024-03394-4). © The authors 2024,
   [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
   Exclude all states already in the [existing Owuna case](../cases/viscosity-owuna/case.json).
   At each of the six temperatures take the remaining lowest and highest
   pressures to stress density variation. The [12-row extract](owuna.csv)
   retains printed temperature, pressure, experimental viscosity and
   expanded uncertainty, adding row IDs and one-based source indices.
   Exclude calculated viscosities and densities. This sample extends to
   colder and higher pressure states. It is independent of Betken and
   postdates the correlation. The paper includes model comparisons, so
   the selection is prospective for this implementation only.

## Scoring and limits

Treat the reported pure gases as normal H₂. No spin composition or
impurity correction is applied. Use actual tabulated temperatures (K),
absolute pressures (MPa × 10⁶ to Pa) and direct GERG-2008 density in
kg/m³ for both models. Retain every scored state. Calculate signed
predicted minus measured viscosity in µPa·s, its percentage of measured
viscosity, its ratio to the reported expanded uncertainty U (k = 2)
and the Reynolds number change in percent, 100 × (measured / predicted − 1).
Agreement requires absolute error ≤ U before rounding, without adding
model dispersion. Per series and model, report agreement count, mean
signed error, mean absolute relative error and worst absolute deviations.
Predict lower mean absolute relative error and at least as many agreements
in **each** series. Only full coverage qualifies as agreement at every
sampled state. Report misses separately even if the prediction improves.

A failed formula check, invalid output, omitted row, unexpected model
selection or accepted out-of-domain input is a software failure.
Laboratory disagreements are results to preserve. Shared calibration,
data reduction and density assumptions limit inference. These tests
cannot qualify mixtures, pipe losses, controls or network performance.

Frozen input SHA-256 values

- Lot 107 `bb6d0fb36d1ce3addad99462fcc271453920a4e36dd88a1bed868653a0e585d8`
- Owuna `8860ae16e34aca98dfa6cc773e95b610e7ac7920fdab8e5b6c4f7d12b6012e2f`
