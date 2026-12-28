# Examine a closure on an isolated pipe

The experimental command `gazflow-pipe` answers two questions: at which time step does the downstream pressure drop below the closure threshold, and what mass remains in the pipe after the event? It uses the [characteristic transport](../../../../model/02-pipe.md#characteristic-finite-volumes-on-an-isolated-pipe). The network calculation by TR-BDF2 and its archives retain their own methodology.

## Run a case

From the root of the repository, on a configured node for the project, launch

```sh
d=docs/science/validation/transient/ondes/suivi
docker compose run --rm --no-deps -T back cargo run --quiet --locked --release \
  -p gazflow-study --bin gazflow-pipe < "$d/etude.json" > resultat.json
```

The provided [case](etude.json) describes a horizontal pipe of 1,600 m in initial equilibrium. The downstream end is closed. The upstream pressure imposed follows a piecewise linear ramp in seconds and absolute Pa. The upstream closure occurs at the first downstream pressure sample strictly below the threshold. The 64-cell calculation yields `action_s = 6.75`. This triggering does not eliminate the violation of the independent downstream limit of 2,999,800 Pa.

Closure modes are mutually exclusive. Choose `{"kind":"never"}` to preserve the imposed upstream pressure or `{"kind":"at","time_s":6.75}` for a programmed closure. A measurement at the time of action describes the state before closure. The next time step accounts for the wall. For threshold detection, the calculation is restarted at half a step, then the exit times are aligned as on schedule R03. The system does not detect any crossing between two samples. In the absence of closure, the time `action_s` equals `null`.

The dates `profile_times_s` impose additional end-of-step times and may thus modify the sampling of the threshold. They are strictly increasing. The ramp covers the entire duration or at minimum the date of a programmed closure. The duration of a time step must remain strictly below the traversal time. An invalid input or step terminates the command with a non-zero exit code. Command-line program limits: 4 MiB of JSON input, 100,000 time steps, 50 million cells cumulatively across steps, and one million profile values per variable.

## Read the results

* `initial_mass_kg` provides the initial inventory. In `samples`, each time step yields the end time `t`, absolute pressures `inlet_pa` and `outlet_pa`, the upstream instantaneous flow rate `flow` in kg/s, and the inventory `mass` in kg.
* `inlet_kg` and `outlet_kg` are the integrated transfers during the time step. The signed defect `defect_kg` and the absolute maximum per cell `local_defect_kg` are used for conservation control.
* In `profiles`, each pair provides the pressure **relative to p₀** in Pa and the mass flow rate in kg/s, averaged over a cell. The order goes from upstream to downstream. `invariant_range_pa` covers both invariants at the end of the time step, including the initial state.

## Independent verification

The [reader](verifier_rust.py) sends to the binary only the geometry, commands, and schedule. It evaluates the outputs using the [contract R03](../../r03-web/README.md) and the [shifted profiles](../protocole.en.md). In the development container, build the binary and then use the Python reader with the binary path from the same environment.

```sh
cargo build --locked --release -p gazflow-study --bin gazflow-pipe
cargo test --locked -p gazflow-core --lib characteristic_pipe
cargo test --locked -p gazflow-study --lib characteristic_pipe
python3 -B ../docs/science/validation/transient/ondes/suivi/verifier_rust.py target/release/gazflow-pipe
```

| Cells | Closure on threshold | Maximum pressure error at downstream with closure | Maximum pressure error without closure |
|---:|---:|---:|---:|
| 64 | 6.75 s | 5.85742 Pa | 0.000061 Pa |
| 128 | 6.6875 s | 2.92877 Pa | 0.000019 Pa |
| 256 | 6.65625 s | 1.46440 Pa | 0.000005 Pa |

Compared to the dissipative reference, the six trajectories satisfy the pressure, flow rate, and mass thresholds. The largest refinement ratio on criteria R03 is 0.507 for a limit of 0.6. Among the sixteen tests with shifted fronts, the largest L¹ norm ratio is 0.420 for a limit of 1/√2. These observations pertain to a single initially steady-state pipe with a single closure front followed. The [network simulation results TR-BDF2](../../r03-web/reproduction.md) and the [tracking limits](README.md) remain applicable.

## Verify the interface and the six exports

In the transient page, open **Closure on an isolated pipe** then **Load closure example**. Select the mesh, the maximum duration per time step, and the closure threshold. After computation, **Export the pipe folder** preserves the request, result, and downstream limit. The service accepts up to 4,096 cells, 10,000 time steps, and a cumulative total of two million cells. The limits apply simultaneously.

To automate the control, use an isolated test service without authentication with an interface of the same version. The interface server must transmit requests `/api/v2` to the service. From the root, with Chromium and Playwright installed, adjust the test origin and, if necessary, define `PLAYWRIGHT_MODULE` with the module path.

```sh
d=docs/science/validation/transient/ondes/suivi
out=$(mktemp -d)
export GAZFLOW_FRONT_URL=http://127.0.0.1:9000
export PIPE_STUDY_DIR="$out/essais"
node scripts/test-characteristic-pipe.cjs > "$out/replay.log" &&
python3 -B "$d/verifier_web.py" "$PIPE_STUDY_DIR" "$out/replay.log" > "$out/web.json"
```

The browser controls the displayed values and compares each export against the service response. The Python reader verifies the fingerprints of the six folders and the session, then reapplies the numerical criteria. The two tested thresholds allow distinguishing a closure from the absence of action. The six downstream pressure decisions are unfavorable.

The six interface tests on Chromium 141 reproduce the action instants, minimum pressures, inventories, and balances of the program. The curve represents the downstream pressure minus the lower limit. The segments connect the measurements. At 64, 128, and 256 cells, the first measurement strictly below the limit occurs at 6.5 s, 6.4375 s, and 6.40625 s, respectively. The vertical line marks the action. The upstream closure does not protect the downstream pressure in this example. Its wave does not reach the downstream side before 8 s.
