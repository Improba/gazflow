# GazFlow documentation

[Project home](../README.md) · [Install GazFlow](../README.md#installation-and-verification) · [First study](quickstart.md#4-validate-a-nomination) · [Feature list](fonctionnalites.md)

Choose a starting point for your work.

| I want to… | Start here | Then check |
|---|---|---|
| Run a network study | [Engineers](#engineers) | Which limits bind and how much gas remains |
| Review the physical model | [Scientists](#scientists) | Assumptions, reference data and error bounds |
| Integrate or modify GazFlow | [Developers](#developers) | Reproducible inputs, contracts and tests |
| Decide whether it fits a use case | [Evaluators](#evaluators) | Coverage, measured performance and open questions |

## Engineers

The [step-by-step guide](quickstart.md) walks through the French interface.
[Choosing a study](parcours.md) explains when to use a steady-state calculation,
a nomination check or a transient simulation. For a worked example, start
with the question you need to answer.

| Question | Worked example | What to keep with the result |
|---|---|---|
| Can each exit receive the nominated flow? | [Daytime and peak on GasLib-11](examples/network.md#can-the-network-deliver-the-planned-flows) | Gas composition, station modes and pressure reference |
| Can we repeat a schedule? | [Day-ahead planning and linepack](examples/planning.md) | Lowest pressure, demand served, fuel and final inventory |
| Was an alarm delayed? | [Measurement replay](examples/monitoring.md) | Sample time, arrival time and gaps in the balance |
| How sensitive is blowdown to heat transfer? | [Vessels and pressure waves](examples/experiments.md) | Geometry, fluid, thermal assumptions and measurement trace |

For your own network, start with [geospatial layers](architecture/cartographic-import.md)
or [CSV tables](architecture/import-tables.md). Keep the [network revision and study archive](quickstart.md#6-import-edit-and-archive)
with the decision. To work offline, [export a calculation and replay it from the CLI](examples/network.md#running-calculations-without-a-browser).

## Scientists

Start with the [solver review](science/validation/review97.md) and the
[pressure margin example](science/validation/impact98.md). They show how
to distinguish a convergence check from an error that could change a
delivery decision. For cross-platform reproducibility, see the
[qualification study](plans/qualification-67-74.md).

1. Check [units and conventions](science/model/00-conventions.md), the [physical model](science/README.md) and its [limits](science/limitations.md).
2. Inspect [pipe flow](science/model/02-pipe.md), [station controls](science/model/04-station-control.md), [thermal coupling](science/model/05b-transient-thermal-coupling.md) or [gas quality](science/model/06-quality-energy.md).
3. Review the [numerical method](science/model/07-numerics.md) and the [time step and output frequency](performance.md#sampling-and-time-step). A pressure minimum can fall between two reported times.
4. Choose a [validation case](science/validation/README.md#choosing-a-check), identify the [type of evidence](science/validation/README.md#types-of-evidence-and-scope-of-acceptance-tests) and [reproduce the result](science/README.md#reproducing-a-result).

[Data sources](sources.md) · [Illustrations and attribution](assets/README.md) · [Core v2 design](plans/plan-noyau-v2.md) · [Core 0.2.x archives](archive/v1/README.en.md)

English copies of checksum-protected reports and protocols link to the
original evidence files. Use the original files when checking fingerprints.

## Developers

| Task | Reference |
|---|---|
| Find the code that owns a calculation | [Architecture and Rust workspace](architecture/overview.md) · [Design decisions](architecture/adr/) |
| Run a calculation from another tool | [Command line](quickstart.md#run-calculations-from-the-command-line) · [API v2](architecture/api-v2.md) · [OpenAPI](contracts/openapi-v2.yaml) |
| Save, replay or migrate a result | [Study format](contracts/study-v1/README.md) · [Export contract](architecture/export-contract.md) |
| Verify a change | [Development workflow](architecture/overview.md#development-workflow) · [Testing](testing/README.md) · [CPU budget](testing/cpu-budget.md) |
| Deploy GazFlow | [Web server](../deployment/README.md#web-server) · [Desktop](../deployment/README.md#desktop-application) · [Thread count](../deployment/README.md#thread-count) |

## Evaluators

Start with the [use case comparison with SIMONE](comparison.md). Follow a
case to the underlying test, including any rejected runs. Check whether
the data cover the intended operating conditions and whether the reference
is a measurement, a published curve or a constructed example.

- [Benchmark timings](performance.md) separate simulation time from startup, search and export.
- [Public validation data](plans/parite-donnees-publiques.md) and the [implementation plan](plans/plan-implementation-simone.md) distinguish completed work from outstanding acceptance tests.
- [Licensing](../LICENSING.md) covers individual, academic, evaluation and commercial use.
