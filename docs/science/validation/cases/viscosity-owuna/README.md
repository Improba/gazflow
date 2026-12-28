# Viscosity of methane-hydrogen mixtures (V2)

The 15 points come from Tables 6 to 10 of Owuna et al. (2024). Capillary viscometer-measured properties are expressed in Pa·s. Mole fractions, temperatures, and absolute pressures are taken as published, with conversion of MPa to Pa. The points cover 0, 10, 19.97, 50.19, and 100% H₂, 273 to 324 K, and 10.7 to 247.5 bar. Article: Owuna, Chapoy, Ahmadi, and Burgass, *Viscosity of Hydrogen and Methane Blends: Experimental and Modelling Investigations*, International Journal of Thermophysics 45, Article 119 (2024), CC BY 4.0. [Article and tables](https://doi.org/10.1007/s10765-024-03394-4)

The comparison associates the expanded experimental uncertainty of each point with the dispersion of the correlation. For the three mixtures, the relative term is the AARD published by the LJ correlation. For methane control, it comes from the LGE dispersion. For pure hydrogen control, it corresponds to the largest dispersion reported for the three studied mixtures.

| Points in order of identifier | Expanded uncertainties, µPa·s | Relative dispersion |
|---|---|---|
| 01, 02, 03 | 0.44 / 0.59 / 0.49 | 2.7 % |
| 04, 05, 06 | 0.50 / 0.60 / 0.50 | 2.39 % |
| 07, 08, 09 | 0.64 / 0.69 / 0.78 | 3.15 % |
| 10, 11, 12 | 0.41 / 0.46 / 0.47 | 3.87 % |
| 13, 14, 15 | 0.27 / 0.28 / 0.29 | 3.87 % |

The threshold per point in Pa·s is the sum of the expanded uncertainty converted and the experimental viscosity multiplied by the relative dispersion. The field `absolute_tolerance` contains this total threshold and `relative_tolerance` is zero. Thus, the harness and the Rust test compare the same threshold. [Correlation LGE](https://doi.org/10.2118/1340-PA)

GazFlow computes the density using GERG and injects the result into LGE or the Galliéro fluid approximation. The maximum relative deviation observed across the fifteen points is 4.04 %. Since the addition of the continuous transition between LGE and Lennard–Jones for less than 1 % H₂, this result has remained unchanged: pure methane remains in the LGE regime and all measured mixtures contain at least 10 % H₂. The case does not qualify hydrogen traces, the transition range, nor the species added by Svehla (1962) and Chung et al. (1988). It also does not qualify high CO₂ content mixtures, two-phase states, or composition and temperature ranges absent from the measurements. [Integration test](../../../../../back/crates/gazflow-core/tests/gas_transport.rs)
