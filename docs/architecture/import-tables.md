# Neutral CSV table import format

An operator can describe a network and, optionally, a study case in a directory of CSV files exported from a spreadsheet or GIS. The importer (`gazflow_io::v2::tables::import_dir`) produces the same `Network` and `SimulationConditions` as the GasLib path (`v2::gaslib`). The core treats both identically. The API and UI use the same library. The format is `gazflow-tables/1`.

## UI and API

Under **Tools → Import a network → CSV tables** (**Outils → Importer un réseau → Tables CSV**), select all files together. The UI displays the revision, the number of data tables excluding the manifest and the assumptions associated with empty fields. **Export CSV tables** (**Exporter les tables CSV**) creates a ZIP of the imported revision, including its steady-state conditions when supplied. Extract the tables before reimporting. GasLib nominations stay in their `.scn` files and are excluded from the ZIP. Steady-state conditions in the tables and nominations are separate objects.

The API accepts multipart `POST /api/v2/networks/import` requests with `format=tables`. Each part uses the full table filename, for example `nodes.csv`. The `TablesImport` definition in the [v2 contract](../contracts/openapi-v2.yaml) lists the allowed files. The receipt contains `document`, a `table_report` and, if a case was supplied, `conditions`. Run the following example from the repository root with the API running.

```bash
parts=(-F format=tables)
for file in docs/testing/corpus/synthetic/tables-gaslib-11/*.csv; do
  parts+=(-F "${file##*/}=@$file")
done
curl -fsS "${parts[@]}" http://localhost:3001/api/v2/networks/import > /tmp/gazflow-recu.json
id=$(jq -r '.document.network_id' /tmp/gazflow-recu.json)
jq '{base_sha256: .document.network_sha256, conditions}' /tmp/gazflow-recu.json |
  curl -fsS -H 'Content-Type: application/json' --data-binary @-     "http://localhost:3001/api/v2/networks/$id/tables" -o /tmp/gazflow-tables.zip
```

Export checks the revision fingerprint and returns HTTP 409 if the network has changed. It preserves physical quantities in explicit units, latitude and longitude in degrees, coefficients, points and their order on each curve. File order, delimiter and original unit notation may change. The steady-state case is optional. The table ZIP is separate from the [transient replay package](../contracts/study-v1/README.md).

## Transferring reviewed minimum pressures

A zero in a GasLib file may require explicit interpretation.
For the [six devices in GasLib-39](../science/validation/nominations/gaslib39/README.md), interpreting the value as zero gauge
pressure with an atmospheric pressure of 101,325 Pa gives an absolute minimum
of 101,325 Pa. The CSV already contains this minimum.

When the current revision includes such a review, the API ZIP contains
`inlet_pressure_review.json`. After extraction, select this attachment
together with all CSV files under **CSV tables**. For multipart requests,
use its filename as the part name. The receipt and revision details then
show an **external declaration**. Pressures retain their table values.
Earlier packages without an attachment remain valid, but the original
decision cannot be reconstructed. Directory imports through the Tables
library and CLI process CSV files only.

The `gazflow-tables-inlet-pressure-declaration/v1` attachment retains
the .net fingerprint, atmospheric pressure and, per device, the original
value and unit, interpretation and minimum in absolute Pa. The free-text
justification remains in the original GasLib package. Send the original
review separately to repeat the import from the .net file. Editing the
network does not carry the attachment over from an earlier revision.

The [server](../../back/crates/gazflow-server/src/api/v2/network/pressure_provenance.rs) checks the minima and CSV fingerprints, including the
manifest and conditions. Even rewriting line endings changes the fingerprint.
If rejected, start again with the original ZIP. A modified package requires
a new review. These checks detect inconsistencies without authenticating
the sender. In the receipt, `applied` identifies the attachment with
`field = inlet_pressure_review` and `source = external_declaration`.
It triggers no further conversion.

[Rejection and new revision tests](../../back/crates/gazflow-server/tests/api_v2/pressure_review.rs) ·
[Browser workflow for ten nominations](../../scripts/test-gaslib39-browser.cjs)

## General rules

