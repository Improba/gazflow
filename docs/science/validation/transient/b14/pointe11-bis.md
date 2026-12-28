# GasLib-11, peak support by CS02

The [first trial](pointe11.md) at variable pressure reduced the maximum deficit at outlets 02 and 03 from 3.30 to 0.265443 bar, without exceeding the criteria. The minimum of the two outlets occurs at 25,500 s. The pressure margin at `entry02` drops to only 0.147255 bar at 24,900 s. The suction pressure of CS02 maintains a minimum margin of 0.739903 bar at 29,100 s. The speed control remains active at 288 steps. These values from the reference case justify the selection of CS02's rejection, shared by both outlets, while preserving the upstream control.

## One additional setpoint

The [test](../../../../../back/crates/gazflow-io/tests/support/pointe11.rs) compares the peak `pressure` of the previous trial to `pressure_speed`. Both branches start from the same state at 60 bar and impose 60 f bar absolute at `entry01`. The factor f is that of the three withdrawals from peak B14. The speed of CS01 remains at 4,100 rpm. In the second branch, the speed of CS02 follows 5,500 × [1 + 0.5 max(0, f − 1)] rpm at hourly nodes, with linear interpolation. Its maximum at 6 h is 5,582.5 rpm within the range 3,500 to 6,500. The initial speed of 5,500 rpm is restored by 12 h. The lowest pump margin in the reference case occurs at 19:25 and amounts to only 626.36 J/kg. A sustained increase could reduce this margin.

The coefficient 0.5 is based on the similarity relation H proportional to the square of velocity at constant reduced flow rate. To first order, it aims for a relative head gain equal to the relative demand surplus. The local calculation below examines this hypothesis on the real map of file `.cs`, without assuming exact similarity of this map.

## Order of magnitude before integration

At suction, take 40.74 bar and 108.54 kg/s, roughly the combined flow of the two peak withdrawals and 0.39 kg/s of fuel. This point combines local assumptions and does not correspond to a simultaneous sample from the reference case. With χ = (101325 / 0.785) × 288.15 / 273.15 in J/kg, we obtain Q = 108.54 χ / 4074000 = 3.627715 m³/s. For n in revolutions per minute (tr/min), the `T_CS2_M4_2` map gives the adiabatic head H in kJ/kg.

```text
H = 62,0918 − 0,0292953 n + 4,29877×10⁻⁶ n²
  + Q (−58,9579 + 0,0265692 n − 2,57876×10⁻⁶ n²)
  + Q² (4,32767 − 0,00240606 n + 2,45649×10⁻⁷ n²)
H_pompage = −49,8997 + 27,7343 Q − 0,0449561 Q²
```

According to the [station law](../../../model/04-stations.md), with e = 0.3 / 1.3, the pressure in bar at N05 is 40.74 (1 + 1000 e H / χ)^(1/e). The steady-state outlet calculation yields √(p_N05² − K (52.499 × 1.03)²), using the same K as in the first trial.

| Speed, tr/min | H, kJ/kg | H_pompage − H, kJ/kg | N05, bar | Outlet, bar |
|---:|---:|---:|---:|---:|
| 5 500 | 44.846 | 5.275 | 55.960 | 39.647 |
| 5 582.5 | 46.101 | 4.020 | 56.442 | 40.323 |

This estimate keeps the aspiration fixed and neglects inventory variation. It is used to size a single attempt. A full network calculation remains necessary to verify flows, fuel consumption, aspiration, power, and pumping during ramp-up and ramp-down.

## Decision and replay

The test compares complete schedules after canceling the only variation in CS02 speed. It rejects a demand reduction and the absence of ramp. The parameters and controls of [P11](pointe11.md) remain unchanged, including resolution tolerances of 10⁻¹⁰ and 10⁻¹² and a cumulative balance limited to 10⁻⁷ kg. The candidate must also preserve the CS02 setpoint command at each accepted step. A switch to a limit does not demonstrate the desired effect of speed control.

