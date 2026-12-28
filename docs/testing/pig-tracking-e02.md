# Acceptance Test E02 · Passage duration and branching points

[Comparison between the two instrumented runs in Delft](../science/validation/racleur-e02/README.md)

[Assumptions and equations](../science/model/pig-tracking-e02.md) · [Tests](../../back/crates/gazflow-study/tests/pig_tracking.rs) · [Pilot](../../back/crates/gazflow-study/examples/track_pig_e02.rs)

## Replay of the backflow case R17

The [versioned reference case](../science/validation/pig-tracking-e02/cases.json) restarts both networks and the synthetic setpoints from tests E02. The seven tests cover the 12 km line, the tee without observation, three unusable observations, a passage with a consistent observation, and a return to the inlet pipe after a pause at the tee. The reference case is replayed without GasLib data and without network access.

In the backend container under the [shared ceiling](../plans/plan-implementation-simone.md#multi-core-computing-and-vectorization), starting from `/app/back`, run the following command and preserve its standard output in `report.json`.

```sh
cargo run --quiet --locked -p gazflow-study --example track_pig_e02 -- \
  --r17 /app/docs/science/validation/pig-tracking-e02/cases.json
```

From the project root, re-read this report using Python 3.10 or a more recent version. The first command performs reader counter-tests. The second compares exported traces against manually calculated positions and dates. It also verifies the input fingerprint, test coverage, verdict, candidates, and observation indices used.

```sh
b=docs/science/validation/pig-tracking-e02
python3 -B -m unittest discover -s "$b" -p 'test_*.py'
python3 -B "$b/check.py" report.json > check.json
```

Exit code 0 requires that all checks pass, including the four ambiguity stops at 2,000 s. Exit code 1 indicates a discrepancy, and exit code 2 signals an unreadable report or the absence of a test list. Time, abscissa, and cumulative distance discrepancies are reported per case. Preserve `report.json`, `check.json`, return codes, and the version used.

## Rust tests and GasLib-11 example

In the backend container under the [shared ceiling](../plans/plan-implementation-simone.md#multi-core-computing-and-vectorization), starting from `/app/back`, execute the deterministic tests and the example using the [GasLib-11](https://gaslib.zib.de/data.html) corpus mounted in read-only mode under `dat/`.

```sh
cargo test --locked -p gazflow-study --test pig_tracking
cargo run --locked -p gazflow-study --example track_pig_e02
```

Without arguments, the example writes out the two plans and their JSON results. It checks candidate identifiers, the bifurcation time, reception, and total distance. The files `.net` and `.cs` are mandatory. Their SHA-256 fingerprints are reported in the output. The fingerprints of the topology and catalog used to prepare the test are respectively `80b97b511e67446d0c4c5a349177702bd1ad17986864b31434f8e2816752b2b4` and `9e016cee3b5491e80285458d870001cfc7215404dbc6615f0b06c1da49274964`.

A plan file can also be passed with `cargo run --locked -p gazflow-study --example track_pig_e02 -- /chemin/plan.json`. The following plan adds a pause at node N02. The synthetic observation is dated from the start after the pause.

```json
{
  "launch_node": "N01",
  "first_pipe": "pipe02_N01_N02",
  "receiver_node": "exit01",
  "speeds": [
    {"until_s": 27500, "speed_m_s": 2},
    {"until_s": 27600, "speed_m_s": 0},
    {"until_s": 60000, "speed_m_s": 2}
  ],
  "observations": [
    {"time_s": 27600, "node": "N02", "incoming_pipe": "pipe02_N01_N02", "outgoing_pipe": "pipe04_N02_exit01"}
  ]
}
```

## Reference values fixed independently of the calculation

The dates and integer positions of the cases below are representable exactly. The tests require exact equality and preserve expected rejections. GasLib provides here the topology and lengths. All velocities, decisions, launch dates, and receptions are constructed for the acceptance test.

| Case | Reference |
|---|---|
| R17, 4 km then 8 km reversed, speed of 2 m/s | At 2,000 s, first node. At 3,400 s, distance 6,800 m and local abscissa 5,200 m. Reception at 6,000 s after 12,000 m. |
| Pause and two reversals | Advance 5 km in 2,500 s, wait 100 s, return 2 km in 2,000 s, then advance 9 km in 4,500 s. Reception at 9,100 s after 16 km total. |
| Return to the level of a tee | After 4 km, wait 100 s, then return 50 m on the incoming pipe. At 2,125 s, abscissa 3,950 m. No branches to infer. |
| Unknown or delayed choice | Stop at 2,000 s at a tee. Two choices in the same order after network permutation. Observations at 1,999 s and 2,001 s and those in the opposite direction are unusable. |
| Return via the bifurcation | A first observation at 2,000 s does not determine the return at 3,000 s. The second reference case allows continuation at 4,000 s until abscissa 2,000 m. |
| Graph domain | Stop before a valve, in a dead-end, or at 6,500 s before a second loop. Rejections of impossible references, invalid dates or velocities, contradictory observations, inconsistent network, and temporal resolution loss. |
| GasLib-11, without observation | From N01 to N02 over 55 km at 2 m/s. At 27,500 s, ambiguity between `pipe04_N02_exit01` and `pipe05_N02_N04`. |
| GasLib-11, transition to exit01 | Two pipes of 55 km length, reception at 55,000 s without pause. With the above plan, reception at 55,100 s. |

## Comparison with experimental publications

[Lima et al., Sensors 2017, section 6](https://www.mdpi.com/1424-8220/17/9/2119) compares on the same loop a pressure sensor interval of 5.90 m in 13.6 s and an odometer indicating 5.70 m in 12.53 s. The test prescribes the published rounded average odometer speed of 0.45 m/s over 5.90 m. It expects 13.111111… s, a signed deviation of −22/45 s from pressure detection, verified to within 10⁻¹² s for numerical computation. The two lengths differ, and the speed comes from the same test. This deviation illustrates sensitivity to measurement convention. It does not measure the error of an independent prediction.

[Velocity Prediction of a Pipeline Inspection Gauge, Sensors 2022, sections 3.3 and 4.1](https://www.mdpi.com/1424-8220/22/23/9162) describes two series of 310 and 373 samples, with timestamps and odometer pulses. Figure 35 gives an excerpt of the CSV format. No complete pair of prescribed velocity and independent passage files has been identified among the consulted resources.

[The acoustic and magnetic study published in Nafta-Gaz in 2026](https://doi.org/10.18668/ng.2026.03.04) describes a 107.5 km route over 16 h 24 and discrete natural gas measurements. Local velocity is derived from detection times. The setup description indicates a spacing of 1 m, while the analysis of Figure 7 uses 0.8 m. The total time does not provide an independent velocity reference. No velocity adjustment over the prediction duration is retained.

**Proof domain.** The checks focus on the integration of a given velocity and termination in case of ambiguity. The accuracy of operational localization and real-time travel times remain to be established.