- Use one directory containing `*.csv` files with the fixed names listed below. An unknown CSV filename is rejected as a likely typo. Missing files count as empty tables except for `manifest.csv` and `nodes.csv`.
- Use UTF-8 (BOM accepted). The first line is the header. Use one row per object and no line breaks within cells. Enclose cells containing the delimiter in double quotes and escape a double quote as `""`.
- Declare the delimiter in `manifest.csv` using the `separator` key with value `,`, `;` or `tab`. The delimiter in `manifest.csv` itself is always a comma. Only a decimal point is accepted. A decimal comma produces an explicit rejection message.
- Include each numeric column's unit in its header using `nom[unité]` (name followed by bracketed unit), for example `length[km]` or `pressure_max[bar]`. Numeric columns without units (“unité absente”) and units unknown for the quantity are rejected. Only absolute pressures are accepted. The importer rejects `barg`.
- Columns can appear in any order. Unknown columns are rejected. An optional column may be absent or empty.
- An empty optional cell leaves the field absent from the model. The importer supplies no invented value.
- List coefficients as space-separated values in a single cell, with column unit `[gaslib]` (GasLib polynomial basis and units, as in `StationEquipment`). Boolean values are `true` or `false`.
- Node IDs must be unique within the node table. Element IDs must be unique across all element files. Every referenced node or device must exist.
- Element order in the `Network` follows the file sequence `pipes`, `short_pipes`, `resistors`, `valves`, `check_valves`, `regulators`, `cv_valves`, `stations`, then row order. This may differ from the original GasLib file. Results differ only by rounding (tested to `1e-9` on GasLib-24).

## Accepted units

| Quantity | Units |
|---|---|
| Length, elevation | `m`, `mm`, `km` |
| Absolute pressure, pressure difference | `Pa`, `kPa`, `MPa`, `bar` |
| Mass flow | `kg/s`, `kg/h`, `t/h` |
| Actual suction flow | `m3/s`, `m3/h` |
| Power | `W`, `kW`, `MW` |
| Normal volumetric flow | `Nm3/s`, `Nm3/h`, `kNm3/h` (core conditions of 0 °C, 101,325 Pa) |
| Temperature | `K`, `C` |
| Normal density | `kg/m3` |
| Molar mass | `kg/mol`, `g/mol`, `kg/kmol` |
| Volumetric heating value | `J/m3`, `MJ/m3`, `kWh/m3` |
| Heat transfer | `W/m2/K` |
| Rotational speed | `1/s`, `1/min` |
| Specific energy (fuel LHV) | `J/kg`, `kJ/kg`, `MJ/kg` |
| Torque, volume | `Nm`, `kNm` for torque, `m3` for volume |
| Angle | `deg` |
| Dimensionless | `1`, flow coefficient `Cv`, sizing diameter `mm` or `m` |
| Droop, quadratic loss | `Pa/(kg/s)`, `Pa/(kg/s)^2` |

## Network files

`manifest.csv` uses columns `key,value`. Keys are `format` (= `gazflow-tables/1`), `separator` and `description` (optional free text).

`nodes.csv` (required) contains `id`, `role` (`entry`, `exit`, `interior`), `elevation[m]`, `longitude[deg]` and `latitude[deg]` (both or neither), `pressure_min`, `pressure_max` (technical bounds), `injection_min`, `injection_max` (mass flow bounds using the injection sign convention, with negative withdrawals).

Each element has `id`, `from`, `to` and flow bounds `flow_min`, `flow_max` (mass flow, positive from `from` to `to`).

| File | Additional columns |
|---|---|
| `pipes.csv` | `length`, `diameter`, `roughness` (required), `pressure_max`, `heat_transfer[W/m2/K]` |
| `short_pipes.csv`, `check_valves.csv` | None |
| `valves.csv` | `max_differential` |
| `resistors.csv` | `model` (`drag` uses `zeta[1]`, `diameter` and `fixed_loss` uses `pressure_loss`) |
| `regulators.csv` | Station limits (below), `differential_min`, `differential_max`, `pressure_set`, `gas_preheater_existing`, `open_loss_{inlet,outlet}_reference_flow` and `_source`, `open_loss_quadratic` |
| `cv_valves.csv` | `cv[Cv]`, `sizing_diameter`, `sizing_{forward,reverse}_{x_t,x_tp,piping_factor}[1]` (sizing is all or nothing, forward direction required) |
| `stations.csv` | Station limits, `fuel_gas_node`, `gas_cooler_existing`, `equipment` (required), `bypass_characteristic` (`native_check_valve`, `gaslib_open_valve`), `recycle_installed` |

