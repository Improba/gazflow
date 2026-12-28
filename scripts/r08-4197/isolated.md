# R08 · Isolate three commands after the rejections of C and D

C at froid and [D with the initial guess of B](restart.md) failed on the same objects, `controlValve_28` and `sink_178`, with the same diagnosis `ill_posed`. The SHA-256 fingerprint of journal D is `0b418f79c02448522c5f70689812b7b88f9db1e9887787ab4eb1204f72e2902c`. This repetition excludes a successful resolution solely due to the availability of B in this test. It neither proves the absence of a solution nor the impossibility of delivering `sink_178`. The outlet setpoints of the regulator and node were already exceeded in A and in B.

A [distinct test](../../back/crates/gazflow-io/tests/r08_4197_isolated.rs) performs three independent steady-state cold starts in table order. Each starts with a setpoint of 141 825 Pa absolute on departure 116 and adds only one control action to regulator B. No restart of a previous state, demand modification, threshold reduction, or temporal integration is applied.

| Case | Departure added | Output | Setpoint of the gate (Pa abs) |
| --- | --- | --- | ---: |
| E17 | `controlValve_17` | `sink_616` | 476 325 |
| E62 | `controlValve_62` | `sink_349` | 276 325 |
| E120 | `controlValve_120` | `sink_970` | 301 325 |

The [reader](isolated.py) checks historical logs, the three distinct cases, the network, the gas, the reconstructed control B, and the setpoints. For each successful resolution, it applies the [checks of C](group.md) to the two commanded departures and also verifies the service, the direct flow, the opening loss to within 1 Pa, and the flow bounds of the other two departures and departure 28. Pressures, flows, margins, mode changes, floating references, and both appearing or corrected oversteps are compared against B. Physical limits receive no tolerance. Any new pressure overstep, overall floating reference change, or service failure excludes the isolated effect. Persistent oversteps exclude feasibility in pressure.

A control that would alone reproduce the rejection of C and D would trigger the same diagnosis in this experiment. It would not necessarily be the primary cause of the numerical difficulty. If the three tests converge, their individual success does not prove simultaneous success. Test ends after these three trials.

## Experimental observation of Newton

An optional external instrumentation, outside the delivery, observes the departure 28 before the first cold step, upon its completion, and at the last failed iteration prior to potential requalification. The sensor records the Newton ratio, the two pressures, the flow rate, the solved injection for this iteration of quality, and the scales. It modifies no equation. The pressure branch used by the connectivity diagnostic is that of the minimum. Newton may employ another derivative during its progression.

The projection argument is the flow rate divided by its scale minus the pressure deviation divided by its scale. The deviation equals the downstream pressure minus the upstream pressure plus the two losses, i.e., 150,000 Pa added to the downstream minus upstream difference. A negative argument indicates a loss of link according to this derivative, even if the flow rate of the iteration remains positive. The reader compares this sign to the observed dependency, except within 10⁻¹⁴ of equality due to the round-trip unit conversion. This trace consistency check does not alter any acceptance threshold. A failed iteration does not constitute a service state.

## Replay

Provide to the reader the external corpus `DAT`, the A/B log `AB`, the C and D folders containing `c.log`, `c.status`, `d.log`, `d.status`, and a new directory `OUT` outside the repository. The Rust calculations read only the corpus. In the backend container, execute the following command once, with both streams combined in `e.log` and the process code in `e.status`. With the experimental sensor, add `R08_TRACE=1` to the container and append `--trace` to the reader's final call.

```sh
cargo test --locked --release -p gazflow-io --test r08_4197_isolated isolated_additions -- --ignored --exact --nocapture
```

From the root of the repository, perform the counter-tests followed by the reading.

```sh
a=scripts/r08-4197
python3 -B "$a/test_isolated.py" "$DAT" "$AB" "$C" "$D"
python3 -B "$a/isolated.py" "$DAT" "$AB" "$C" "$D" "$OUT" > "$OUT/isolated.json"
```

Exit code 0 requires three isolated effects, exit code 2 signals at least one rejection or unverified effect, and exit code 1 indicates an invalid proof. Each verdict remains individual. Sources and attribution are detailed in the [A/B sheet](README.md).

The [measures E17, E62, E120 and test F120](scaled.md) document the selection of references, Newton's blocking, and a restart with identical controls.
