# C01 · Volumetric density and wave speed of CH₄/H₂ mixtures

GazFlow GERG-2008 and the C++ GERG from NIST agree on the 400 measurements of this benchmark. The binary Beckmüller model used by CoolProp reduces the number of acoustic deviations exceeding the measurement uncertainty on these nine states. The worst acoustic deviation increases and the volumetric density results are contrasted across domains. The core calculation preserves GERG-2008.

## Sources and domains

| Series | States | Domain covered by measurements | Expanded uncertainty |
|---|---:|---|---|
| Hernández-Gómez et al., gas volumetric density | 391 | 240.067–349.952 K, 0.999–19.940 MPa absolute, 5.009 %, 9.997 % and 50.032 % molar of H₂ | 0.029–0.142 kg/m³, levels at 95 % imported from the ThermoML file |
| Lozano-Martín et al., adiabatic wave speed | 9 | 300 K, 0.43980–9.17651 MPa absolute, 5.0086 %, 9.9966 % and 50.0322 % molar of H₂ | 220 ppm at k = 2 in the paper, corresponding to 0.09960–0.14015 m/s |

The 391 densities come from the ThermoML JSON file. The extraction verifies components and phase, converts absolute kPa to Pa, and takes the methane molar fraction complement. The nine wave speeds are derived from the review points near 0.5, 5 and 9 MPa at 300 K in Tables 5 to 7. The exact fractions and their uncertainties originate from Table 1. The manifest freezes the fingerprints of both source files, both extractions, and the assembled corpus. NIST provides the ThermoML archive in public access. The UVa repository flags the manuscript as open access. The script downloads these originals into a local cache. [Archive ThermoML, DOI 10.18434/mds2-2422](https://catalog.data.gov/dataset/thermoml-data-archive) · [Density, DOI 10.1021/acs.jced.7b01125](https://trc.nist.gov/ThermoML/10.1021/acs.jced.7b01125.html) · [Acoustic manuscript, DOI 10.1016/j.ijhydene.2019.12.012](https://uvadoc.uva.es/server/api/core/bitstreams/98e7891d-b582-48a6-9f90-9fbf0a4a3f4c/content) · [Manifest](sources.json)

The ThermoML file indicates a combined uncertainty at 95 %. The density paper distinguishes the measurement uncertainty of volumetric density (Equation 4) from an overall expanded uncertainty including temperature, pressure, and composition (Equation 5). For example, the first measurement is 220.394 kg/m³. ThermoML assigns 0.067 kg/m³, while Table 5 of the paper gives 0.048 kg/m³ for the measurement-specific uncertainty. The calculation directly uses the ThermoML value. The paper also states U(T) ≤ 4 mK, U(p) < 5 kPa, and a molar uncertainty below 0.0004. In the acoustic study, the 220 ppm budget includes contributions from pressure, temperature, and composition, with U(p) ranging from 0.24 to 1.7 kPa and U(T) < 4.6 mK. Input contributions are not added a second time to the published uncertainties. [Density paper, §2.4 and Tables 4 to 7](https://uvadoc.uva.es/bitstream/handle/10324/64593/2018_JCED_63_repository.pdf?isAllowed=y&sequence=1) · [Acoustic paper, §2 and Table 4](https://uvadoc.uva.es/server/api/core/bitstreams/98e7891d-b582-48a6-9f90-9fbf0a4a3f4c/content)

## Results

Bias is the mean of signed deviations (calculation − measurement) divided by the measurement. The p95 uses the upper integer rank of absolute relative deviations. The "out-of-U" counter compares the absolute value of the deviation to the published expanded uncertainty. It does not cover the model uncertainty nor a decision on acceptance. The report includes signed and absolute values in SI and as percentages, grouped by mixture, pressure, temperature, and their combination.

| Quantity | Model | Points | Relative bias | Absolute relative p95 | Maximum absolute relative | Out-of-U |
|---|---|---:|---:|---:|---:|---:|
| Volumetric density | GERG GazFlow and NIST | 391 | +0.01824 % | 0.12849 % | 0.22207 % | 62 |
| Volumetric density | HEOS Beckmüller | 391 | +0.02093 % | 0.13048 % | 0.24751 % | 63 |
| Wave speed | GERG GazFlow and NIST | 9 | +0.02778 % | 0.17622 % | 0.17622 % | 7 |
| Wave speed | HEOS Beckmüller | 9 | +0.04458 % | 0.18373 % | 0.18373 % | 4 |

| Pressure domain | Densities | GERG/HEOS bias (%) | Absolute relative p95 GERG / HEOS (%) | Out-of-U GERG / HEOS |
|---|---:|---:|---:|---:|
| p ≤ 5 MPa | 91 | −0.02994 / −0.00731 | 0.09007 / 0.08755 | 0 / 0 |
| 5 < p ≤ 12 MPa | 131 | −0.00020 / +0.03966 | 0.06603 / 0.11611 | 0 / 18 |
| p > 12 MPa | 169 | +0.05847 / +0.02163 | 0.16082 / 0.15703 | 62 / 45 |

| Mixture (nominal molar H₂ fraction) | Wave speeds | GERG/HEOS bias (%) | Maximum absolute GERG / HEOS (%) | Out-of-U GERG / HEOS |
|---|---:|---:|---:|---:|
| 5 % | 3 | −0.01107 / +0.00640 | 0.03056 / 0.01275 | 1 / 0 |
| 10 % | 3 | −0.01331 / +0.01513 | 0.03821 / 0.02205 | 3 / 1 |
| 50 % | 3 | +0.10773 / +0.11220 | 0.17622 / 0.18373 | 3 / 3 |

The worst density deviation with GERG occurs at 19.589 MPa and 240.072 K (9.997 % H₂). The calculation exceeds the measurement by 0.44205 kg/m³, with a ThermoML uncertainty of 0.074 kg/m³. For wave speed, the worst point of both models occurs at 0.43980 MPa and 300 K (50.0322 % H₂). The deviations are +1.07455 and +1.12035 m/s, with an uncertainty of 0.13415 m/s.

On the `af5fb53` and `1d77d9e` kernels, the maximum difference between GazFlow and NIST reaches 2.84 × 10⁻¹³ kg/m³ in density and 1.14 × 10⁻¹³ m/s in wave speed. This represents a convergence between two implementations of the same equation. The 2,940 historical grid values from NIST remain within their relative threshold of 10⁻⁶. The alternative loads the `Methane-Hydrogen-Beckmueller2021` pair in the HEOS implementation of CoolProp 8.1.0, with the same gas state and identical SI inputs. [Historical grid](../cases/gerg-nist-grid/README.md) · [AGA8 C++ NIST](https://github.com/usnistgov/AGA8/tree/3bdb9ab8ff317c618b0b59d1b704c2c86ddc5fce/AGA8CODE/C) · [Beckmüller equations, DOI 10.1063/5.0040533](https://www.nist.gov/publications/new-equations-state-binary-hydrogen-mixtures-containing-methane-nitrogen-carbon) · [HEOS implementation](https://coolprop.org/coolprop/changelog.html)

The 400 points have already been reviewed. The comparison describes these samples, with three measurements of speed of sound per mixture at a single temperature. Qualification of another equation requires an independent dataset of its calibration data, particularly for the H₂-rich mixture. The benchmark covers binary homogeneous gases at the measured points. It does not include phase boundaries, multicomponent mixtures, or transport properties.

## Expansion

The [experimental control on pure H₂](detente-h2/README.md) covers 84 values of μ. The transcription of the mixture table remains to be verified before any quantitative comparison.

The paper by Randelman and Wenzel published in July 1988 describes measurements of the Joule-Thomson coefficient for two CH₄/H₂ compositions. The benchmark uses the reproducible limiting case of an ideal gas with constant composition and heat capacity. For x(H₂) = 0.10, an isenthalpic expansion from 10 to 1 MPa maintains 300 K, results in Δh = 0 and μJT = 0 K/Pa, and reduces density by a factor of ten. This independent check of the ideal relation focuses on the EOS calculation path. Qualification of a real expansion requires verified CH₄/H₂ data with their uncertainties and measured downstream temperatures. [Experimental trace, DOI 10.1021/je00053a021](https://doi.org/10.1021/je00053a021)

## Reproduction

The rapid CI launches `python3 -B docs/science/validation/h2-binary-thermophysics/test_binary.py`. It performs out-of-network checks on measurement deviations, units, a disagreement with GERG, and the rejection of an expansion under modified conditions. The test of the 400 states is launched separately.

From the repository root, Python 3.10 or later, curl, Poppler (`pdftotext`, version 24.02.0 used), and the Docker service `back` are required. The first call requires access to public sources, unless they are already in the cache with the expected fingerprints.

```sh
recette="$(mktemp -d)"
python3 scripts/validate-h2-binary.py prepare --cache "$recette/inputs" --output "$recette/results"
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-core --test gas_validation
docker compose run --rm --no-deps -T \
  -v "$recette/inputs:/inputs:ro" back sh -ec '
    c++ -O2 -std=c++17 -I /inputs oracles/nist-gerg/probe.cpp /inputs/GERG2008.cpp -o /tmp/nist
    /tmp/nist
  ' < "$recette/results/nist.in" > "$recette/results/nist.out"
docker compose run --rm --no-deps -T back \
  cargo run --quiet --locked -p gazflow-core --example h2_binary_properties \
  < "$recette/results/points.jsonl" > "$recette/results/rust.jsonl"
docker compose run --rm --no-deps -T back \
  cargo run --quiet --locked -p gazflow-core --example h2_binary_properties -- --ideal-throttle \
  > "$recette/results/ideal-throttle.json"
python3 -m venv "$recette/venv"
"$recette/venv/bin/python" -m pip install 'CoolProp==8.1.0' 'numpy==2.4.3'
"$recette/venv/bin/python" scripts/validate-h2-binary.py compare \
  --input "$recette/results" --output "$recette/report.json"
```

The comparator requires the 400 normalized states, their identifiers, the outputs from both probes, and the expected binary function. It rejects a modified corpus and any discrepancy between the two GERG implementations exceeding 10⁻⁶ in relative terms. Deviations between model and measurement are recorded without a physical acceptance threshold.
