# R12 and D02 · Prediction on the PRONTO air supply line

**PRONTO provides independent and variable experimental targets for air pressure and flow rate. The transfer to the reserved test fails on the three masked sensors.** The 3,481 recorded dates are all outside the observed domain during calibration. This failure documents the scope of the causal estimator over two days of the benchmark. The downstream air-water circuit maintains its multiphase nature. [Primary deposit PRONTO](https://doi.org/10.5281/zenodo.1341583) · [Benchmark publication and schematic](https://doi.org/10.1016/j.jprocont.2019.04.009)

## Measurements and targets

`PT312` measures the delivery air pressure. `FT302` and `FT305` separately measure the flow rates of the two feed branches. These three paths are masked together. The observations include the pressures at the mixing zone, the column top, and the separator, as well as the air extracted from the separator and the two water inputs. The upstream flow rates are published in Sm³/h and the air extracted from the separator in m³/h. The values are retained in their units. The commands and any sensor copies remain masked. The only downstream outputs generally do not identify the distribution of flow rates between the air branches. The 5 and 30 filters add an empirical causal memory to the instantaneous reference. They do not constitute a physical estimation of the gaseous inventory or the multiphase operating regime. [Sealed Protocol](protocole.en.md) · [Technical Report, Figure 1 and Table 2](https://zenodo.org/records/1341583/files/Multiphase%20flow%20facility%20case%20study%20technical%20report.pdf?download=1)

## Reserved verdict

The development day of September 12, 2017, contains 14,401 lines at 1 Hz. The Test9 and Test10 folders share the CSV file for process `0912Testday4.csv`, as per Table 12. The ZIP catalog displays the same size and CRC for its two copies. The file from Test11, dated June 26, 2018, contains 3,601 lines at 1 Hz. The authors describe Test11 as a healthy operation follow-up. The 120-second initialization leaves 3,481 estimates, of which 3,480 have comparable persistence. All 3,481 are included in the coverage of the dynamic variant. [Technical report PRONTO, p. 11 and 16, Table 12](https://zenodo.org/records/1341583/files/Multiphase%20flow%20facility%20case%20study%20technical%20report.pdf?download=1) · [Machine verdict](resultats.json)

| Target | Measured range at test | Instantaneous MAE | Persistence MAE | Dynamic MAE | Dynamic half-width | Dynamic coverage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `PT312`, bar(g) | 0.184 to 1.821 | 0.317 | 1.01148 | 1.01156 | 0.0691 | 0/3 481 (0 %) |
| `FT302`, Sm³/h | ≈ 0 to 125.93 | 84.03 | 644.88 | 644.79 | 162.74 | 160/3 481 (4.60 %) |
| `FT305`, Sm³/h | 1.86 to 208.53 | 192.23 | 702.73 | 702.60 | 110.97 | 40/3 481 (1.15 %) |

The dynamic model fails to meet the instantaneous reference and covers only 90% of the values for the three targets. `PT408`, a pressure measured at the downstream end of the column, signals a domain exit at each date. It varies from 0.0365 to 0.0406 bar(g) during the test, while its adjustment domain ranges from 0.887 to 3.184 bar(g). `PT417` and `PT403` also exit the domain on 380 and 418 dates, respectively. These deviations indicate a breakdown in support between campaigns. The available documentation does not allow for certain attribution to either a hydraulic effect, a configuration change, or an instrumental change. Large errors in flow rates, including non-physical estimates, are retained. No validity can be extrapolated to a common operating regime, since this test provides no common date within the domain. Differences in conditions between campaigns are controlled via the data path, without introducing a masked sensor into the extrapolation analysis.

## Origin and integrity

Data from Anna Stief, Ruomu Tan, Yi Cao, and James R. Ottewill, deposited on May 16, 2019, under CC BY 4.0, DOI `10.5281/zenodo.1341583`. The three useful queries extract approximately 1.88 MB from a 1.72 GB ZIP file, without downloading the other experiments. The two CSV files are extracted with size and CRC checks of the index. The MD5 of the complete ZIP file `13b7464b88bd0a011c20cb26712e48e5` matches that of the metadata. The independent technical PDF has been verified against its published MD5 `0ac786139a3ed25c4744324d5a3fc499`. [Primary Archive](https://zenodo.org/records/1341583/files/PRONTO%20benchmark%20case%20study.zip?download=1) · [Metadata, Sizes, and Fingerprints](https://zenodo.org/api/records/1341583) · [License](https://creativecommons.org/licenses/by/4.0/)

The protocol and numerical model were locked at 10:39:14 UTC, prior to retrieval of the reserved member at 10:39:24 UTC on December 20, 2026. The reserved read first rejected an UTF-8 header signature, then the Excel representation of its time column. The correction addresses both representations and verifies each Excel timestamp against the declared grid at a 0.5 s tolerance. It induced no changes to coefficients, half-widths, development measures, or criteria. The numerical comparison with the initial freeze is reproducible. Predictions from the case without targets were locked at 10:40:23 UTC prior to evaluation. Replay reproduces six files byte-for-byte, from model to verdict. Five tests pass and one erroneous fingerprint of the predictions is rejected before target reading. [Initial Freeze](gel-initial/avant-ouverture.sha256) · [Fingerprints of corrected reader](apres-correction-bom.sha256) · [Fingerprint of predictions](avant-notation.sha256)

## Other sources examined

- **PSIG-1010, Osiadacz and Chaczykowski.** Real network measurements presented graphically. The inlet pressure, inlet temperature, and delivery flow rate are imposed conditions in the article's calculation. Instrumented output comparisons cover pressure and temperature. No independent numerical measurement files for the two targets were identified. [Institutional document, § Case study and Figures 3 to 7](https://repo.pw.edu.pl/docstore/download/WUT22187205beb14d3383ce8bdcf2ddbb72/Verification_of_transient_gas_flow_simulation_model.pdf)
- **MYNTS, PIGNN Gas Surrogate.** The demonstration archive documents 400 adjustment scenarios and 100 validation scenarios on GasLib-582, including nodal pressures and pipe flows. The scenarios are steady state, and the deposit does not provide the MYNTS generator. A dynamic chronicle reference case is missing. [Deposit data and scope](https://github.com/cceekkigg/PIGNN-Gas-Surrogate#data) The [subsequent Yamal verification](../../transient/yamal/README.md) restored the parameters of the commit that publishes snapshots. Those of the revision listed below have changed.

- **GasTranSim.jl, Yamal.** The public inventory contains 60 JSON snapshots from `yamal-europe-snapshot-0.json` to `yamal-europe-snapshot-59.json` at commit `4a21da84e7cb94e3e6ef2b12cbe1d05810d49525`. They constitute an independent numerical trace to be verified separately on units, imposed fields, and internal outputs. [Snapshots folder](https://github.com/kaarthiksundar/GasTranSim.jl/tree/4a21da84e7cb94e3e6ef2b12cbe1d05810d49525/examples/output/solution)

## Reproduction of existing verdict

Use Python 3.10+ with its standard library, a single thread, and a new directory. Copy `observer.py`, `pronto_zip.py`, `test_observer.py`, `protocole.md`, `fetch.sh`, and, if available, the archived ranges `pronto-catalogue.tail`, `developpement.zip-part`, `reserve.zip-part`. The code 1 from the last command is expected. The code 2 indicates a rejection.

```sh
python3 -B -m unittest -v
# À exécuter seulement si les plages correspondantes manquent.
bash fetch.sh index
bash fetch.sh developpement
nice -n 18 python3 -B pronto_zip.py developpement
nice -n 18 python3 -B observer.py ajuster
modele=$(sha256sum modele.json | cut -d ' ' -f 1)
# À exécuter seulement si la plage réservée manque.
bash fetch.sh reserve
nice -n 18 python3 -B pronto_zip.py reserve
nice -n 18 python3 -B observer.py preparer --modele-sha256 "$modele"
mkdir prediction
cp modele.json manifeste.json observations.json prediction/
(cd prediction && nice -n 18 python3 -B ../observer.py predire --modele-sha256 "$modele")
cp prediction/predictions.json predictions.json
predictions=$(sha256sum predictions.json | cut -d ' ' -f 1)
nice -n 18 python3 -B observer.py noter --modele-sha256 "$modele" --predictions-sha256 "$predictions"
```
