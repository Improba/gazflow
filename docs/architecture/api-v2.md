# Calculation API v2

The [OpenAPI contract](../contracts/openapi-v2.yaml) describes the studies and the formats exchanged with the server. Each request specifies the network by ID and supplies an absolute pressure condition in every hydraulic component. Withdrawals are negative and expressed in kg/s. If you select a named preset, the response lists its expanded options. A request with explicit options specifies the gas model and solver parameters. The [JSON examples](../contracts/v2/steady-examples.json) illustrate a steady-state study with a prescribed pressure boundary. The fingerprints and run ID in this example are illustrative.

A calculation response includes the status, run ID, units and model stamp. Pressure is absolute and expressed in Pa. Normal volumetric flow in m³/s refers to the temperature and pressure in `model_stamp.model_options.reference_conditions`. When the calculation converges, the server publishes mass and volumetric flow rates together. A gas quality calculation also reports the energy flow rate in W. A numerical failure returns residuals and a structural problem returns the relevant IDs. The schema distinguishes these diagnostics from publishable values.

The core validates pressure profiles, device geometry and compositions. The schema can check that at least one pressure is prescribed. Checking for a prescribed pressure in each component requires the network topology. The request options apply throughout the run.

The Docker check validates the OpenAPI structure and tests both valid and invalid examples. Run it from the repository root.

```sh
docker run --rm -v "$PWD:/repo:ro" python:3.12-slim sh -ec \
  'pip -q install openapi-spec-validator==0.7.2 PyYAML==6.0.2 && python /repo/scripts/check-openapi-v2.py'
```

## Origins, limits and errors

The UI calls the API from its own origin, using the same process in deployed and desktop installations and a development proxy on port 9000. The server grants no CORS permissions by default. `GAZFLOW_CORS_ORIGINS` lists the exact origins allowed to call the API from another site (`https://outil.exemple.fr`, no path, `*` rejected), with the `Authorization` header in protected mode.

Without an access file, the server also checks two headers because a page open in an engineer's browser can reach a local port.

- `Host` must specify `localhost`, `127.0.0.1`, `[::1]` or a name listed in `GAZFLOW_ALLOWED_HOSTS` (comma-separated names without a scheme or port). Any other name receives 403 with `field: "host"`, blocking DNS rebinding.
- `Origin`, if present, must use one of these hostnames or appear in `GAZFLOW_CORS_ORIGINS`. Any other origin, including `null`, receives 403 with `field: "origin"`. This also applies to multipart imports and WebSocket handshakes, which bypass CORS preflight.

Non-browser clients (curl, scripts, campaigns) that omit `Origin` remain eligible. In protected mode, the bearer token suffices. The server checks neither `Host` nor `Origin`.

Before allocating resources, the server rejects steady-state, transient, calibration, NoVa and outage studies with HTTP 400 if they exceed any of the following limits. Environment variables control the limits.

| Quantity | Default | Variable | Error field |
|---|---|---|---|
| Pipe cells, Σ max(1, ⌈L/Δx⌉), including the default mesh | 2,000,000 | `GAZFLOW_MAX_CELLS` | `closure.max_cell_length_m` |
| Simulated duration | 31 days (2,678,400 s) | `GAZFLOW_MAX_DURATION_S` | `duration_s` |
| Admission step count, by default ⌈`duration_s` / `step_control.max_seconds`⌉ | 2,000,000 | `GAZFLOW_MAX_STEPS` | `solver_options.step_control.max_seconds`, `post_jump` or `step_windows` |

These defaults accommodate every case in the repository with ample margin. GasLib-4197 has about 44,000 cells at 100 m and at most 364,000 with the default mesh. A day at 37.5 s takes 2,304 steps. An invalid setting prevents startup.

A request body exceeding its route limit receives 413 in the common error format, for example “requête de 33 Mio au-delà de la limite de 32 Mio de cette route” (the request exceeds the route limit). Limits are 32 MiB for `PUT /networks/{network_id}`, `/simulate/*`, `/jobs`, `/calibrate`, `/nova/*` and `/studies/n-1`, 64 MiB for imports, study packages and `/exports/read`, 16 to 256 KiB for isolated benchmarks (tube, vessel, characteristic pipe) and 2 MiB for other routes. A GasLib-4197 revision sent by the editor occupies 2.2 MiB. Rejected JSON receives 400 with “JSON invalide :” or “JSON mal formé :” followed by the path and cause. Other header and parameter rejections use the same format. Map reader failures return a short reason without a Python traceback or server path. The log records the details.

For a published calculation, the response matches the JSON text stored for `GET /runs/{run_id}/export` byte for byte.

## Local calculation