Station and regulator limits include `inlet_loss_diameter`, `inlet_loss_drag_factor`, `inlet_loss_pressure`, the same three with the `outlet_` prefix, `inlet_min_pressure`, `outlet_max_pressure` and `internal_bypass_required`.

Station equipment files include coefficients and tabulated measurements.

- `compressors.csv` contains `station`, `id`, `drive`, `kind` (`turbo` or `piston`), `speed_min` and `speed_max`. Turbo compressors use `head_coefficients[gaslib]` (9), `efficiency_coefficients[gaslib]` (9), `surge_coefficients[gaslib]` (3), `choke_coefficients[gaslib]` (3) and `choke_efficiency`. Piston compressors use `operating_volume[m3]`, `max_torque`, `max_compression_ratio`, `adiabatic_efficiency` and `additional_volume_flow_reduction`. A row containing a column for the other type is rejected.
- `drives.csv` contains `station`, `id`, `kind` (`gas_turbine`, `gas_driven_motor`, `electric_motor`), `power_coefficients[gaslib]` and `energy_rate_coefficients[gaslib]`.
- `configurations.csv` contains `station`, `configuration`, `stage[1]`, `compressor` and `nominal_speed`. Use one row per machine. Rows in the same stage share a number.
- `equipment=true` requires at least one machine. Machines are rejected for a station with `equipment=false`.

Gas data belong to the entry and are independent of the case.

- `gas_sources.csv` contains `node` (role `entry`), `temperature`, `normal_density`, `molar_mass`, `pseudocritical_pressure`, `pseudocritical_temperature`, `calorific_value` and `heat_capacity_coefficients[gaslib]` (A, B, C in `cp molaire = A + B·T + C·T²`, J/(mol·K)). These are the bulk properties of `quality::GlobalGas`. A source with all these properties supports bulk gas transport.
- `gas_compositions.csv` contains `node`, `component` (core names such as `methane`, `nitrogen`, `carbon_dioxide`, …) and `mole_fraction[1]`. Fractions must sum to 1 within `1e-12`. Composition and bulk properties may coexist at the same entry, as in `GasSource`.

### Machine measurement points

Optional tables supplement the coefficients without fitting them. Each row describes one point. References missing from the station are rejected. Power values are rates of energy transfer.

| Table | Columns in export units |
|---|---|
| `compressor_points.csv` | `station`, `compressor`, `curve` (`characteristic` or `surge_line`), `speed[1/s]`, `inlet_flow[m3/s]`, `adiabatic_head[J/kg]`, optional `efficiency[1]` |
| `drive_power.csv` | `station`, `drive`, `speed[1/s]`, optional `ambient_temperature[K]`, `max_power[W]` |
| `drive_consumption.csv` | `station`, `drive`, `compressor_power[W]`, `fuel_consumption[W]` |

The three measured powers (`max_power`, `compressor_power` and `fuel_consumption`) must be nonnegative. A negative value prevents import and re-export. Characteristic curve axes remain signed. Spaces inside quoted IDs are significant and preserved on round trips.

Suction flow depends on local conditions. A value in `Nm3/h` cannot populate `inlet_flow`. The table test checks data preservation. Qualifying machine laws in simulation requires separate tests.

## Case files (optional)

With no case files, the importer returns only the network (`has_case = false`). As soon as any case file exists, `Network::validate_simulation` checks the case.

