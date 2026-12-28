# B04 · Events and crossings

The benchmark uses a meshed network composed of five nodes, four pipes, and two valves. The daily maneuvers are the closure of `w` at 02:00, its reopening at 06:00, followed by the conditional closure of `v` during the suction ramp from 08:00 to 10:00. The test verifies flow rates on both sides of the maneuvers, the bounds of the third, the sequence, and the mass balance, at prescribed time steps of 150 s and 300 s.

## Resolution of short signals

| Constructed case | Fixed waiting time according to the scenario |
|---|---|
| Imposed pressure at `a` from 5.00 to 4.94 MPa between 120 and 150 s, then restored to 5.00 MPa at 180 s | For a threshold of 4.95 MPa, the signal drops below the threshold at 145 s and returns to safe at 155 s. A nominal step of 100 s must trigger a detection within this interval with a tolerance of 10 s. |
| Same signal, tolerance of 1 s | The instantaneous lower bound of the box diagram prevents reducing the interval to 1 s. The result must retain the detected crossing, declare `tolerance_met: false`, and attach the `time_tolerance` interval to the event. |
| Suction at `c` from 6 to 40 kg/s over 60 s, then return to 6 kg/s over another 60 s, with a strict step of 60 s | In the numerical trajectory obtained with default storage (thermal relaxation), for a threshold of 4 965 000 Pa at `b`, the stage approaching 95.147 s reads approximately 4 963 500 Pa. The two accepted states at 60 and 120 s are on the safe side, at approximately 4 966 216 and 4 981 031 Pa, respectively. With this imposed time step, `interior_witness` must be signaled on [60 s, 120 s] and the valve must remain open. For reference, in isothermal storage, prior to December 25, 2026: peak load of 22 kg/s, threshold of 4 978 000 Pa, stage at 4 977 337 Pa, accepted states at 4 979 582 and 4 986 247 Pa; the peak was increased to ensure the stage still crosses the threshold. |

The first signal provides an exact crossing instant through interpolation of the control command. The third case only tests the diagnostic behavior on stage states, whose values may depend on discretization.

Hysteresis is verified over three successive excursions. The distinct rearm threshold preserves the first triggering event. When both thresholds coincide, all three triggering events are recovered. For two conflicting actions occurring simultaneously, the test inverts the declarations, compares the triggering times and values, and then verifies the component in the state that follows. A calendar test covers two commands arriving at the same instant after recorded triggering events in reverse declaration order.

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core --lib --test transient_events
docker compose run --rm --no-deps back cargo test --locked -p gazflow-server \
  --test api_v2 transient_conditional_events_publish_their_trigger_and_action_instants
```

## Restart after a jump

The [restart tests](../../../../back/crates/gazflow-core/tests/transient_events.rs) impose at 12 s a jump from 5.00 to 4.94 MPa at node `a`. The pressure crosses the 4.95 MPa threshold with a required tolerance of 1 s. With default storage, the CFL inverse floor of 1 000 m mesh cells follows the adiabatic wave speed `c_s = 458,3 m/s`: approximately 1.09 s for Euler restart and 7.45 s for the subsequent adaptive TR-BDF2 step.

`restart_cannot_bisect_when_the_next_tr_step_would_not_fit` ends at 20 s. The remaining 8 s contain an Euler restart, but not this restart followed by the TR-BDF2 step reserve (8.54 s). The test requires a single crossing on [12 s, 20 s], at `tolerance_met: false`, and the signaling of `time_tolerance`. The detection at 20 s does not provide a second-level localization.

`a_restart_bisection_leaves_a_tail_that_the_next_tr_step_reaches` ends at 21.5 s. A bisection stopped at the Euler floor leaves 8.41 s, outside the reach of the next step (four times 1.09 s, raised to its floor of 7.45 s) and shorter than two such steps. The restart step is extended to 9.5/5 = 1.9 s, and the crossing is dated at 13.9 s, still with `tolerance_met: false`.

For reference, in isothermal storage, before December 25, 2026: horizon of 21.5 s, return to TR-BDF2 requiring approximately 8.82 s and a minimal Euler step of about 1.29 s; the crossing was dated at 21.5 s.

## Result v2

`conditional_monitoring` is transmitted via the calculation response and via directly terminated and replayed frames. The field remains available in reduced output and during a stop after calculation of a prefix. It is absent from previous results and studies without a monitored conditional event. Each unresolved interval contains the event identifier, start and end times in seconds, and its reason. The absence of a tracked quantity at an endpoint is explicitly signaled by `missing_observation`. The test clears the inlet flow at the initial state, as in a meshed profile provided, and verifies that the first observed flow on the triggered side does not command the valve.

`sampled` qualifies the only available numerical observation. The coverage of extrema in `summary` applies to accepted steps and remains distinct. A crossing outside the examined states remains possible. Even on a converged horizon, the response does not provide a continuous verdict of limit compliance. [Trigger Rules](../../model/07-numerics.md#conditional-events-step-4b) · [OpenAPI v2 Contract](../../../contracts/openapi-v2.yaml)