The [command-line engine](../quickstart.md#run-calculations-from-the-command-line) reads a `gazflow-calculation/v1` JSON envelope. The four required fields are `schema_version`, `network_sha256`, `kind` and `request`. The last field contains the HTTP body of `POST /api/v2/simulate/steady` for `steady`, `POST /api/v2/simulate/transient` in `batch` mode for `transient` or `POST /api/v2/nova/validate` for `nova`. The run invokes the same processing routines in an isolated catalog with no HTTP listener. The network fingerprint must match the one in the envelope.

In the network catalog, `local_catalog` indicates whether the installed network supports local calculations. `local_nomination_sha256` maps available local nominations to the fingerprints of their parsed data, including densities. For a nomination referenced by ID, copy the corresponding value into `request.nomination_sha256`. This field is optional over HTTP and required for this reference in the CLI. The engine verifies it before the search. Omit the field for a nomination included directly in the request.

The optional [`demo_profile`](demo72.md) in a network catalogue entry lists the nominations that can omit both `verification_pressure_node` and `verification_initial_pressure_pa_abs` for that revision. All other nominations require both fields.

An accepted run returns `gazflow-calculation-result/v1` with `kind`, `network_id`, `network_sha256`, `result` and `replay`. The `result` body follows the HTTP contract. Hydraulic replay is present for a verified nomination and `null` otherwise. Local IDs are specific to this run. The server stores no study package.

## Transient calculations over HTTP and WebSocket

The optional `gerg_isothermal_table` field applies to HTTP requests, streaming and local calculations. When `true`, it selects the D14 benchmark pressure grid for GERG-2008 at fixed temperature and composition. Preparation rejects other models, composition transport and thermal coupling. The result includes `model_stamp.eos_evaluation = pressure_table`. The grid contributes to the conditions fingerprint. Omitting the option or setting it to `false` preserves direct evaluation and earlier fingerprints. The format of the B14 active-network days remains unchanged.

The engine selects [Newton Auto](../science/model/newton60.md) for eligible TR-BDF2 stages with this table. Retaining an active law or taking an Euler restart step restores the reference assembly. This choice is internal to the engine. Request, response and model stamp formats stay the same.

[Composition transport](../science/model/transport63.md) retains the legacy traversal by default. The Rust application can select serial indexed traversal or supply a two-thread pool. [Time and space resolution](../science/model/raffinement61.md) settings are Rust core options. Restarting the driver at 23 h remains restricted to the validation benchmark. These changes leave the HTTP contract unchanged.

For a [local transient calculation](../testing/calcul-transient.json), select `kind: "transient"` in the calculation envelope. The `request` field uses `POST /api/v2/simulate/transient` with `delivery: "batch"` required. The result retains the schedule, status and published steps. Exit code 0 indicates convergence, even if a bound was crossed. Exit code 3 preserves the diagnostic on interruption.

`POST /api/v2/exports/read` also accepts local transient results up to 64 MiB. All six envelope fields are required, `replay` must be `null` and the fingerprint must match `result.model_stamp.network_sha256`. The response uses the `gazflow-export/v2` envelope and preserves the raw result. Reading creates no archive. Matching fingerprints certify neither the file's provenance nor its accuracy.

The optional `summary.node_pressure_limits` field records the number of bounded nodes, coverage, steps with violations, worst margin and first observed violation. Older archives may omit it. See [margin conventions and sampling limits](../science/model/07-numerics.md#pressure-and-linepack-at-end-of-time-step).

A transient study specifies duration, boundary time profiles and the origin of the initial state. For a supplied state, each pipe's spatial profile contains position, absolute pressure and mass flow at mesh points. A regulator setpoint is a timed event. Time profiles specify their interpolation and times in seconds. The core checks bounds, time ordering and compatibility with the network.

[Optional refinement](refinement71.md) adds step ceilings after startup and boundary jumps (`post_jump`) or within timed intervals (`step_windows`). Admission counts each interval and gap separately and charges the post-jump ceiling over the whole study. With composition tracking, `parcel_refinement` can divide the class width of `parcel_reduction` on pipes chosen from the steady state. The result reports the selection in `refined_parcels`.

In deferred HTTP mode (`delivery: stream`), the 202 response provides the WebSocket path to open and can report the same selected mesh as the batch response. The web client treats out-of-order steps, contradictory progress counters and malformed terminal envelopes as interruptions. The [resolution display](../testing/transient83.md) uses the accepted-step summary even when the user requests fewer outputs. The server sends one frame per published result followed by a terminal message. After archiving, a new connection replays results from SQLite. Pipe inlets and outlets each have their own mass and normal volumetric flow rates.

The optional `output_mode` field selects the steps published in `accepted_steps`, the WebSocket stream and the archive.

- `all_steps` (default) publishes every accepted step, even when `output_times_s` is supplied.
- `requested` publishes each positive time in `output_times_s` and the end of the study once. An omitted or empty list requests only the final state. For a 600 s study with `"output_times_s": [200, 400]`, this mode publishes results at 200, 400 and 600 s.

The batch response and terminal message report the total number of accepted steps (`accepted_step_count`) and the last time reached (`last_accepted_time_s`, or `null` if no step was accepted). On failure, previously published outputs remain available together with the reason. If the preceding study stops at 350 s, only the output at 200 s is available and the last accepted time is 350 s.

The `summary` field in the result and terminal frames contains [balances and extrema](../science/validation/transient/README.md) accumulated before output selection. New studies have a [ZIP package](../contracts/study-v1/README.md) available via `GET /api/v2/runs/{run_id}/study`. The receiving server accepts this ZIP via `POST /api/v2/studies/replay` and recomputes states with fixed controls.

Profiles hold values constant or interpolate linearly between points, starting at 0 s. A jump and a ramp can coincide. Events open, close or reconfigure a device. To isolate a pipe while retaining its inventory, use a separate shutoff device. `output_times_s` specifies additional required step endpoints for the solver. The list accepts distinct times from 0 to `duration_s` inclusive in any order. The initial state at 0 s does not count as a step and an explicitly requested end time appears only once. A time too close to an event or another step can conflict with the minimum admissible step size. Keep the same list to compare both modes on the same integration schedule. The stamp identifies the network revision, initial state, boundary schedule and duration.

The `conditional_events` field defines conditional events through an observed quantity (node pressure or element inlet flow), a threshold, a direction, an optional reset, a delay and an action. Each trigger is reported with `trigger_time_s`, `bracket_start_s` and `tolerance_met`. `step_control` selects adaptive or fixed stepping (`adaptive: false`), and `error_estimator` selects step doubling or the embedded estimator. Without `max_cell_length_m`, the server infers the cell length and reports it in `mesh`. Regulator commands accept `inlet_pressure_setpoint_pa_abs`, `min_inlet_pressure_pa_abs` and `max_outlet_pressure_pa_abs`. Station commands accept `ramp_fraction`. The contract also describes `injection_gas` and `quality.global_gas` for gas defined by bulk source properties. The server's transient result does not yet include node mixtures. See the [OpenAPI contract](../contracts/openapi-v2.yaml) for the full schema.

`model_options.pipe_storage` selects the transient pipe storage law. With the default `thermal_relaxation`, gas temperature relaxes toward wall temperature over a calculated heat transfer time (adiabatic sound speed for a rapid maneuver, isothermal for a slow change). The other choices are `isothermal` and `isentropic`, the latter representing the no-heat-transfer limit with a fixed initial reference. The Courant lower bound and default cell size use the adiabatic sound speed except in `isothermal` mode. With `thermal`, relaxation uses parcel temperatures and the study heat transfer model (overall coefficient to the soil or radial film to the wall). The server rejects `isentropic` with 400. Requesting `isothermal` with `thermal` retains isothermal storage with a one-step lag. `model_stamp` always names the law. If absent in older stamps, the law is `isothermal`. A study package also names the law in `scenario.json`, and replay uses `isothermal` for older packages that omit it. See [storage with thermal relaxation](../science/model/02-pipe.md#thermal-relaxation-storage).

`solver_options.composition_coupling` defaults to `predicted` in new requests. Its absence in a stamp or [older package](../contracts/study-v1/README.md#reading-earlier-versions) indicates `lagged`. The server applies this rule before comparing or replaying the scenario. Comparison ignores the optional initial zero in the schedule.

Thermal and gas quality studies enable their flags in `model_options` and declare data in `closure.thermal` and `closure.quality`. The server reports calculated temperatures and signed energy flow rates in W on a higher heating value basis. In transient quality calculations, both rates per pipe use the composition tracked at the port in the actual flow direction. Volumetric metering for ISO 6976 properties uses the declared quality reference.

Tracking composition or enthalpy requires a traceable steady-state initialization. `injection_composition_knots` and `injection_temperature_knots` introduce changes in prescribed values at the specified times. In thermal calculations, a positive injection requires a temperature specified in the schedule, configuration or imported network. Transient tracking uses mass-based injection and withdrawal conditions.

## Transient campaigns

The [persistent queue](../testing/campaigns-b11.md) accepts a campaign ID and a `batch` transient request via `POST /api/v2/jobs`. Resubmitting the same study under the same key is idempotent. Read the summary via `GET /api/v2/jobs/{id}`, then page through `GET /api/v2/jobs/{id}/blocks`. Queue status and numerical verdict are separate. `POST /api/v2/jobs/{id}/cancel` ends a pending or running job. Steady-state and NoVa calculations use the shared Rust service and retain their synchronous routes.

## Independent storage

`POST /api/v2/studies/reservoir` calculates the [endurance and mass balance](../science/validation/transient/b07-reservoir.md) of an ideal isothermal reservoir. It accepts a capacity envelope as a function of inventory and a sequence of flow phases. The response directly returns the initial state and phase results without archiving.

## Nitrogen expansion in an isolated tube

`POST /api/v2/studies/tube` accepts the same JSON as `gazflow-back tube fichier.json` and `gazflow-back tube -` on standard input. This analytical benchmark assumes an isolated straight tube with closed ends and sonic flow at both rupture openings. Sensor positions are measured from the left end and absolute pressures are in Pa.

The report covers 121 times through the first wave return to either opening. At each time, pressures follow the input sensor order and discharged mass accumulates flow through both openings. A theoretical reflected wave arrival time at a sensor may exceed `horizon_s`. The time series stop at this horizon.

The calculation is synchronous and creates no archive. A protected server requires the editor or administrator role and logs the call. Requests are limited to 16 KiB. Network data and accident scenarios fall outside the contract.

## Nominations, outages and calibration

A nomination specifies signed mass injections as fixed values or bounds. A feasible verdict returns the run that replayed the controls, the pressure boundary, the resulting flows and margins. A search that exhausts its attempts retains its diagnostics. An infeasible verdict requires a balance or isolation proof. Capacity responses identify the trials actually run.

A machine outage identifies both the machine and its station. In fixed-control mode, each case returns the steady-state result and islands. With adjustable controls it returns the search verdict. Calibration specifies parameters shared by each pipe group and the positive bounds for their logarithmic transformation. Each measurement specifies its unit and uncertainty. Gauge pressure includes its atmospheric reference and normal volumetric flow includes its reference conditions.

The `POST /api/v2/calibrate` report contains estimated parameters and pressure and flow statistics in SI units, with the declared standard deviations used to calculate weighted residuals. Intervals and covariance are statistically unavailable when set to `null`, for example in the case of rank deficiency or when a parameter reaches a bound. `rejected_rows[].index` identifies the measurement by its zero-based position in the submitted list. The NoVa search and outage routes are available with the `nlp-ipopt` server feature.

## Networks and imports

`GET /api/v2/networks/{network_id}` returns nodes, directed edges, station equipment, source properties and the fingerprint for that revision. An edit via `PUT` supplies the previously read fingerprint and the complete new topology. The server checks IDs, references and physical parameters before publishing the revision. A concurrent edit based on a stale fingerprint receives HTTP 409.

The [CSV table format](import-tables.md) uses `POST /api/v2/networks/import` with `format=tables` and one part per table. `POST /api/v2/networks/{network_id}/tables` checks the requested revision and exports the tables as a ZIP.

For a GasLib import, the form includes the network file and, when available, the machine catalog and nomination. The `atmosphere_pa_abs` field defines the conversion from gauge to absolute pressure. For map imports, the two parts specify node and edge layers. Supply a shapefile and its companion files in one ZIP archive per layer. The JSON mapping specifies columns, units, defaults and coordinate systems. The receipt identifies the values actually applied and the imported nominations. See the [export contract](export-contract.md) for study results.

## Migrating from v1

| Use | Legacy API | API v2 |
| --- | --- | --- |
| Network | Global active network | `network_id` in each study and revision fingerprint for reads and edits |
| Pressure | `pressure_bar` depending on the legacy endpoint | `conditions.pressure_pa_abs` in absolute Pa. Multiply absolute bar by 100,000 |
| Network flows | Normal volumetric flow | Signed injections in kg/s. Outputs also include m³/s at the reference conditions in the stamp |
| Calculation conditions | Session settings including global compressor map mode | Preset or explicit options and request-specific controls. Options are returned in `model_stamp` |
| Transient | `/api/simulate/transient` and legacy responses | `/api/v2/simulate/transient`, time in seconds, port flows, inventory in kg, `stream` option |
| Nomination verdict | Legacy result and codes | `/api/v2/nova/validate`, `outcome.verdict` and `run_id`. `replay_run_id` identifies the verified solution if one exists |
| Calibration | Legacy measurements and statistics | `/api/v2/calibrate`, RFC 3339 timestamps, uncertainty and metrology per measurement, separate statistics |
| Export | `/api/export/{simulation_id}?format=…` | `/api/v2/runs/{run_id}/export` with content negotiation. `/api/v2/exports/read` reads existing archives |

The binary exposes the v2 calculation routes. The `GET /api/health` availability check remains accessible to deployment probes. JSON v1 archives remain readable with their model label.