In the backend container limited by [B14](journee.md), execute the first command, then the second twice in separate processes. Keep the statuses and two new stderr files, including if the test signals a rejection. The test emits both calculation lines on stderr.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_active pointe11::speed_support:: -- --test-threads=1
cargo test --locked --release -p gazflow-io --test transient_day_active pointe11::speed_support::peak_days -- --ignored --exact --nocapture --test-threads=1
```

From the root of the storage, control the two passages. The reader requires that the reference case reproduce the schedule and trajectory at the origin of the diagnosis on this benchmark. Any change in compiler or configuration affecting these fingerprints must explain the discrepancy before comparison.

```sh
PYTHONPATH=docs/science/validation/transient/b14 python3 -B - "$JOURNAL" "$REJEU" <<'PY'
import json, sys
from check_active_day import reasons

def read(path):
    with open(path, encoding="utf-8") as log:
        rows = [json.loads(line.split("B14-P11B ", 1)[1])
                for line in log if "B14-P11B " in line]
    if [(r["size"], r["variant"], r["arm"]) for r in rows] != [
            (11, "peak", "pressure"), (11, "peak", "pressure_speed")]:
        raise ValueError("Paire incorrecte")
    control, trial = rows
    if (control["plan_sha256"] != "e2569e0898ddd23ca8b54b7d32c24af75ec95a254716b2871e50a1d7246e08c7"
            or control["trace_sha256"] != "e9028aff1d093068b0de16fef91806f9a820dfb06618a780c69e1711e0da6917"
            or control["plan_sha256"] == trial["plan_sha256"]):
        raise ValueError("Témoin non reproduit ou commande inchangée")
    for row in rows:
        if "stamp" in row and (row["stamp"]["boundaries_sha256"] != row["plan_sha256"]
                or row["stamp"]["network_sha256"] != control["stamp"]["network_sha256"]):
            raise ValueError("Empreintes incohérentes")
    return rows

rows = read(sys.argv[1])
if rows != read(sys.argv[2]):
    raise ValueError("Rejeu différent")
for row in rows:
    issues = reasons(row)
    if "balance" in row:
        steps = row["balance"]["accepted_steps"]
        station = row["balance"]["stations"].get("CS02_N04_N05", {})
        if not any(m["equation"] == "setpoint" and m["subject"] == "T_CS2_M4_2"
                   and m["active_steps"] == m["observed_steps"] == steps
                   for m in station.get("margins", [])):
            issues.append("Consigne CS02 non tenue")
    print(row["arm"], issues, row.get("residual_kg"), row.get("final_kg"))
    for name, margin in sorted(row.get("margins", {}).items()):
        if name.startswith(("entry", "exit", "N04/", "N05/")):
            print(name, margin)
    if row["arm"] == "pressure_speed" and issues:
        sys.exit(1)
PY
```

## Results on the working copy

Two optimized runs reproduce the same recordings. The reference case trajectory at pressure only preserves its fingerprint and shows a deficit of 26 544.303 Pa at outputs 02 and 03 at 25 500 s. The adaptive speed control maintains the same numerical settings and reaches 24 h in 288 accepted steps. The reader detects no rejection pattern. The accumulated mass defect amounts to +6.9734 × 10⁻¹⁰ kg. The smallest margin among these two outputs is +11 110.598 Pa at 25 200 s. At input 02, the margin at the upper limit reaches its minimum of 18 864.806 Pa at 24 900 s.

The SHA-256 fingerprint of the commands of the second branch is `bffb3f7921eae4554b5167639e374fd2107e0325b3a1c08f7b553438911299c4`. That of the trajectory is `a4cd0f10f2da6f3648a3db97c18b3c89b9de2d90f185b572b112a581c2610e4a`. These fingerprints describe the benchmark. This variant preserves its own identity. The rejections from the initial point and from pressure-only support remain recorded. The benchmark does not compare costs against the imposed final inventory.
