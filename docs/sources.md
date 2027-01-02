# Data and model sources

[Home](../README.md) · [Features](fonctionnalites.md) · [Scientific documentation](science/README.md) · [Validation matrix](science/validation/README.md)

This page lists the main sources. Each validation report retains its
detailed references, including the page or figure consulted. Scripts
download large datasets, which are excluded from the repository.

## Experimental data for validation

The [public measurement inventory](science/validation/data106/README.md)
distinguishes measured series from computed benchmarks and lists access
and licensing limits. The reports specify which data can be redistributed for offline checks.

| Laboratory source | Measurements used | GazFlow comparison |
|---|---|---|
| [Betken et al.](https://doi.org/10.1007/s10765-023-03328-6) | 36 capillary viscosities of pure hydrogen and a methane blend | [Viscosity and friction sensitivity](science/validation/viscosity107/README.md) |
| [Owuna et al.](https://doi.org/10.1016/j.ijhydene.2024.04.244) | 305 vibrating-tube densities at three hydrogen fractions in methane | [Density, inventory and uncertainty](science/validation/density108/README.md) |
| [Owuna et al.](https://doi.org/10.1007/s10765-024-03394-4) | 12 additional normal hydrogen viscosities | [Muzny correlation and 18 Betken controls](science/validation/viscosity111/README.md) |
| [Princeton Superpipe](https://swh.princeton.edu/~gasdyn/#superpipe_data) | 26 steady air profiles, downloaded separately | [Pressure loss and velocity sensitivity](science/validation/field112/README.md) |

## Networks and nominations

| Source | Content used | License or access |
|---|---|---|
| [GasLib](https://gaslib.zib.de/data.html), Zuse Institute Berlin. Schmidt et al., *GasLib, A Library of Gas Network Instances*, [Data 2(4), 40, 2017](https://doi.org/10.3390/data2040040) | Networks with 11, 24, 40, 135, 582 and 4 197 nodes, stations and nominations | CC BY 3.0 |
| [GasLibE-39](https://doi.org/10.5281/zenodo.22141135), Felix Hennings, and [his dissertation](https://doi.org/10.14279/depositonce-18303) | Network with 39 nodes and ten nominations | CC BY 3.0 |
| [TRR154](https://www.trr154.fau.de/transient-data/), [authors’ repository](https://github.com/TRR154/InstationaryGasNetworks) | Initial states and transient boundary conditions on GasLib-11 and 40 | Academic data |
| [SciGRID_gas IGGIELGN](https://zenodo.org/records/4767098) | Route extract for the geospatial import test | See the license included with the download |

Download scripts include [fetch_gaslib.sh](../scripts/fetch_gaslib.sh),
[fetch-import-corpus.sh](../scripts/fetch-import-corpus.sh) and
[fetch_test_corpus.sh](../scripts/fetch_test_corpus.sh).

## Consumption

| Source | Content used |
|---|---|
| ODRÉ, [national distribution](https://odre.opendatasoft.com/explore/dataset/conso-jour-nat-eldgrd-grt/), [regional distribution](https://odre.opendatasoft.com/explore/dataset/courbe-de-charge-eldgrd-regional-grtgaz-terega/) and [power plants](https://odre.opendatasoft.com/explore/dataset/conso-horaire-cccg-nat/) | Profile shapes and forecasting tests, without any measured pressures. [Usage](testing/forecast-d03/README.md) |
| [ENTSOG Transparency Platform](https://transparency.entsog.eu/) | Published daily flows, forecasting test. [Usage](science/validation/series/entsog-d03/README.md) |

## Laboratory measurements and simulated series

| Source | Use in GazFlow |
|---|---|
| Munkejord et al., SINTEF, 2020, [data](https://doi.org/10.5281/zenodo.3928227), CC BY 4.0 | Nitrogen expansion in a tube. [Comparison](science/validation/transient/e06/tube49/mesures/README.md) |
| Dutton and Coverdill, 1997, [article](https://www.ijee.ie/articles/Vol13-2/ijee924.pdf) | Air vessel blowdown. [Comparison](science/validation/transient/e06/cuve/README.md) |
| Castier et al., 2020, [data](https://data.mendeley.com/datasets/7vny6sh8j2/1), CC BY 4.0, and Jawad et al., 2020, [article](https://doi.org/10.1016/j.psep.2019.11.032) | Two connected reservoirs, reference for assumptions. [Scope](science/validation/transient/b07-reservoir.md) |
| ThermoML, NIST, [CH₄/H₂ densities](https://trc.nist.gov/ThermoML/10.1021/acs.jced.7b01125.html) | Equation of state with hydrogen. [Comparison](science/validation/h2-binary-thermophysics/README.md) |
| NIST SRD 156, [hydrate equilibria](https://www.nist.gov/mml/acmd/trc/clathrate-hydrate-database) | Hydrate screening. [Comparison](science/validation/hydrates-e08/README.md) |
| Owuna, Chapoy, Ahmadi and Burgass, *Viscosity of Hydrogen and Methane Blends: Experimental and Modelling Investigations*, International Journal of Thermophysics 45, article 119, 2024, [article](https://doi.org/10.1007/s10765-024-03394-4), CC BY 4.0 | Fifteen capillary viscosity measurements (CH₄, CH₄/H₂ blends, H₂). [Comparison](science/validation/cases/viscosity-owuna/README.md) |
| PRONTO, [data](https://doi.org/10.5281/zenodo.1341583) | Estimation of missing measurements. [Test](science/validation/series/pronto-d02/README.md) |
| MetroPT2, [data](https://doi.org/10.5281/zenodo.7766691), CC BY 4.0 | Estimation of missing measurements. [Test](science/validation/series/metropt2-d02/README.md) |
| Yuan et al., [branched air network](https://zenodo.org/records/13927178) | Estimation of a masked flow rate. [Test](science/validation/series/eng2s-d02/README.md) |
| H₂-SimNet V2, Senese et al., [simulated series](https://doi.org/10.5281/zenodo.17871393), CC BY 4.0 | State estimation using simulations without field measurements. [Test](science/validation/series/h2-simnet/README.md) |

## Published SIMONE results

GazFlow has not been compared with an installation of SIMONE. Two
publications report results from that software.

- Three-pipe triangle, 24 h curves read from a paper.
  [References and differences](science/validation/transient/osiadacz_triangle/simone.md)
- Kuzyaka et al., 2026, [Next Energy 12, 100629](https://doi.org/10.1016/j.nxener.2026.100629),
  TransHyDE scenarios. [Pressures and linepack by pipe](science/validation/transhyde/README.md)

## Other software used for comparison

| Software | Comparison |
|---|---|
| [pandapipes](https://github.com/e2nIEE/pandapipes) | Steady states from GasLib-11 to 135. [Case](science/validation/README.md) |
| [GasModels.jl](https://github.com/lanl-ansi/GasModels.jl) | Horizontal pipe. [Case](science/validation/cases/v4_gasmodels_horizontal/README.md) |
| [GasTranSim.jl](https://github.com/kaarthiksundar/GasTranSim.jl) | Yamal-Europe pipeline. [Case](science/validation/transient/yamal/README.md) |
| [morgen 1.2](https://zenodo.org/records/7157808) | A 363 km pipe in periodic operation. [Case](science/validation/cases/v4_morgen_cha09_period/README.md) |
| [CoolProp](https://coolprop.org/) | Gas properties. [Case](science/validation/cases/v2_coolprop_heos/README.md) |

## Model papers and standards

| Topic | Reference |
|---|---|
| GERG-2008 equation of state | [Kunz and Wagner, 2012](https://doi.org/10.1021/je300655b), [NIST code](https://github.com/usnistgov/AGA8) and [GERG TM15 monograph](https://www.gerg.eu/wp-content/uploads/2019/10/TM15.pdf) |
| Viscosity | [Lee, Gonzalez and Eakin, 1966](https://doi.org/10.2118/1340-PA), [Galliéro et al., 2005](https://doi.org/10.1021/ie050154t), [Owuna et al., 2025](https://doi.org/10.1021/acs.jced.5c00401). Additional Lennard-Jones parameters from [Svehla, NASA TR R-132, 1962](https://ntrs.nasa.gov/citations/19630012982) and [Chung et al., 1988](https://doi.org/10.1021/ie00076a024) |
| Calorific value and Wobbe index | [ISO 6976:2016](https://www.iso.org/standard/55842.html). European reference conditions in [Regulation (EU) 2015/703, Article 13](https://eur-lex.europa.eu/legal-content/FR/TXT/?uri=CELEX:32015R0703) |
| Papay and linear AGA correlations | [*Evaluating Gas Network Capacities* (Koch et al., eds., 2015), Chapter 10](https://www.ifam.uni-hannover.de/fileadmin/ifam/ordner/steinbach/publications/final/MO-21-Chapter-10.pdf) |
| Test gases | EN 437:2021 |
| Friction | [Colebrook, 1939](https://doi.org/10.1680/ijoti.1939.13150) |
| Cv valves | [IEC 60534-2-1:2011](https://webstore.iec.ch/en/publication/2461) |
| Stations, regulators and nomination validation | [Pfetsch et al., ZIB Report 12-41, 2012](https://optimization-online.org/2012/11/3694/), [Koch et al., Chapter 2](https://www.ifam.uni-hannover.de/fileadmin/ifam/ordner/steinbach/publications/final/MO-21-Chapter-2.pdf) |
| Box scheme on networks | [Kolb, Lang and Bales](https://link.springer.com/article/10.1007/s11075-009-9287-y), [Fokken et al.](https://www.cambridge.org/core/journals/european-journal-of-applied-mathematics/article/efficient-simulation-of-coupled-gas-and-power-networks-under-uncertain-demands/ED11027369F0BD1F57CC41D2BA680CF0) |
| TR-BDF2 integration | [Hosea and Shampine, 1996](https://www.sciencedirect.com/science/article/pii/0168927495001158) |
| Pipe heat transfer | Osiadacz and Chaczykowski, *Chemical Engineering Journal*, 2001, [Chaczykowski, 2010](https://doi.org/10.1016/j.apm.2009.07.017) |
| Nonlinear optimization | [IPOPT](https://coin-or.github.io/Ipopt/) |

## Gaps in these sources

None of these sources provides geometry, controls and timestamped pressure
and flow measurements together for an operating transmission network.
Assessing GazFlow’s discrepancy on a real network requires these data
or a complete case computed by SIMONE.