- `boundary.csv` contains `node`, `pressure`, `mass_injection` (positive for injection, negative for withdrawal) and `normal_volume_injection` (same sign, mutually exclusive with `mass_injection`). Supply at least one value per row.
- `station_commands.csv` contains `station`, `command` (`stopped`, `forced_bypass`, `in_service`), `bypass_direction` (`forward`, `backward`, independent of the command), `configuration`, a single setpoint chosen from `setpoint_outlet_pressure`, `setpoint_inlet_pressure`, `setpoint_inlet_mass_flow`, `setpoint_pressure_ratio`, `setpoint_speed` (with `setpoint_machine`), then `load_sharing[1]`, `ambient_temperature`, `fuel_lhv`, `cooler_setpoint` and `ramp_fraction[1]`. In-service parameters are rejected for `stopped` and `forced_bypass`.
- `station_fixed_speeds.csv` (`station`, `machine`, `speed`) and `station_electric_efficiency.csv` (`station`, `drive`, `efficiency[1]`) specify fixed speeds and electrical efficiencies for an in-service station.
- `regulator_commands.csv` contains `regulator` (regulator or Cv valve), `command` (`in_service`, `forced_bypass`, `directed_bypass`, `forced_closed`, `effective_cv`), `direction`, `pressure_setpoint`, `flow_setpoint`, `max_flow`, `droop[Pa/(kg/s)]`, `inlet_pressure_setpoint`, `min_inlet_pressure`, `max_outlet_pressure` and `cv[Cv]`. Columns irrelevant to the command are rejected.
- `closed_elements.csv` contains `element`.

## Errors and reporting

Every error is a `TableError` with the file, physical line (the header is line 1), column and message, for example `pipes.csv:3: colonne to: nœud inconnu "zz" (absent de nodes.csv)`. Header errors (missing unit, unknown column) refer to line 1. Core checks (`Network::validate`, `validate_simulation`) point to the row defining the object and include the core field in the message. Rejections cover unknown or duplicate IDs, missing or unknown units, nonnumeric or nonfinite values, out-of-range values, unknown columns or files, empty required cells and unknown manifest delimiters.

`ImportReport` lists files read with row counts, the delimiter and **assumptions**. For each blank column whose absence affects the model, it lists the affected rows and explains the effect (bound omitted, loss unspecified, missing `ramp_fraction` equivalent to 1). It explicitly identifies two defaults. An omitted `droop` in an in-service regulator command means 0 Pa/(kg/s), and normal volumetric flows use the core's reference conditions. Running `cargo run -p gazflow-io --bin tables-import -- DOSSIER` prints the report as JSON.

## Exporting GasLib to tables

`gazflow_io::v2::tables::export_dir(network, conditions, dossier)` writes a `Network` and conditions in this format using SI units and the `,` delimiter. Numbers use the shortest representation that round-trips exactly. `import_dir(export_dir(x))` reproduces `x` bit for bit apart from element order. Unsupported data raise a `NotCarried` error and are never silently dropped. Run `gaslib-to-tables NET [CS] DOSSIER --density KG_M3 [--scn SCN] [--pressure NOEUD=BAR]...` to export. The common normal density used to convert volumetric envelopes in GasLib files remains a study assumption.

## Examples and tests

- `docs/testing/corpus/synthetic/tables-three-nodes/` contains the network from validation case `v4_pandapipes_three_nodes` (`;` delimiter, lengths in km, pressure in bar). Import matches the JSON case and yields the same steady state within a relative tolerance of `1e-14`.
- `docs/testing/corpus/synthetic/tables-gaslib-11/` contains GasLib-11 exported by `gaslib-to-tables` with the conditions from `stations/gaslib11-service.json` (two in-service stations with speed setpoints). The network, conditions and steady state match (`1e-9`).
- `back/crates/gazflow-io/tests/tables_import.rs` covers the examples, round trips for GasLib-11 and 24 (in-service cases) and 40 (network), a synthetic network covering all element and command types, a GasLib-135 round trip (tabulated characteristics) and localized errors.

## Data outside the format

See also [limitations](../science/limitations.md).

- Equation of state, friction law, viscosity, gas temperature for the calculation and tolerances are calculation options separate from network data.
- Gauge pressures (`barg`), boundary volumetric flows under conditions other than the core's normal conditions, and energy flows.
- Conversion of volumetric flow bounds to mass flow. Specify bounds as mass flows and supply the density yourself.
- Time profiles, events and transient scenarios. The case describes a steady state.
- Detailed pipe geometry (elevation profile along a pipe, discretization) and map fields other than node coordinates. For a GIS layer, see [map import](cartographic-import.md).
- Multisource gas mixtures beyond the data supported by `GasSource` and injections using gas from a neighboring source (`injection_gas`).
- Multiple entries per file, native Excel formats and encodings other than UTF-8.
