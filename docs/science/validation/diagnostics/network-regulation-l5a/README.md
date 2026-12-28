# Steady-state regulation sentinels L5a

The [network tests L5a](../../../../../back/crates/gazflow-core/tests/steady_l5a.rs) call the public entry point `gazflow_core::steady::solve` on school network topologies. The [red log](red-baseline.txt) comes from kernel `0c41bea`, with this test file added. The kernel recognizes the topologies but returns `IllPosed` with `element requires the active hydraulic model`. The test for identical regulators explicitly requests the names of the two undefined flows. The initial rejection names only the first regulator.

The semi-smooth connection then checks the same networks. Additional controls perform detection of a pocket that becomes floating after a connected start-up, distinguish between convergence and technical bound violation, validate at minimum under loose tolerance, and continue by reopening a cascade from the hot bad state without cold restart. The downstream pipe split test initially produces arbitrary 3 and 3 kg/s at 30 bar, then verifies the named rejection. A case with two independent ceilings verifies a unique split of 2 and 3 kg/s.

Expectations are computed from balances and physical laws of the case study. The ideal gas has `Rₛ = 500 J/(kg·K)`, `T = 288,15 K` and `cₚ/cᵥ = 1,4`. The horizontal pipe has a diameter of 0.7 m, a length of 30 km, and a prescribed Darcy factor of 0.01. Pressures are absolute.

| Case | Independent expectation |
|---|---|
| A-C1, 70 bar → DN700 → regulator 20 bar | At a reference of 101 325 Pa and 273.15 K, 8 m³/s corresponds to a demand of 5.9352 kg/s. The pipe imposes `p_amont² = p_source² − Rₛ T λ L ṁ²/(D A²)`. The downstream remains at 20 bar. The regulator and the pipe carry the requested flow rate. |
| Arrival at 15 bar, setpoint at 20 bar | With an open loss of zero, both pressures equal 15 bar and the flow rate equals the demand of 2 kg/s. |
| Error below the reference loss | A pressure drop of 5 kPa gives `√0,5 kg/s` with `K = 10 000 Pa/(kg/s)²`, whether provided directly or calibrated at 10 kPa at 1 kg/s. |
| Injection downstream and return to a second boundary | The downstream boundary at 35 bar evacuates the 3 kg/s injected. The injection pressure results from the pipe loss and exceeds 35 bar. The upstream regulator carries exactly 0 kg/s. |
| A-M4, cascade at 30/35 bar | The first regulator sets at 30 bar; the second, fully open, leaves the downstream at 30 bar; both flow rates equal 3 kg/s. The result is also required with a starting condition where the first regulator is closed and the second regulates. |
| Parallel regulators at 30/25 bar | The branch at 30 bar carries 6 kg/s. The branch at 25 bar is closed. |
| Parallel with a single setpoint | Without inertia, the two undefined flows are named. With identical inertia of 10 000 Pa/(kg/s), both branches carry 3 kg/s each and the downstream pressure equals 29.7 bar. |
| Floating zone and contracted component | A zone without withdrawal, closed with a previous pressure of 25 bar, is detected and maintains this pressure. The component within the same contracted group carries zero flow and is signaled by its name. |
| Valve, bypass, and forced closure | The passing valve equalizes pressure and its inverse carries zero flow. The equipped bypass carries −2 kg/s at the declared boundary. Forced closure decouples the two pressures. |
| Flow rate upper limit in operation | The pressure demand remains unmet and the available pressure margin fixes the branch at 3 kg/s. |
| A-M3, Cv sub-critical and critical | At 10 bar upstream and with the imposed specific heat ratio, the relative useful losses equal 0.125 and 0.5. The expansion factors equal 11/12 and 2/3. Manual calculation with `N₆ = 27,3` verifies the Cv 100 and 25 flow rates. [Equations and units Cv](../../../model/03-cv.md) |

The initial closure of the first regulator in the cascade temporarily isolates a zone with demand. The test requires its reopening and the restoration of the balance. Forced modes and Cv parameters are built according to the control contract of the study. The first 16 tests of commit `5dc2214` failed before the connection of components. The 21 tests of commit `a9b34f4` pass. A pair of regulators without inertia is also tested with an upstream pipe and individual ceilings. In the first setup, flow distribution is freely assigned. In the second, both ceilings can impose a unique split.

```sh
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-core --test steady_l5a -- --test-threads=1
```

[Historical audit on the previous engine](../legacy-regulation/README.md)
