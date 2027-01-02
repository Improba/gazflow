# GazFlow

**Can a gas network deliver the requested flows through a demand peak?**

GazFlow simulates gas transmission networks. Check the pressure margin at
each delivery point, compare compressor settings and track how much gas
remains in the pipes at the end of the day.

[Get started](#installation-and-verification) · [Choose a study](docs/parcours.md) · [Documentation](docs/README.md) · [Validation](docs/science/validation/README.md)

![GazFlow showing the GasLib-11 network, gas composition, demand scenario and station settings](docs/assets/nomination-gaslib11.png)

*The [GasLib-11 example](docs/assets/README.md) has 11 nodes, eight pipes and two
compressor stations. The interface is in French. The English guides quote
the labels you will see on screen.*

## What you can study

| Engineering question | Study | Result to inspect |
|---|---|---|
| Can we meet every delivery commitment? | [Check a nomination](docs/examples/network.md) | Flow delivered and pressure margin at each exit |
| What if a compressor is unavailable? | [Run an N-1 study](docs/parcours.md#checking-a-delivery) | Affected exits and binding limits |
| Can we repeat today's schedule tomorrow? | [Compare transport plans](docs/examples/planning.md) | Fuel use, minimum pressure and final linepack |
| Could a missing reading explain an alarm? | [Replay measurements](docs/examples/monitoring.md) | Measurement times, balance gaps and estimated flows |
| How does cooling affect a vessel during blowdown? | [Compare physical models](docs/examples/experiments.md) | Pressure history, temperature and discharged mass |

GazFlow is for **offline engineering studies**. The network model covers
intact pipes carrying single-phase gas at subsonic speeds. Separate
experiments have their own assumptions. The results do not establish
suitability for real-time operation or safety decisions.

## Installation and verification

### Desktop

Follow the [Linux or Windows installation guide](deployment/README.md#desktop-application).
The desktop app bundles the same interface and calculation engine,
including IPOPT. You can run it without Docker.

### Local web application

Install Docker with Docker Compose. From the repository root, download
the public example and start the services.

```bash
./scripts/fetch_gaslib.sh GasLib-11
./scripts/dev.sh
```

Open [GazFlow](http://localhost:9000) once the build finishes. Check
[server health](http://localhost:3001/api/health) if the interface cannot
reach the API. For a shared installation, see [web deployment](deployment/README.md#web-server).

## First study

A *nomination* specifies the flows to inject and withdraw. Compare two
nominations on the same network to see when compression becomes necessary.

1. Open **Étude de réseau**, select the original **GasLib-11** network and choose **Nomination**.
2. Select **Charger le jour**. Check that the gas is **G20, méthane pur**
   and the withdrawal factor is **1**. Select **Vérifier la nomination**.
3. Repeat with **Charger la pointe**. Compare the station modes and the
   pressure margin at `exit01`.

Both stations operate in bypass during the daytime example. At peak
demand, both are active and the pressure at `exit01` is **0.27679 bar**
above the requested minimum. The network itself has separate pressure
limits. The [worked example](docs/examples/network.md#can-the-network-deliver-the-planned-flows)
explains how to read both margins.

If the solver reports **Faisabilité indéterminée**, the search found no
verified operating point. Feasibility remains open. See the
[verdict guide](docs/quickstart.md#interpret-the-verdict).

For a transient study, start with the defaults. Check
[which pressure peaks the curve omits](docs/testing/transient83.md)
before changing the [resolution settings](docs/architecture/refinement71.md).

To stop the local services, run `./scripts/stop.sh` in a second terminal
at the repository root.

### Running calculations without a browser

Export `calcul.json` from **Calcul en ligne de commande**. With the
binary installed and the same network data available, run this from `back/`.

```bash
gazflow-back run calcul.json > resultat.json
```

The [CLI guide](docs/quickstart.md#run-calculations-from-the-command-line)
includes Docker examples and exit codes. The [HTTP API](docs/architecture/api-v2.md)
is available locally at `http://localhost:3001/api/v2`.

## Scientific foundations

The [physical model](docs/science/README.md) describes one-dimensional
pipe flow, gas properties, thermal exchange and station controls.
[Transient studies](docs/science/README.md#transient-pipe-storage) track **linepack**, the mass of gas held in the pipes.
A schedule can meet demand by drawing down linepack, so compare plans at
equivalent service and final inventory.

The [validation matrix](docs/science/validation/README.md) distinguishes
analytical checks, numerical comparisons and measured data. Check the
[model limitations](docs/science/limitations.md) and [how numerical errors affect a pressure margin](docs/science/validation/impact98.md) before
applying a result to another network.

## Performance

<!-- chiffres:GasLib-135-4197 -->
For a simulated day on **GasLib-135**, the median solver time was
**3.450 s** in the [isothermal benchmark](docs/science/validation/benchmarks/d14-full-networks/pool66/README.md)
with all 29 stations in bypass. On **GasLib-4197**, one run with thermal
relaxation and a maximum step of 75 s took **1,169 s**, excluding the
setpoint search. These workloads differ in physics as well as size.
<!-- fin:GasLib-135-4197 -->

See [benchmark conditions, targets and reproduction](docs/performance.md).

## Documentation

| Reader | Start here |
|---|---|
| Engineers | [Step-by-step guide](docs/quickstart.md) · [Study selection](docs/parcours.md) · [Features](docs/fonctionnalites.md) |
| Scientists | [Equations](docs/science/README.md#principles) · [Validation](docs/science/validation/README.md#choosing-a-check) · [Data sources](docs/sources.md) |
| Developers | [Architecture](docs/architecture/overview.md) · [OpenAPI](docs/contracts/openapi-v2.yaml) · [Tests](docs/testing/README.md) |
| Evaluators | [Coverage and open questions](docs/comparison.md) · [Measured performance](docs/performance.md) |

See the [documentation index](docs/README.md) for worked examples and reproducible studies.

## Development

The Rust workspace separates the solver, data import, studies and server.
The frontend uses Vue, Quasar and Cesium. Run Cargo and npm inside Docker.
The [development guide](docs/architecture/overview.md#development-workflow)
covers the test data, build and verification commands.

## License

GazFlow `1.0.0-rc` is source-available under the [GazFlow Public License v1.0](LICENSE).
Personal and noncommercial academic use is free. See the
[licensing guide](LICENSING.md) for evaluation terms and
[commercial licensing](COMMERCIAL-LICENSE.md) for enterprise use.
