# Reproduction of the three regulation observations on version 0.2.0

The [diagnostic patch](45037d4.patch) modifies only three tests from the audited commit `45037d4`. It preserves the historical solver and its configuration. Each sensor calls `solve_steady_state` and compares outputs against an independent physical property.

| Finding | Test | Measured values on the audited commit | Violated physical condition |
|---|---|---|---|
| A-C1 | Supply at 70 bar, 30 km DN700, regulator set to 20 bar, suction flow of 8 Nm³/s | Pressure just upstream of the regulator is 20.000643 bar, downstream pressure is 20 bar, regulator flow is 511.91027 Nm³/s | The regulator flow must supply the sole suction, i.e., 8 Nm³/s. |
| A-M3 | Same gas and same pressures of 10 and 9 bar, maximum opening, Cv coefficients of 100 and 25 | Flow rates of 2,342.964 and 395.353 Nm³/s, ratio of 0.168741 | With gas state and installed factors fixed, the flow formula is linear in Cv, thus yielding a ratio of 0.25. |
| A-M4 | Supply at 70 bar, 25 km pipe length, two regulators in series set to 30 bar then 35 bar, suction flow of 5 Nm³/s | Both modes are active. The pressure increases from 30 to 35 bar at the second regulator, and its flow is −58,357.23 Nm³/s. | A passive regulator cannot raise pressure in the suction direction. |

The pressures and flow rates in this table retain the historical output conventions. In version v2 of the core, pressures are expressed in absolute Pa and flow rates in kg/s.

Since a dedicated copy of the repository at the audited commit, apply the patch and run the test command within the development container. The reference result contains three failures. The [local laws tests](../../../../../back/crates/gazflow-core/tests/complementary_elements_l5a.rs) and the [Cv tests](../../../../../back/crates/gazflow-core/tests/cv_valve.rs) exercise the v2 core. The qualification of the network solution awaits the connection of components to its steady-state inlet point.

```sh
git apply /chemin/vers/45037d4.patch
docker compose run --rm --no-deps -T back cargo test --locked --lib test_audit_l5a_ -- --nocapture
```
