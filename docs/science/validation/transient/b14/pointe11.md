# GasLib-11, sensitivity of the peak and unavailability at inlet pressure

The [test](../../../../../back/crates/gazflow-io/tests/support/pointe11.rs) uses the [service case](../../stations/service.md) synthetic from the [day B14](journee.md). The file naming `.scn` is distinct. The three outputs impose 30.675, 52.499 and 52.499 kg/s of withdrawal multiplied by the same hourly factor f. The imposed injections at `entry02` and `entry03` remain at 23.288 and 87.373 kg/s. Only the flow at `entry01` balances the other flows, the fuel, and the inventory variation.

## Necessary condition at startup

The horizontal pipelines of 55 km have a diameter of 0.5 m, a roughness of 0.1 mm, and a cross-sectional area A. In the steady-state turbulent regime, for the ideal gas isothermal of the benchmark and Nikuradse's law, the pressure-square loss equals K q |q| with q in kg/s and p in bar.

```text
λ = [−2 log10(0,0001 / (3,7 × 0,5))]⁻²
K = λ (55000 / 0,5) (101325 / 0,785) (288,15 / 273,15) / (10⁵ A)²
  = 0,53340495598847 bar² / (kg/s)²
```

The open valve equalizes N01 and N03. Let a be the exit flow from exit01 and let d be the sum of the other two flows. First neglect the fuel from CS02, drawn at N05. The flow x from N02 to N04 and the flow y from N03 to N04 satisfy x + y = d and (a + x)² + x² = y². Both flows are positive here. The root x = √(2 d (a + d)) − (a + d) is unique due to the monotonicity of signed losses. Adding fuel corresponds to increasing d. The flow y = a + 2 d − √(2 d (a + d)) increases for d ≥ a, as does the complement u = a + d − 23.288 − 87.373 provided by the inlet with imposed pressure. Omitting fuel thus leads to overly optimistic bounds.

* With CS01 in free derivation, N01 and `entry03` have the same pressure. The minimum at N04 is 40 bar. `entry01` must therefore be at least √(40² + K (y² + u²)).
* Even with CS01 active, the 70 bar limit at `entry02` bounds the pressure at N04 by √(70² − K (23.288² + y²)). The last two pipes impose on N05 at least √(40² + K (52.499 f)²).

| f | Minimum at entry01 if CS01 is derived, bar | Maximum at N04, bar | Minimum at N05, bar |
|---|---:|---:|---:|
| 1 | 68.480452 | 43.067898 | 55.408857 |
| 1.01 | 69.153084 | 42.419934 | 55.674871 |
| 1.03 | 70.532594 | 41.073241 | 56.210969 |

At the initialization of unavailability, the 60 bar from the initial day are incompatible with the bounds. Sole non-convergence does not demonstrate this. At peak load +3%, the additional hypothesis of CS01 derivation would be incompatible with the 70 bar steady-state ceiling. During peak period B14, CS01 remains active. The minimal ratio of CS02 would then be approximately 1.369 in steady state. These calculations neither resolve the capacity of the machines nor the peak transient holding, during which the pipes may return gas.

## Test fixed before integration

The `fixed` branch maintains commands B14 at 60 bar. The `support` branch modifies only the absolute pressure of `entry01` at the 25 hourly nodes.

| Case | Law, bar | Minimum at 18 h, bar | Maximum at 6 h, bar |
|---|---:|---:|---:|
| Peak period, CS01 and CS02 active | 60 f | 59.4 | 61.8 |
| CS01 derived, CS02 active | 69.25 f | 68.5575 | 69.9425 |

In derivation, targeting 41 bar at the suction of CS02 at the start with an indicative service consumption of 0.389242 kg/s yields 69.269 bar at `entry01` via the first formula, rounded to the nearest quarter bar. The engine recalculates the fuel. The dependence on f is inspired by the homogeneity of quadratic losses. It remains a hypothesis since two injections are fixed and the inventory and machines vary. There is neither throttling nor retuning during the day.

The test compares serialized schedules by restoring the sole anchoring pressure to 60 bar. It also rejects an artificial reduction of the outlet flow rate. Same network, same constraints, same operating modes and speeds, same withdrawals, same interpolations, and same rules B14 in both branches. Both solutions use a relative tolerance of 10⁻¹⁰ and a continuity tolerance of 10⁻¹². The reference case thus differs from the initial calculation in terms of relative precision. The cumulative balance threshold remains at 10⁻⁷ kg. The test preserves frozen profiles in read-only mode. A successful support would qualify only a new command with unchanged demand.

## Replay and read

In the backend container with limited scope of [acceptance test B14](journee.md), execute the first command, then the second command twice at cold start. Preserve all status records and both complete logs, even after rejection.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_active pointe11:: -- --test-threads=1
cargo test --locked --release -p gazflow-io --test transient_day_active pointe11::pressure_only_days -- --ignored --exact --nocapture --test-threads=1
```

Starting from the root, compare entire lines and apply reader B14 to each branch. Margins indicate the signed minimum in Pa or kg/s and its instant in seconds, including the initial state. Identical prescribed commands are insufficient to establish service in case of shutdown. An inventory deviation is forbidden to interpret a consumption change as an economy when both service and inventory are identical.

```sh
PYTHONPATH=docs/science/validation/transient/b14 python3 -B - "$JOURNAL" "$REJEU" <<'PY'
import json, sys
from check_active_day import reasons

def read(path):
    with open(path, encoding="utf-8") as log:
        rows = [json.loads(line.split("B14-P11 ", 1)[1])
                for line in log if "B14-P11 " in line]
    keys = [(v, a) for v in ("peak", "outage") for a in ("fixed", "support")]
    if [(r["variant"], r["arm"]) for r in rows] != keys:
        raise ValueError("Matrice absente, incomplète ou dupliquée")
    if len({r["plan_sha256"] for r in rows}) != 4:
        raise ValueError("Calendriers dupliqués")
    for row in rows:
        if "stamp" in row and row["stamp"]["boundaries_sha256"] != row["plan_sha256"]:
            raise ValueError("Empreinte de calendrier incohérente")
    return rows

rows = read(sys.argv[1])
if rows != read(sys.argv[2]):
    raise ValueError("Rejeu différent")
failed = False
for row in rows:
    issues = reasons(row)
    print(row["variant"], row["arm"], issues, row.get("residual_kg"))
    for name, margin in sorted(row.get("margins", {}).items()):
        if name.startswith(("entry", "exit", "N04/", "N05/")):
            print(name, margin)
    if row["arm"] == "support" and issues:
        failed = True
sys.exit(int(failed))
PY
```

Rejections from `fixed` are preserved as reference cases. A positive conclusion on both supports requires successful test execution, replay, and reader operation for both branches. The result does not replace any line in matrix B14.
