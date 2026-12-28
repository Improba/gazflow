# R08 · Cumulative restarts after J

The [reader](chain.py) extends the [J cut](cut.md) while preserving previously verified controls. Each state depends on the previous one. A rejection or negative check terminates the chain. The mesh, nomination `hot_2476`, gas, and pressure anchor remain those of I.

## Sector preselection

The preselection graph removes stations, regulators without internal derivation, and ordinary valves whose closure is imposed in a single decision group within file `.cdf`. A sector's name is its first lexicographical identifier. Terminal sectors with withdrawals, no source, and no active internal equipment are retained. All their inputs must be regulators without a proper CDF decision, each with two fixed losses of 75 000 Pa. The common node range, pipe ceilings, and regulator outputs must be non-empty. The benchmark only controls closures affecting the selected sectors. All other settings remain under the partial hypothesis of J.

Sector `innode_114` accounts for 83 nodes and 157 pipes outside pressure limits in J. It contains 207 nodes, 194 pipes and 88 outlets for 36 058.698 normal m³/h. Valve 209 closes the connection to the neighboring network. Valves 82 and 210 close two internal paths. Their groups are `dG_213`, `dG_95` and `dG_214` respectively. Valve 211 remains open under alternative `dG_37_d_1`. Valves 83, 84 and 206 remain open in accordance with groups 96, 97 and 210.

The midpoint of the range from 641 325 to 801 325 Pa is 721 325 Pa. As in J, the maximum observed pressure at the entries is reduced to this midpoint. The same factor is applied to sector pressures and pipe pressures. The test setpoints at the downstream branches of regulators 66, 71, and 97 are thus 714 702.948 Pa, 721 325 Pa, and 720 144.686 Pa, rounded here to the millipascal.

To preserve mass balances from the initial guess, newly closed valves are processed in lexicographical order of their identifier. Each flow rate is transferred along a path of minimal number of links, broken ties by XML order. A regulator may carry a lower flow, provided it remains in direct direction or at zero flow. During the detour around valve 209, the flow of node 4 decreases by 2.910 kg/s while that of node 71 increases by the same amount. The solver then recalculates the flow rates.

## Eight steps retained

After the last step, **400 nodes and 1,201 pipes remain unpressurized**, i.e., 113 nodes and 264 pipes fewer than in J. The 14 closed valves include the two from J. No new pressure violation appears on this chain. The seven floating reference identifiers are preserved. Their numerical values may vary.

| New sector added | Additional closed valves | New regulators added | Unpressurized nodes | Unpressurized pipes | Worst outlet | Margin in Pa | Regulators beyond limits |
|---|---|---|---:|---:|---|---:|---:|
| J | 382, 412 | 72, 73, 74 | 513 | 1 465 | 433 | −8 869 510 | 23 |
| 114 | 82, 209, 210 | 66, 71, 97 | 430 | 1 308 | 433 | −8 877 349 | 20 |
| 100 | 384 | 4 | 426 | 1 286 | 900 | −8 760 463 | 20 |
| 1061 | 174, 175 | 107 | 413 | 1 242 | 900 | −8 760 463 | 20 |
| 2664 | 409 | 114 | 411 | 1 235 | 924 | −8 687 596 | 19 |
| 2106 | 214 | 96 | 408 | 1 220 | 924 | −8 687 587 | 19 |
| 1081 | None | 95 | 406 | 1 211 | 924 | −8 687 587 | 18 |
| 1181 | 68, 169, 377 | 93 | 402 | 1 203 | 924 | −8 687 587 | 18 |
| 2368 | 158 | 109 | 400 | 1 201 | 924 | −8 687 587 | 18 |

Sectors are designated by the number of their first `innode` in lexicographical order. The outlet numbers refer to `sink`. The worst final margin is found at `sink_924`, with 9,508,912.15 Pa against a ceiling of 821,325 Pa. The highest nodal pressure remains at 10,104,223.93 Pa on `innode_2828` throughout the series.

### Aggravations to monitor

The `impact` block of the report compares each result to its predecessor. Its observations are separated from the local criterion. It notably counts regulators classified by the solver in `outside_technical_limits`. A decrease in the number of overflows does not guarantee improvement at every point.

