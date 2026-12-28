# Features and usage modes

[Documentation](README.md) · [Getting started](quickstart.md) · [Choose a study](parcours.md) · [Sources](sources.md) · [Limitations](science/limitations.md)

GazFlow calculates pressures, flows, linepack and, on request, gas
temperature and composition in a transmission network. It supports
offline studies of intact pipes carrying single-phase gas at subsonic speeds.

## Usage modes

| Mode | Purpose | Availability |
|---|---|---|
| **Web** | Full browser interface, shared archives, job queue, optional roles | On `main`, with Docker. [Getting started](quickstart.md) · [Shared server](../deployment/README.md#web-server) · [Protected access](testing/access-and-restore-d06.md) |
| **Command line** | Run calculations from a JSON file without a server or browser | On `main`. [Commands](quickstart.md#run-calculations-from-the-command-line) |
| **REST API** | Integrate with another tool using the same calculations as the interface | On `main`. [Guide](architecture/api-v2.md) · [OpenAPI contract](contracts/openapi-v2.yaml) |
| **Desktop** | Same interface and engine on a Linux or Windows workstation without Docker | Available with Linux and Windows installers including IPOPT. [Installation and build](../deployment/README.md#desktop-application) |

The command line covers a subset of the interface.

| Command | Study |
|---|---|
| `gazflow-back run` | Steady state, nomination validation (with IPOPT), transient simulation |
| [`gazflow-back stock`](quickstart.md#restore-linepack-using-source-setpoints) | Adjust inlet pressure or flow ramps to reach a linepack target, then verify at a finer time step. Local command outside protected mode. |
| `gazflow-back vessel` | Vessel blowdown |
| `gazflow-back tube` | Expansion wave in an isolated nitrogen tube |
| `gazflow-back replay-shift` | Replay a synthetic monitoring shift |
| `gazflow-back backup` and `restore` | Back up and restore the database |
| `gazflow-pipe` | Closure on an isolated pipe |
| `tables-import`, `gaslib-to-tables`, `cartography-import` | Check and convert networks |
| [`gazflow-campaign.py`](testing/campaigns-b11.md) | Submit and track batches of runs on a running server |

Use the interface or API for nomination comparisons, capacity, N-1 outages,
calibration and transport planning for today and tomorrow (D/D+1).

## Network

| Feature | Details |
|---|---|
| Import | GasLib (`.net`, `.cs`, `.scn`), [CSV tables](architecture/import-tables.md), [geospatial layers](architecture/cartographic-import.md) in CSV, GeoJSON or Shapefile format |
| Assets | Pipes, short pipes, valves, check valves, resistors, regulators, Cv valves, compressor stations |
| View | Cesium map for geographic coordinates, schematic otherwise |
| Edit | Add an asset, split a pipe, compare a draft with a [saved revision](testing/network-editor-b08.md) |
| Export | Network CSV tables |

## Steady-state studies

| Feature | Results |
|---|---|
| Steady state | Absolute pressures, signed flows, margins and operating mode for each component |
| [Validate a nomination](science/model/08-nova.md) | Operating point verified by a second hydraulic calculation, proven infeasibility or undetermined feasibility |
| Compare two nominations | Verdicts and margins on the same network |
| Capacity at an exit | Largest fraction tested and verified, up to the requested factor |
| N-1 outages | Remove one pipe, valve, regulator, station, machine or inlet at a time, keeping controls fixed or readjusting them |
| [Calibrate](science/model/09-calibration.md) | Roughness or efficiency by pipe group from pressures and flows, with intervals and identifiability diagnostics |

Nomination validation, comparison, capacity and N-1 require an engine
built with IPOPT, as provided in the server image.

## Stations and regulators

| Feature | Details |
|---|---|
| Station control | Off, bypass or active |
| Active setpoint | Downstream pressure, upstream pressure, flow, pressure ratio or machine speed |
| [Model level](science/model/04-station-control.md#modeling-levels) | Unconstrained, generic envelope or detailed catalog covering turbocompressors, reciprocating compressors, stages and configurations |
| [Drive](science/model/04a-drives.md) | Gas turbine, gas engine or electric motor, including consumption and fuel withdrawal |
| Regulator | Active, bypass, closed or effective Cv |

The unconstrained and generic models provide preliminary power estimates
without drive consumption.

## Transient studies

| Feature | Details |
|---|---|
| Single or multiple days | Adaptive time step, linepack, extrema recorded at each step end |
| Profiles | Piecewise constant or linear flow, pressure, composition and injection temperature profiles |
| Maneuvers | Scheduled or triggered by a [pressure or flow threshold](testing/transient-timeline-b09.md) with delay and rearming |
| [Gas quality](science/model/06-quality-energy.md) | Tracking of all 21 constituents, origin of delivered gas, calorific value and Wobbe index |
| [Composition and hydraulics](science/model/06a-transient-quality-coupling.md) | Solved together at each stage by default |
| [Thermal model](science/model/05-thermal.md) | Heat exchange with the soil, pressure work, expansion cooling, optional thermal inertia of the wall and soil |
| [Pipe storage](science/model/02-pipe.md#thermal-relaxation-storage) | One default law covers rapid maneuvers and day-long runs. Gas temperature relaxes toward the wall temperature, giving the adiabatic speed of sound for rapid maneuvers and the isothermal limit for slow changes without tuning. With thermal coupling, heat exchange follows the thermal model. Use `pipe_storage: isothermal` or `isentropic` for the limiting cases. |
| Analysis | Linked curves, profile along a path, time map, constraint list, CSV table |
| Comparison | Differences between two days at common times, linepack by 24 h period |

## Planning

| Feature | Details |
|---|---|
| [D/D+1 plan](testing/transport-plan-c10.md) | Timestamped state, nominations and withdrawal forecast, followed by a renomination or outage from a cutoff time |
| Cost | Declared purchases, linepack, electricity and charges, compared only at equivalent service and linepack levels |
| [Batch runs](testing/campaigns-b11.md) | Persistent queue, cancellation and recovery after shutdown |

## Standalone studies

These studies cover a single device or tube independently of the network
in the form.

| Study | Result |
|---|---|
| [Reservoir autonomy](science/validation/transient/b07-reservoir.md) | Time when a limit is first reached and deficit |
| [Vessel blowdown](science/validation/transient/e06/cuve/etude/README.md) | Pressure and mass with or without heat exchange |
| [Closure on a pipe](science/validation/transient/ondes/suivi/commande.md) | Front propagation and threshold |
| [Nitrogen tube](science/validation/transient/e06/tube49/README.md) | First expansion wave at the sensors |
| [Rupture drill sheet](parcours.md#preparing-a-rupture-drill) | Incident geometry without accident simulation |
| [Hydrate profile](testing/hydrates-e08-profile.md) | Review of local states for methane and pure water |

## Study records and traceability

| Feature | Details |
|---|---|
| Run identity | Network and condition fingerprints, engine version, model options |
| Archives | JSON export, transient ZIP package for replay on another installation |
| Approval | Review and approval of a version under protected access |
| Monitoring | Review of a previously replayed record of balances, alarms and metering discrepancies |

## Research tools

These calculations are available as Rust library functions or scripts.
They have no forms in the interface and testing remains partial.

- [State estimation](science/model/12-offline-estimation.md) on a pipe or a [passive meshed network](science/model/estimation-d02-mesh.md)
- [Demand forecasting](testing/forecast-d03/README.md) and [look-ahead simulation](testing/anticipation-d04.md)
- [Pig tracking](science/model/pig-tracking-e02.md) at a prescribed speed
- [Reinforcement comparisons](science/validation/nominations/c08/README.md) on passive networks
- [Energy metering](science/model/comptage-energie-e04.md) by interval
- [Composition class refinement](science/model/sensibilite59.md#spatial-refinement-of-composition-classes) on selected pipes, preserving the setting at restart
- [Pipe selection from the steady state and time step caps after maneuvers](science/model/raffinement61.md) in the core Rust API
- Optional [indexed composition transport](science/model/transport63.md), serially or in two blocks under a quota, when the graph of components without storage permits it
- [Multilayer thermal startup](science/model/demarrage60.md) with step-by-step monitoring and optional damping of the next step
- [Control of external simulations](science/model/stock60.md) for studies with benchmark-specific initialization or instruments

## Available models

| Topic | Choices | Default |
|---|---|---|
| [Equation of state](science/model/01-gas.md) | GERG-2008, ideal gas, Papay, linear AGA | GERG-2008 |
| [Friction](science/model/02-pipe.md) | Colebrook-White, Hofer, Nikuradse | Colebrook-White |
| [Gas](science/model/01-gas.md) | Pure methane (G20), G25, H gas, B gas, blends with 10, 20, 50 and 100% hydrogen, or a user-defined composition | H gas in forms |
| [Transient pipe storage](science/model/02-pipe.md#thermal-relaxation-storage) | Thermal relaxation, isothermal, isentropic (outside coupled thermal simulations). Select via `model_options.pipe_storage`, with no form field | Thermal relaxation |
| [Time integration](science/model/07-numerics.md) | Backward Euler, TR-BDF2 | Backward Euler in the core |
| [Transient Newton assembly](science/model/newton60.md) | Internal selection, with the option to force the reference method in Rust | Auto for eligible TR-BDF2 stages with fixed gas composition and tabulated GERG, reference method elsewhere |
| [Composition coupling](science/model/00-conventions.md) | Predicted, or lagged by one step to replay an older run | Predicted |

## What GazFlow does not do

- Real-time network operation or safety decisions.
- Rupture, sonic flow or two-phase flow in a network.
- Mechanical startup of a machine or controller response.
- Certified metering.

There has been no comparison with operational measurements from a complete
network or with an installation of SIMONE. SIMONE comparisons use
[published results](sources.md#published-simone-results).
[Evidence by domain](science/validation/README.md)
