# GasLib-135: how long does the local engine take?

The historical fingerprints of this campaign precede inventory correction. Use revision `0f47d54` to reproduce the engine outputs identically.

The initial comparison below describes the first binary. The engine now reuses the [direct states identical](../../../../../model/01-gas.md#reuse-a-direct-evaluation).

The envelopes `gaslib135-r001-1800-15.json`, `gaslib135-r1-1800-15.json`, `gaslib135-r5-1800-15.json`, and `gaslib135-r10-1800-15.json` correspond to the peaks of 0.01 %, 1 %, 5 %, and 10 %. They use the GasLib-135 revision from the local catalog `8ad00a5844050f5a129b01439edeba835d613c2f136888bf4afab5a3fa87d4b5`.

The generator converts `nomination_1` flow rates using the reference density D14, i.e., 0,7174442220849301 kg/m³. The 104 mass flow rates, absolute pressure of 6 MPa at `source_1`, and 29 forced branch stations reproduce the SHA-256 of the initial conditions D14 `b3dcfda7d31c61c6d772ab049a0ac9cc1fc9a006c674fa91c0c21e0c26f0da76`. Each profile explicitly defines 0 h, 12 h, and 24 h. Hourly dates add 1 to 24 hour shutdowns via the same linear interpolation. Other parameters adopt TR-BDF2 with double adaptive adjustment, a ceiling of 1,800 s, a minimum required duration of 15 s, a maximum mesh size of 2 km, methane at 288.15 K, and Colebrook-White friction.

## Deviations from benchmark D14

- The CLI uses GERG directly by default. The variant requires the same pressure table as D14. Both maintain the sequential assembly of the service. D14 uses an isothermal GERG table with 121 points and requires parallel assembly.
- The CLI catalog transforms declared flow bounds on the network using its default densities. D14 converts them using the benchmark densities. Injected and withdrawn values specified within envelopes retain the mass values from D14.
- `output_mode: requested` requests complete results only at hourly dates. D14 computes and stores detailed outputs at every accepted step. The CLI mode can be changed to `all_steps` while preserving the same termination dates.
- The command includes loading the catalog, steady-state initialization, pressure limit synthesis, and writing the result in JSON format. The timer starts before launching the binary and stops at its output. Image construction, compilation, and container startup are excluded.

## Comparison of the table and direct calculation

The first direct commands, prior to the addition of the option, took 30.23 s on the calm ramp and exceeded 90 s at 1, 5 and 10 %. The three exceeded delays correspond to an external interruption. These attempts provide neither information on final convergence nor on the numerical difference.

The following comparison uses a single optimized executable with IPOPT. Each process has access to two shared CPUs without reserved affinity. Two series can run simultaneously within a four-CPU ceiling. A direct execution per case serves as a numerical reference. The time is a single observation. With the table, a warm-up precedes three measurements, from which the median is published. The program checks response identity excluding the execution identifier for these four runs. Temporal results on a shared machine do not demonstrate a constant gain.

[File listings and fingerprints](cli.json)

| Rise | Steps rejected in each mode | Direct, one pass (s) | Table, median (s) | Table, extended after heating (s) |
|---|---:|---:|---:|---:|
| 0.01 % | 48 | 37.104 | 4.875 | 3.172 to 5.476 |
| 1 % | 61 | 122.451 | 8.184 | 7.683 to 8.432 |
| 5 % | 79 | 168.667 | 10.339 | 8.782 to 12.745 |
| 10 % | 90 | 128.797 | 13.600 | 12.542 to 16.249 |

| Rise | Maximum pressure deviation (Pa) | Upstream flow rate (kg/s) | Downstream flow rate (kg/s) | Inventory (kg) |
|---|---:|---:|---:|---:|
| 0.01 % | 0.002106 | 0.0000000002 | 0.0000000002 | 0.155582 |
| 1 % | 0.002226 | 0.0000000214 | 0.0000000214 | 0.156559 |
| 5 % | 0.003067 | 0.0000000675 | 0.0000000679 | 0.158755 |
| 10 % | 0.003966 | 0.0000001018 | 0.0000001107 | 0.158212 |

**Decision on this reference case.** The table shows the full process completed within 10 s on average over the first two ramps. The other two cases take more than 10 s. The calculation at 60 bar abs on `source_1` exceeds the pressure limit of `source_3` at the end of the first time step, and each subsequent step shows an overstep in both modes. The worst margin is close to −4.29 bar. Convergence therefore does not validate the day. [Test with another setpoint](consigne.md)

The differences are computed separately for the 24 hourly outputs. They neither measure a physical error on the field nor the maximum deviation between these dates. Direct comparison and the table share the same GERG model, mesh, and integrator. Both series use the same Intel Core Ultra 7 155H machine as the benchmark. The binary fingerprint is recorded to ensure both branches use the same executable.

## Reproduce on a local installation

Follow the [steps of benchmark D14](reproduction.md) for the GasLib files and the `record.json` record of an initial campaign simulation. Document `net135.json` is the response of `GET /api/v2/networks/GasLib-135` to the catalog used for launch. The [generator](preparer_d14.py) checks the fingerprint of mass conditions and the nomination file.

Execute from `back/` within the container using the [optimized binary](../../../../../../quickstart.md#run-calculations-from-the-command-line). The directory `out` must be new and writable. Input files are explicit. The [comparator](mesurer_cli.py) includes only `request.gerg_isothermal_table = true` in the second branch. Each call is limited to 360 s for this experiment.

```sh
support=../docs/science/validation/transient/b13/pointes/campagne
out=/results/cli
python3 -B "$support/preparer_d14.py" dat/GasLib-135.scn /results/record.json /results/net135.json --out "$out"
python3 -B "$support/mesurer_cli.py" target/release/gazflow-back "$out" direct
python3 -B "$support/mesurer_cli.py" target/release/gazflow-back "$out" pressure_table
python3 -B "$support/mesurer_cli.py" "$out" > "$out/comparaison.json"
```

The check covers pressures at the 135 nodes, flows at both ends of the pipes, and linepacks at the 24 common dates. Do not confuse differences between two GERG evaluations, [time-step differences](README.md), and [minimum differences](../minima.md). A negative pressure margin remains an overstep even when both calculations converge.

## Do the benchmark and the local solver properly resolve the same day?

For the four ramps, compare the first measured passage of the CLI with the table against the first measured passage of the benchmark at 1 800/15 s. At the common 24 dates, the 135 nodal pressures, the 170 upstream signed flow rates and the linepack are identical after JSON reading. The accepted time steps also coincide. This equality neither compares values at these dates, nor all internal fields, nor the cost of the two paths.

From this directory, the `runs` folder contains the [benchmark exports](reproduction.md). The correspondence can be verified with `python3 -B comparer_banc.py "$out" "$runs"`.

## Check the direct mode with exact cache.

The [second timer](cache_cli.py) reuses the four direct queries from the first benchmark and the calm day with table. It compares the entire JSON output of each query with the initial output of the same mode, after reading and serializing with sorted keys. Only the execution identifier is removed. No rounding or comparison threshold is applied. The [log](cache-cli.json) provides the fingerprints of the queries, the engine, and the normalized outputs.

The first direct case is executed three times, without excluding the first run. The other cases each undergo a separate measurement. The timers include loading, equilibrium, simulation, and writing. The two binaries are measured at distinct times on a shared machine. Duration variations are not entirely attributable to the cache. To reproduce the comparison, preserve in `$out` the folders from the first campaign and execute with the new executable from `back` within the container.

```sh
python3 -B "$support/cache_cli.py" target/release/gazflow-back "$out" /results/second > /results/cache-cli.json
```

| Rise | Mode | First binary (s) | With the new binary (s) |
|---|---|---:|---:|
| 0.01 % | Direct | 37.104 | 30.679 |
| 1 % | Direct | 122.451 | 63.408 |
| 5 % | Direct | 168.667 | 99.693 |
| 10 % | Direct | 128.797 | 147.113 |
| 0.01 % | Table | 4.875 | 3.402 |

The seven outputs of the new binary match their reference. In direct mode, at 0.01%, durations range from 28.991 to 33.563 s. With a 10% increase, the direct passage lasts 14.2% longer. On the table control, duration remains within the initial range. The table follows a distinct path from the cache. The medians refer to the calm day with table from the first binary and the calm day in direct mode from the new binary. The other values correspond to a single passage each.

On this network, temperature is constant, but pressure varies across many cells during computation. A state very close to a previous state still requires inversion if pressures differ. The speed of the [benchmark with compression](../../../../planning/cache42/README.md) therefore does not transfer to each scenario.
