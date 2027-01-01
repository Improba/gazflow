# ODRÉ campaign on a fictitious pipe

Work package A02 covers cases R03 and R06 of the [implementation plan](../../../../plans/plan-implementation-simone.md). The ODRÉ consumption profiles provide the demand shape to impose on a fictitious pipe. The pressure, flow rates, and linepacks of this pipe are simulated. The four steady-state regimes have independent analytical solutions. The transient test verifies the reconstruction on accepted steps.

## Sources and extraction

Extraction of the two ODRÉ exports dated December 16, 2026, status "Definitive" and dates in `Europe/Paris`. The [Open License 2.0](https://www.data.gouv.fr/pages/legal/licences/etalab-2-0) applies to the redistributed ODRÉ data here. The [manifest](manifest.json) lists producers, identifiers, export addresses, fingerprints, and counts. The energy values in the [CSV](profils.csv) retain the precision of the source text.

| Profile | Source date | Columns in export order | Selection for 2025 | Source |
|---|---|---|---|---|
| `hiver` | January 14 | 06 h to 05 h | Maximum of the daily total published | [Distributions, excluding Teréga](https://odre.opendatasoft.com/explore/dataset/conso-jour-nat-eldgrd-grt/) |
| `ete` | August 16 | 06 h to 05 h | Minimum of the daily total published | [Distributions, excluding Teréga](https://odre.opendatasoft.com/explore/dataset/conso-jour-nat-eldgrd-grt/) |
| `rampe` | March 14 | 00 h to 23 h | Largest absolute difference between two consecutive columns of the same day | [Combined cycle power plants](https://odre.opendatasoft.com/explore/dataset/conso-horaire-cccg-nat/) |

The acceptance test excludes incomplete data and, for caution, excludes the 29 and 30 March and the 25 and 26 October. The three eligible profiles selected each have 24 complete values. Each series is individually rebased at `t = 0` on its first column. The dimensionless factor `Eᵢ / moyenne(E)` is calculated on the 24 energy values in MWh PCS at 0 °C. The withdrawn flow rate from the pipe is `12 × facteur` kg/s and becomes a negative injection for the API. This is a scaling of the demand shape. The aggregated consumption is never physically converted into mass.

| Profile | Sum of columns (MWh PCS) | Daily total published (MWh PCS) | Difference between sum and total (MWh PCS) |
|---|---:|---:|---:|
| `hiver` | 1 610 554 | 1 610 565 | −11 |
| `ete` | 94 680 | 94 693 | −13 |
| `rampe` | 136 518.453494 | 136 518.453494 | 0 |

Normalization uses the sum of hourly columns. The integrated prescribed demand amounts to 1,036,800 kg over the day, with stepwise or linearly interpolated transitions centered at 10-minute intervals. Smoothing modifies the distribution within hours.

The files originate from `GazFlow-banc-public.zip`. The fingerprints of the archive and related inputs are stored in `manifest.json`. The only transformations of the kit components are line endings LF in the versioned CSV and the extraction of the four pipes from `attendus.json` with explicit units. The pipe XML is copied verbatim.

### Reconstruct the selection

From the root of the repository, place the historical exports `consommations.csv` and `centrales.csv` in the same folder. The exact download URLs are in the fields `export_url` of the manifest. Public exports evolve. Reconstruction rejects any fingerprint different from that of the historical exports from December 16, 2026. The campaign and its rapid check use the versioned excerpt.

```sh
ODRE=docs/testing/corpus/synthetic/odre
python3 "$ODRE/reconstruire-profils.py" /chemin/vers/exports > /tmp/odre-profils.csv &&
cmp /tmp/odre-profils.csv "$ODRE/profils.csv"
```

### Inventory F0

For R03, the available independent observable here is the downstream pressure calculated in absolute Pa over four pipe equilibria, with the upstream mass flow rate as the second control. For R06, pressures at accepted time steps and complete states at the same instants are compared between the two restorations. The ODRÉ excerpt covers only the solicitations. The following sources complete the inventory for the future dynamic reference of B05.

| Trace | Content and decision for A02 |
|---|---|
| [TRR154, transient data](https://www.trr154.fau.de/transient-data/) and [corpus report](https://www.trr154.fau.de/wp-content/uploads/2022/01/Report.pdf) | The `.bcd` files describe the boundary conditions and the `.state` files describe the initial state. See the [operational corpus](../../README.md) for GasLib-11. These data do not provide the downstream pipe pressure of the ODRÉ. No new acquisition A02. |
| [morgen v1.2, DOI 10.5281/zenodo.7157808](https://zenodo.org/records/7157808) and [reference models](https://github.com/mpimd-csc/morgen) | The Cha09 case constitutes an independent numerical calculation with aligned parameters. No candidate from this library meets the requirements of A02. |
| [GasTranSim.jl](https://github.com/kaarthiksundar/GasTranSim.jl) | An independent simulator that could be used after model, condition, and discretization alignment. No result from this code meets the requirements of A02. |

## Four calculable equilibria

The horizontal pipe is 20 km long, with a 0.4 m diameter and 10 µm roughness. At the upstream end, a pressure of 5 MPa absolute is imposed. Ideal gas isothermal at 288.15 K with `R = 518 J/(kg K)`, Nikuradse friction and convection deactivated. The steady-state integral is written as `p₂² = p₁² − λ(L/D) RT q |q| / A²`, with `A = πD²/4` and `λ = [2 log₁₀(3,7D/k)]⁻²`.

| Suction flow rate (kg/s) | Expected downstream pressure (absolute Pa, rounded) |
|---:|---:|
| 0 | 5 000 000.000 |
| 6 | 4 984 062.918 |
| 12 | 4 935 942.938 |
| 18 | 4 854 683.156 |

The [fixed oracle](attendus.json) preserves the unrounded values from the kit. Offline checks recalculate these values without using GazFlow. Over the ten accepted time steps up to 600 s, the API check compares the downstream pressure to within 0.01 Pa and the flow rate at each end to within 10⁻⁶ kg/s. The downstream flow rate tests the application of the imposed condition. Downstream pressure and upstream flow rate remain as output from the calculation.

## Rapid check

Python 3.10+ with the standard library, from the root of the repository.

```sh
python3 scripts/validate-odre.py
python3 docs/testing/corpus/synthetic/odre/test_odre.py -v
```

The control reads fingerprints, units, profiles, and their axes, checks the integrals of solicitations, and retrieves the four analytical pressures. Tests verify, in particular, the rejection of corrupted values, including when their fingerprint has been recomputed, as well as the rejection of a relative pressure declared instead of an absolute pressure.

## Full campaign

The night CI executes the following command using a dedicated container, without published ports. Standard output is a JSON report to be archived upon success.

```sh
docker compose run --rm --no-deps -T back sh /app/scripts/odre-nightly.sh "$(git rev-parse HEAD)" > /tmp/odre-a02.json
```

To manually drive the campaign, start an isolated server with a disposable database. The script imports the pipe and the API records computations within this database. Example on local port 3101, from the repository root.

```sh
docker compose run --rm --no-deps --build -p 127.0.0.1:3101:3001 \
  -e GAZFLOW_DB_PATH=/tmp/odre-a02.sqlite back \
  cargo run --locked -p gazflow-server --bin gazflow-back
```

From the revision used to build the server, launch in another terminal.

```sh
python3 scripts/validate-odre.py --api http://127.0.0.1:3101/api/v2 \
  --engine-revision "$(git rev-parse HEAD)" --output /tmp/odre-a02.json
```

The command checks the four operating modes, then launches the 19 full trajectories and the five reduced restorations. The ten steps of steady-state regimes and the 24-hour trajectories must reach their final time step. The trajectories start from equilibrium at the first flow rate and use the grid from section §6. The five pairs share the same output schedule from 1 h to 24 h, with a maximum step size of 60 s and a maximum cell size of 1,000 m. The number of steps, timestamp, and hourly states must be preserved. The integral summaries control remains deferred until their exposure by the API in work package A07.

The [A02 request builder](../../../../../scripts/validate-odre.py) explicitly sets
`model_options.pipe_storage` to `isothermal` for the four equilibria and all
19 transient configurations. It checks the returned model stamp for that
law, including hourly-only runs. The shared [A10 replay](../../../../science/validation/demo/README.md)
uses the same builder. An ideal gas at a prescribed reference temperature
alone does not select the transient storage law.

The corrected local replay on engine `99ea132a` covered the four
equilibria, 72,414 accepted steps across the 19 daily trajectories and
five reduced-output pairs. The analytical pressure and inlet-flow
checks apply to the four equilibria. The demand series supplies no
observed pressure against which to validate the transient response.

The fixed reference is the power plant profile on March 14, 2025, in steps, implicit Euler, 60 s and 1,000 m. The control requires a downstream maximum at an inter-hourly step, strictly exceeding all hourly values. The kit at revision `bf4d662` recorded 5,007,245.593 Pa absolute at 7,260 s, with an hourly deviation of 7,245.841 Pa (72.458 mbar). The report provides the actually replayed values. The historical result gives an order of magnitude and a schedule. The maximum refers to the accepted steps of the fictitious pipe. Resolution between these steps and physical accuracy on a real network remain outside the scope of the test.

The JSON report from a completed campaign indicates the declared server revision, the corpus fingerprints, API identifiers, common-time states, statuses, coverage, and extremes. It also provides the signed and absolute cumulative values of inventory deficiency defects reported by the solver. These cumulants are recorded at each full step, with a sign for the first and absolute values for the second.
