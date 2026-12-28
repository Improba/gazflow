# R08 · Transit 110/100 and interdependent sectors

The [reader](transit.py) starts from the last verified step of [K](chain.md), sector 2368. It checks the fingerprints of the controls and the hydraulic fields of K. All variants M start from L. No excluded state serves as a starting point.

## What GasLib publishes

The [GasLib documentation](https://gaslib.zib.de/documentation.html) requires exactly one decision per group. A single decision thus fixes the control. According to [Schmidt et al., Data 2017, § 2.2.3](https://mdpi-res.com/data/data-02-00040/article_deploy/data-02-00040-v2.pdf#page=15), the value 0 closes and the value 1 opens the device. The mode may specify the operating regime. The [description of pressure regulators in § 2.2.1](https://mdpi-res.com/data/data-02-00040/article_deploy/data-02-00040-v2.pdf#page=10) reserves inlet and outlet losses to the active step. The mode `bypass` maintains pressure. The flag `internalBypassRequired` indicates whether branching should be modeled in the device.

In the [GasLib-4197 v1 files](https://gaslib.zib.de/data.html), `dG_43` sets the regulator 110 to value 1 in mode `bypass`. Its `.net` indicates `internalBypassRequired="0"`. The unique decision of `dG_389` closes valve 413. Without this connection and without regulators 110 and 100, only two nodes remain connected by `shortPipe_317` between the two devices. No other connection joins this segment. The benchmark verifies that GazFlow rejects the command `ForcedBypass` on regulator 110 with field `forced_bypass`. No decision is made regarding regulator 100.

**The active setting of regulator 110 attempted below thus contradicts the command of `dG_43`.** It represents a partial hydraulic hypothesis. The API rejection establishes a limit of representation in this model. It does not prove any physical impossibility of the network. The sources and attribution of GasLib are listed in the [A/B sheet](README.md).

## L, transient separate from the tree without suction

Test 2716 is excluded in K, the remainder. L closes valves 421 and 422 (`dG_395` and `dG_396`) and adds the closure of valve 413. Among the nine nodes of the former island 2274, seven now form a tree of six pipes, with no source or suction. The reference pressure of `innode_2274` is explicitly set at the midpoint of the common interval from 101 325 to 7 000 000 Pa, i.e., 3 550 662.5 Pa absolute. This convention is arbitrary. No initial gas inventory results from it.

Regulator 100 targets 1 156 325 Pa. Its fixed losses of 75 000 Pa per branch raise the intermediate minimum to 1 306 325 Pa. The ceiling of 8 000 325 Pa yields a median setpoint of 4 653 325 Pa for regulator 110. Both devices operate in regulation mode. The measured flow rate is 0.233187 kg/s on regulator 110, connection 317, and regulator 100. The six isolated pipes and valve 413 have zero flow. All seven injections are zero.

The historical reference `effect` remains false for L as the list of floating references changes. The distinct control `verified` requires exact partitioning of the nine nodes, the six other floating references of K, and the reference now imposed at 2274 to 1 Pa. The flow rate through the pipe must be strictly positive beyond the balance threshold and identical across the three elements to this threshold. The same tolerance applies to injections and tree flows. The hydraulic controls of K remain applied to both old and new sectors. Any new pressure outside limits, pressure below minimum, equipment input outside technical limits, or significant flow violation outside the 1, 3, 8, and 12 ranges rejects the test. Sign discrepancies near zero flow remain published.

The number of violations decreases from 400 to **396 nodes**, from 1,201 to **1,179 pipes**. The same 18 devices remain out of limits. The margin of `sink_924` worsens by 1,827.29 Pa and reaches −8,689,414.45 Pa. The maximum nodal pressure remains at 10,104,223.93 Pa.

## M, regulation of multiple sectors simultaneously

The meshing removes regulators without internal derivation, stations, and valves with fixed closure within a single decision group. Each sector is designated by a member node. Outputs to another sector are allowed. For the first five sectors, new entries are regulators without CDF decision, each with two fixed losses of 75,000 Pa. Targets are obtained via the same scaling change as in K, and inlet margins are simultaneously controlled. At least one active regulating device must be present per sector, and upstream pressures must be acceptable.

To build the initial guess, flow rates from closing valves are transferred onto shortest-path routes. The transfer is distributed if a regulator flow reduction reaches zero. On valve 420, the first path reduces the 99 flow from 3.146108 kg/s and the second path reduces the 54 flow from 1.245529 kg/s. Each detour preserves mass balances. Effective pressures and flows are recalculated by the solver. For inverted nominations, particularly `sink_291` and `sink_559`, the absolute error is compared to 10⁻¹² times the **absolute value** of the nomination. The previous control produced a negative threshold in such cases. The flow sign remains verified.

| Sector | Upstream regulators | Medium range in Pa |
|---|---|---:|
| 1063 | 104, 106, 108, 118 | 711 325 |
| 1067 | 7, 94 | 1 591 325 |
| 1068 | 75, 105 | 1 101 325 |
| 146 | 102 | 2 401 325 |
| 1077 | 101, 111, 112 | 751 325 |

M handles 1063 only. It brings `sink_924` down to 691 640.25 Pa within the range of 301 325 to 821 325 Pa. There remain 358 nodes and 946 pipes outside pressure. The upstream of 118, `sink_1009` in the sector 1067, stays at 9 597 842 Pa with a ceiling of 1 801 325 Pa. **M is rejected** despite convergence. The overpressure of `sink_997` increases by 99 719.76 Pa.

M4 associates the first four sectors. M5 adds the fifth. M5b postpones closures 379, 408, and 417, which would isolate each component without designation and without setpoint. The seven nodes involved remain attached to sector 1077. Thus, hypothesis M5b also violates these three published closures.

## Choice of initial guess and scope of rejections

M4 and M5b satisfy local hydraulic checks. They bring `sink_1009` pressure down to 1 568 805.04 Pa. A new floating reference, however, appears at `innode_3133`. The flows of nodes 40 and 78 remain zero. The downstream pressure of node 78 is 423.41 Pa higher than the upstream pressure reduced by losses. Both states are rejected. M5 is explicitly rejected by the solver due to the missing pressure at `innode_1072`.

M5r directly restarts L with the **same controls as M5b**. Only the initial pressures of `innode_3133` and `innode_4` change. The reader verifies the absence of designation and flow in this group of two nodes connected by `resistor_27`. It takes their common ceiling of 10 101 325 Pa as the initial value, without imposing any additional pressure. The solver brings node 78 to the closure boundary with full opening. The calculated pressure at 3133 becomes 10 043 830.70 Pa, and the closure deviation is zero. The six floating references of L are preserved. The M5b and M5r calculations illustrate sensitivity to the initial guess. These states demonstrate no uniqueness.

M6r adds sector 1137 via nodes 54 and 99. The pressure of `sink_315` rises to 754 248.89 Pa. The margin of `sink_303` loses 24 560.45 Pa compared to L. M7r adds sector 1138 via nodes 32 and 98. M8r also adds sector 1812 via nodes 80 and 86. Both are rejected at `innode_53`. To connect this three-node tree without designation, M7t and M8t close only the second of the two valves 328 and 329. Sector 1812 requires active regulation at node 86, as per the sole decision of `dG_4`. A pending input on this regulator excludes the test even though node 80 is regulating.

## Simultaneous closures and internal derivations

Variants in `c` and N distribute the effects of closures across nodes. For each closed valve, its previous flow rate is transferred to both ends with opposite signs. Excesses are shifted toward deficits via residual paths. This avoids imposing a detour on a valve whose two ends are no longer connected by an admissible path, such as valve 251. The initial guess calculation may modify the direct flow rates at stations 11 and 12, without altering their control settings. The search ignores residual values below or equal to 10⁻¹² kg/s. A complete balance is independently verified after transfer, at the original tolerance.

M8c associates 1255 with M7t. M10c adds 190 and 689. M11c also handles this.
1812. The inputs of 1255 are nodes 29, 33, and 34. Those of 190 are nodes 30, 35, and 57. Node 31 serves 689. Regulators 31 and 35 have strictly zero drag coefficients on both branches and no fixed loss terms. The Rust benchmark and the XML reader control these values. The internal pressure drop is then directly computed between the two pressures.

In variants at `t`, `c`, and N, a pipe tree without designation remains connected via the first valve in lexicographical order that directly links it to a served component. For M10c and M11c, the reader identifies closures reported within sectors under `deferred_internal_closures`. These involve valves 123, 144, 145, 166, 247, 250, 294, 328, 379, 408, and 417. The partial assumption diverges from the CDF on these devices.

N9, N10, N12 and N13 take over the corresponding sectors of M7t, M8c, M10c and M11c. They add 1062 and 1185. In L, the internal bypasses of regulators 3 and 11 were forced open. Neither regulator has its own CDF decision. Their regulation commands replace the bypasses. The test harness reconstructs the two previous commands before comparing L's fingerprint. The downstream setpoints are 751 325 and 816 325 Pa. The reader requires two active regulators, compliance with pressure limits, forward flow, balanced flows, and retention of the same references. The passive graph no longer contracts the two regulators in service. The reader checks that the cut creates no other island without a nomination and that the flow scale used for the checks stays the same.

## Results from restarts from L

The columns count pressure oversteps and regulators classified beyond technical limits. All tests start from the same L. Code 2 maintains a rejection even in the presence of numerical improvement.

| Variant | Nodes | Pipes | Regulators | Worst outlet | Decision |
|---|---:|---:|---:|---|---|
| L | 396 | 1 179 | 18 | 924 | Retained for further processing |
| M | 358 | 946 | 17 | 315 | Upstream of 118 outside pressure |
| M4 | 287 | 758 | 15 | 315 | Reference added at 3133 |
| M5 | | | | | Rejection at 1072 |
| M5b | 264 | 648 | 14 | 315 | Reference added at 3133 |
| M5r | 264 | 648 | 14 | 315 | Retained |
| M6r | 260 | 626 | 13 | 892 | Retained |
| M7r, M8r | | | | | Rejection at 53 |
| M7t | 236 | 615 | 13 | 892 | Retained |
| M8t | | | | | Rejection at 28 |
| M8c | 213 | 615 | 13 | 892 | Retained |
| M10c | 182 | 614 | 13 | 892 | Reference lost at 978 |
| M11c | | | | | Rejection at 31 |
| N9 | 227 | 565 | 12 | 670 | Retained |
| N10 | 204 | 565 | 12 | 670 | Retained |
| **N12** | **173** | **564** | **12** | **670** | **Retained** |
| N13 | | | | | Rejection at 31 |

M8t loses the outlet pressure reference at node 178 at the calculation failure point, behind node 28. In M10c, node 36 reaches the closure boundary at full opening, with zero flow. The floating reference at 978 disappears. M11c and N13 are rejected at 31 for the four-node zone 689. These rejections concern the tested calculation points.

**N12** removes 223 nodal oversteps and 615 pipe oversteps compared to L, without any new pressure violation. Regulator 3 switches from reverse flow to 0.118317 kg/s in the direct direction. Regulator 11 delivers 0.093134 kg/s. The pressure of `sink_892` returns to 748 903.71 Pa with a ceiling of 951 325 Pa. Regulators 31 and 35 are in regulation. The internal pressure drop margin of regulator 31 remains narrow at 42 884.74 Pa above the minimum.

The worst overshoot remains at 8 382 824.12 Pa on `sink_670`. The maximum pressure stays at 10 104 223.93 Pa. The margin of `sink_303` still loses 24 560.45 Pa relative to L. The 1, 8 and 12 still exhibit inverse flows outside limits, distinct from the flows at nearby stations. The largest nodal residual is of 5.28 × 10⁻¹³ kg/s. The outlet service is preserved. N12 remains a partial hydraulic result, particularly subject to the control deviation CDF already reported.

## Reproduction

Restart `DAT`, `ROOT`, and `a` from [replay K](chain.md) after full chain verification. The working directories are distinct. The Rust benchmark designates all variants grouped by `M`. The reader compares each input byte by byte and checks its fingerprint in the log. A return value of 0 from the Rust test may include an explicit rejection by the solver. The reader returns 0 for a local check pass, 2 for rejection or negative check, and 1 for an inconsistent proof. Preserve logs from all tests. No global feasibility verdict or daily C05 stability conclusion arises from these steady-state restarts.

```sh
OUT=$(mktemp -d)
run_r08_transit() {
  dir="$OUT/$1"
  python3 -B "$a/transit.py" "$DAT" "$ROOT" "$OUT" "$1" prepare > /dev/null || return 1
  status=0
  docker compose run --rm --no-deps -T -v "$dir/sector.json:/evidence/sector.json:ro" back \
    cargo test --locked --release -p gazflow-io --test r08_4197_transit transit_restart \
    -- --ignored --exact --nocapture > "$dir/sector.log" 2>&1 || status=$?
  printf '%s\n' "$status" > "$dir/status" || return 1
  test "$status" = 0 || return 1
  python3 -B "$a/transit.py" "$DAT" "$ROOT" "$OUT" "$1" > "$dir/report.json"
}

run_r08_transit L
for variant in M M4 M5 M5b M5r M6r M7r M8r M7t M8t M8c M10c M11c N9 N10 N12 N13
do
  rc=0
  run_r08_transit "$variant" || rc=$?
  test "$rc" = 0 || test "$rc" = 2 || exit 1
done
python3 -B "$a/test_transit.py" "$DAT" "$ROOT" "$OUT"
```

## Why stop searching for strict combinations?

The [structural check](structural.md) reveals local contradictions on nodes 28 and 110, independently of N12. It also establishes a necessary condition for valve 375. Intermediate solutions must not be accepted as compliant commands. A new derivation convention must be documented with its own scenario.