* Step 114 aggravates the overpressure at `sink_433` by 7,839.09 Pa. Step 100 then brings the pressure at this outlet down to 535,874.97 Pa. Regulator 91, already beyond limits in J, closes at step 114 and returns beyond limits at step 100.
* Step 2664 increases the overpressure at `sink_910` by 50,465.78 Pa. Regulator 95 enters the list of out-of-limit devices at step 2106 and exits at step 1081. All 18 devices still out of limits at the end were present in J’s list.
* Regulators 1, 3, 8, and 12 have internal bypasses and exhibit reverse flow for a zero XML minimum. In absolute value, the flow rate of regulator 8 increases from 197,985 to 202,924 m³ normal/h between J and the end. The reader computes volumetric flows using the normal density at the upstream node according to the observed direction. `near_zero_flow` distinguishes sign differences in stations with nearly zero flow, below the mass balance threshold. These raw discrepancies remain in the report.

## Two variants are excluded after step 2664.

Both calculations converge. The floating-point conservation criterion excludes both states. Each starts directly from 2664. Their results are not accumulated in the table.

* **2001** closes valve 403 and sets regulator 91 to 1,101,325 Pa. The number of overshoots decreases to 409 nodes and 1,231 pipes. An eighth reference appears at `innode_3133`. The flows of pipes 40 and 78 remain zero. Pipe 78 stays at the closure boundary with full opening. Its downstream pressure deviation relative to the upstream pressure reduced by losses changes from −1.86×10⁻⁹ to +1.86×10⁻⁹ Pa. The sign at the rounding scale changes the strict pressure dependency test. This numerical sensitivity does not indicate any physical impossibility.
* **2716** closes valves 421 and 422 and sets regulator 100 to 1,156,325 Pa. There are 407 nodes and 1,217 pipes without pressure. The `innode_2274` reference disappears. Regulators 110 and 100 transition from zero flow to 0.233187 kg/s. Regulator 100 operates in regulation mode, while regulator 110 enters the list of out-of-limit devices. Island control takes into account an explicit setpoint on a transit outlet, requires regulated mode, a positive internal drop, and an error equal to or below 1 Pa. Transit control without setpoint remains unchanged.

## Reproduction

Use the external corpus `DAT`, the journal `I_LOG`, and the directory `J_OUT` from the [J entry](cut.md). Choose an absolute directory nine `ROOT` outside the repository. From the root of the repository, execute the following commands.

```sh
set -eu
a=scripts/r08-4197
python3 -B "$a/test_chain.py" "$DAT" "$I_LOG" "$J_OUT"
run_r08_sector() {
  sector=$1
  shift
  dir="$ROOT/$sector"
  python3 -B "$a/chain.py" "$DAT" "$I_LOG" "$J_OUT" "$ROOT" "$@" "$sector" prepare \
    > /dev/null || return 1
  status=0
  docker compose run --rm --no-deps -T -v "$dir/sector.json:/evidence/sector.json:ro" back \
    cargo test --locked --release -p gazflow-io --test r08_4197_chain chain_restart \
    -- --ignored --exact --nocapture > "$dir/sector.log" 2>&1 || status=$?
  printf '%s\n' "$status" > "$dir/status" || return 1
  test "$status" = 0 || return 1
  python3 -B "$a/chain.py" "$DAT" "$I_LOG" "$J_OUT" "$ROOT" "$@" "$sector" > "$dir/report.json"
}

set --
for name in innode_114 innode_100 innode_1061 innode_2664
do
  run_r08_sector "$name" "$@"
  set -- "$@" "$name"
done
for name in innode_2001 innode_2716
do
  rc=0
  run_r08_sector "$name" "$@" || rc=$?
  test "$rc" = 2
  python3 -B "$a/test_chain.py" "$DAT" "$I_LOG" "$J_OUT" "$ROOT" "$@" "$name"
done
for name in innode_2106 innode_1081 innode_1181 innode_2368
do
  run_r08_sector "$name" "$@"
  set -- "$@" "$name"
done
python3 -B "$a/test_chain.py" "$DAT" "$I_LOG" "$J_OUT" "$ROOT" "$@"
```

The reader reconstructs previously computed steps, rejects corrupted initial guesses, and verifies the command fingerprints of prior runs. It prepares only the last requested sector. The same binary K is used for all steps. Preserve the logs of rejected trials.

The J criterion applies to cumulative sectors, with at least one active regulation entry per sector. Any new pressure violation excludes the desired effect. The reader returns 0 if the local criterion is satisfied, 2 for rejection or criterion failure, and 1 for an inconsistent proof. These steady-state results neither validate the full set of published decisions nor confirm the day C05 holding. Sources and attribution from GasLib in the [A/B sheet](README.md).
