# R23 · Comparison of hydrate boundaries

[Comparison with Semenov's series](semenov/README.md), with cross-check of common measurements between publications.

[E08 Model](../../model/hydrates-e08.md) · [Aggregated Measurements](comparison.json) · [Synthetic States](cases.json) · [Tests](../../../../scripts/hydrates-e08/test_equilibrium.py)

**Verdict bounded.** The comparison between two independent interpolation series covers 18 out of 23 points. Two data points from Yang et al. contradict the monotonic enclosure even when accounting for archived uncertainties. The affected intervals now yield an indeterminate response. The dew point is provided as input. The prediction of a condensation boundary from a mass water content remains unvalidated.

[Water–Methane Equilibrium Comparison](rosee/README.md) separately evaluates the conversion of water content into dew point. The two ThermoML series yield mean absolute errors of 3.746 K and 8.693 K. This test does not alter the hydrate decision.

## Source

Data originate from the [NIST Clathrate Hydrate Physical Property Database, SRD 156](https://www.nist.gov/mml/acmd/trc/clathrate-hydrate-database), K. Kroenlein, C. D. Muzny, A. Kazakov, V. V. Diky, R. D. Chirico, E. D. Sloan, and M. Frenkel, National Institute of Standards and Technology, Gaithersburg, MD, United States. Version identified by the two SHA-256 hashes of the [report](comparison.json), accessed from the [portal](https://gashydrates.nist.gov/hydrate-browser/) on December 17, 2026. The deposit does not redistribute the [corpus](https://gashydrates.nist.gov/hydrate-browser/dataset_jsons.json) nor the [notices](https://gashydrates.nist.gov/hydrate-browser/references_jsons.json). Acquisition preserves original files in a local cache that is ignored. A new fingerprint requires re-examining the extraction process.

The three datasets require phases `A`, `G`, and `GH`, the only components water and methane, and temperature and pressure points with their uncertainties, without any additional property or variable composition. Temperatures are in K; pressures and their uncertainties are converted from kPa to Pa. Columns `temp_uncert` and `press_uncert` do not specify a confidence level here. Line numbers begin at 1 in `GHTP`.

| Role | NIST Dataset and Notice Identifiers | Archived Measurements and Uncertainties |
|---|---|---|
| Interpolation | 569, 167 · [Nixdorf and Oellrich, 1997](https://doi.org/10.1016/S0378-3812(97)00141-6) | 30 points, 0.02 K and 6 kPa. Retain lines 1 to 15, before the first pair whose pressure or temperature intervals cease to be strictly ordered. |
| Comparison | 446, 145 · [Yang et al., 2001](https://www.sciencedirect.com/science/article/abs/pii/S0378381201004563) | 10 points, 0.005 K and 60 kPa. Series 477 presents the same couples with a different temperature uncertainty. It does not constitute a second independent experiment. |
| Comparison | 1006, 279 · [Deaton and Frost, report note](https://catalog.library.tamu.edu/Record/in00000115517/Description) | 13 points, 0.02 K and 14 kPa. The reference date is that of SRD 156, 1946. |

The [Böttger et al. ThermoML note](https://trc.nist.gov/ThermoML/10.1016/j.fluid.2015.03.041.html) is excluded. The molalities of dissolved methane are not equilibrium tri-phase coordinates. Series without uncertainty, in salinity, or associated with gaseous mixtures do not complete the retained branch.

## Deviations on independent reference casees

The residual is the interpolated temperature at the nominal pressure of the experiment minus the observed temperature. The comparison is established **before** the exclusion of conflict zones. Compatibility means that the measured temperature interval overlaps with the monotonic range described in the model. This criterion is broader than a comparison based solely on instrumental temperature uncertainty.

| Series | In the branch | Bias (K) | Mean absolute error (K) | Maximum absolute error (K) | Out of bounds |
|---|---:|---:|---:|---:|---|
| Yang | 7 out of 10 | −0.08329 | 0.18607 | 0.61854 | Lines 2 and 4 |
| Deaton and Frost | 11 out of 13 | −0.06961 | 0.07153 | 0.15475 | none |

Lines 8 to 10 of Yang and lines 12 to 13 of Deaton and Frost are outside the covered pressure range. For each conflict, exclusion extends between the two bounding points, including their pressure uncertainties beyond. Conflicts and all remaining deviations are published. This exclusion depends on observed reference cases and does not constitute independent validation of the remaining domain.

## Reproduction

From the root of the deposit, after verifying the [shared CPU budget](../../../plans/plan-implementation-simone.md#multi-core-computing-and-vectorization), run with Python 3.10 or later. The first command is the only one that requires network access. An existing cache is verified without being replaced.

```sh
D=scripts/hydrates-e08
A=docs/science/validation/hydrates-e08
python3 -B "$D/equilibrium.py" --fetch
python3 -B "$D/equilibrium.py" | cmp "$A/comparison.json" -
python3 -B -m unittest discover -s "$D" -v
python3 -B "$D/equilibrium.py" --cases "$A/cases.json"
```

The NIST measurement control appears to be ignored if the corpus is missing. Analytical reference casees then only verify the program's rules. With both files present, the nine tests must succeed. A missing or corrupted archive produces a non-zero exit code, and if cases are provided, indeterminate results. An indeterminate diagnosis on a correctly read state is a model output, with its cause.

The five synthetic states successively verify the possibility of condensation and hydrate formation, proximity to the hydrate boundary, temperature above both boundaries, experimental disagreement, and absence of humidity. The report contains the input fingerprint, the reference lines used, and the units in field names. No value from these five cases is a field measurement.

An [independent decimal check](inversions/README.md) measures the differences between source intervals before interpolation and verifies the diagnostic limits.

## Offline command acceptance test

The [reader](receipt.py) executes command E08 on the five states using a temporary copy of the two sealed archives. The data set copy is first removed, then restored. A line feed is subsequently added to the notice copy. Restoration of the notices enables a final opening. The two originals are read to establish their fingerprints before and after replay.

| Cache used | Command code | Expected result |
| --- | ---: | --- |
| Two sealed archives | 0 | Five diagnostics and sealed comparison |
| Data set missing | 1 | Five indeterminate states, motif `model_unavailable` |
| Corrupted notice copy | 1 | Five indeterminate states, motif `model_unavailable` and rejected fingerprint |
| Two archives restored | 0 | Output identical to the first opening |

From the repository root, define `E08_CACHE` as the path to the two local archives and preserve the two JSON reports. Mode `check` then re-reads the outputs and codes without executing command E08 or opening the NIST archives. It compares the input fingerprints and the five-state results, with distinct motifs in case of conflict and missing humidity.

```sh
A=docs/science/validation/hydrates-e08
nice -n 18 python3 -B "$A/receipt.py" replay "$E08_CACHE" > r23-replay.json
nice -n 18 python3 -B "$A/receipt.py" check r23-replay.json > r23-check.json
nice -n 18 python3 -B -m unittest discover -s "$A" -p 'test_receipt.py'
```

The acceptance test verifies the command's behavior with these sealed inputs. The physical proof domain remains that described above.

## Locate the states on the network

The [input reference case](profil-entree.json) reuses the five previous states and one zone with no measurement. Only the geometry comes from the [demonstration network](../../../contracts/study-v1/nominal/network.json). The thermal scenario is synthetic. Pressures and temperatures do not come from the nominal calculation of the dossier. After acquiring the two NIST archives from the root of the repository, execute these commands.

```sh
D=docs/science/validation/hydrates-e08
N=docs/contracts/study-v1/nominal/network.json
python3 -B scripts/hydrates-e08/pipe_profile.py "$N" "$D/profil-entree.json" > /tmp/profil-gazflow.json
cmp "$D/profil.json" /tmp/profil-gazflow.json
python3 -B -m unittest discover -s scripts/hydrates-e08
```

The document `gazflow-hydrates-input/v1` identifies the network file by its SHA-256 fingerprint of its bytes. It names the study and specifies its UTC date to the second. The map `pipes` associates each identifier with an ordered list of its pipes, in the geometric direction of the pipe. The first pipe starts at zero. Each value `to_m` is a cumulative abscissa in meters, strictly increasing until the exact length. The field `state` is a [state E08](../../model/hydrates-e08.md) or `null` when missing. Uncertainty must take into account the representativeness of the measurement within the pipe. An incomplete coverage of a specified pipe, another network fingerprint, duplicated keys, a corrupted reference corpus, or more than 1 000 pipes cause the command to fail with error code 2 and no further explanation. The reader does not validate the hydraulic or business topology of the network file.

Open the [report](profil.json) in the [study archives](../../../testing/hydrates-e08-profile.md). Over the 20 km, 4 km have a possibility of hydrates, 12 km remain undetermined, and 4 km are beyond the boundary. These are the declared zone lengths, without any prediction of a deposit extent. The input fingerprint points to the states document, which contains the network fingerprint. It neither guarantees the report signature nor its origin.
