"""Rejeu et différences aux instants communs des journées de service du 11."""
import argparse
import hashlib
import json
from pathlib import Path

from check_active_day import ACTIVE, compare, finite, reasons

NETWORK = "623edf83c276a9aa04fa30afc0c5e5d9ff8516fa5665d49e41a039f1d940ddb7"
PLANS = {
    "nominal": "68192eefd453d16d04460487ce49bea75012dda208f9dad33dbc43a804d6d18d",
    "peak": "bffb3f7921eae4554b5167639e374fd2107e0325b3a1c08f7b553438911299c4",
    "outage": "df8f05ed505de014e9f441cbac25b7b46765f87d76640889840ce0dd77a836ff",
}
A, B, C, D, E, F = GRIDS = ((300, 28), (150, 28), (75, 28), (150, 56), (75, 56), (75, 112))
PAIRS = ((A, B), (B, C), (C, E), (E, F), (D, E), (A, F))
PIPES = set("""pipe01_entry01_entry03 pipe02_N01_N02 pipe03_entry02_N03
pipe04_N02_exit01 pipe05_N02_N04 pipe06_N03_N04 pipe07_N05_exit02 pipe08_N05_exit03""".split())
NODES = set("N01 N02 N03 N04 N05 entry01 entry02 entry03 exit01 exit02 exit03".split())
FIELDS = {
    "pressure_pa": NODES,
    "flow_kg_s": PIPES | set(ACTIVE[11]) | {"V01_N01_N03"},
    "fuel_kg_s": set(ACTIVE[11]),
}
MARGINS = ({f"{node}/{bound}_pa" for node in NODES for bound in ("min", "max")}
           | {f"{pipe}/max_pa" for pipe in PIPES})


def require(condition, message):
    if not condition:
        raise ValueError(message)


def validate(row):
    variant = row["variant"]
    dt = row["step_s"]
    n = 86400 // dt
    tag = f"{variant} {dt} s {row['cells_per_pipe']} cellules"
    stamp = row["stamp"]
    solver = stamp["solver_options"]
    control = solver["step_control"]
    model = stamp["model_options"]
    require(row["size"] == 11 and stamp["network_sha256"] == NETWORK
            and stamp["boundaries_sha256"] == PLANS[variant]
            and stamp["eos_evaluation"] == "direct"
            and model == dict(eos="ideal_gas", friction="nikuradse", convective_term=False,
                              quality=False, thermal=False,
                              reference_conditions=dict(pressure_pa=101325, temperature_k=273.15))
            and solver["integrator"] == "tr_bdf2" and solver["max_iterations"] == 80
            and solver["relative_tolerance"] == 1e-10 and solver["continuity_tolerance"] == 1e-12
            and control["adaptive"] is False and control["max_seconds"] == dt, tag + " configuration")
    points = row["series"]
    balance = row["balance"]
    outcome = row["outcome"]
    require(len(points) == n + 1 and balance["accepted_steps"] == n
            and balance["last_accepted_time_s"] == 86400 and row["hours"] == list(range(1, 25))
            and outcome["rejected"] == 0 and outcome["reductions"] == []
            and "error" not in outcome and outcome["initial_equilibrium"] is True, tag + " pas")
    require(points[0]["stock_kg"] == row["initial_kg"] and points[-1]["stock_kg"] == row["final_kg"],
            tag + " stock")
    require(set(k for k in row["margins"] if k.endswith("_pa")) == MARGINS, tag + " marges")
    if variant == "outage":
        require(balance["stations"][ACTIVE[11][0]]["modes"] == {"bypass": n}, tag + " bypass")
    for i, point in enumerate(points):
        require(point["time_s"] == i * dt and finite(point["stock_kg"]) and point["stock_kg"] > 0,
                tag + f" instant {i}")
        for key, names in FIELDS.items():
            require(set(point[key]) == names and all(map(finite, point[key].values())),
                    tag + f" {key} {i}")


def read(path):
    rows = {}
    with path.open(encoding="utf-8") as stream:
        for line in stream:
            if not line.startswith("B14-GRID11 "):
                continue
            row = json.loads(line.split(" ", 1)[1])
            grid = row["step_s"], row["cells_per_pipe"]
            key = row["variant"], grid
            require(key not in rows and key[0] in PLANS and grid in GRIDS, f"Cas inattendu {key}")
            validate(row)
            rows[key] = row
    require(len(rows) == len(GRIDS) * len(PLANS), "Matrice incomplète")
    return rows


def differences(left, right, stride):
    """Le premier maximum, dans l'ordre des dates puis des identifiants."""
    maxima = {}
    initial = left["series"][0]["stock_kg"] - right["series"][0]["stock_kg"]

    def add(key, difference, component=None):
        value = abs(difference)
        if key not in maxima or value > maxima[key]["abs"]:
            maxima[key] = dict(abs=value, time_s=t, component=component)

    for t in range(stride, 86401, stride):
        a, b = (r["series"][t // r["step_s"]] for r in (left, right))
        require(a["time_s"] == b["time_s"] == t, "Instants incompatibles")
        for key, names in FIELDS.items():
            for name in sorted(names):
                add(key, a[key][name] - b[key][name], name)
        stock = a["stock_kg"] - b["stock_kg"]
        add("stock_kg", stock)
        add("change_kg", stock - initial)
    return dict(stride_s=stride, initial_abs_kg=abs(initial), maxima=maxima)


def study(rows, variant):
    cases = []
    for grid in GRIDS:
        r = rows[variant, grid]
        margin, time, name = min((*r["margins"][k], k) for k in MARGINS)
        cases.append(dict(step_s=grid[0], cells=grid[1], residual_kg=r["residual_kg"],
                          margin_pa=margin, time_s=time, constraint=name, issues=reasons(r),
                          trace_sha256=r["trace_sha256"]))
    pairs = [dict(left=x, right=y, **differences(rows[variant, x], rows[variant, y], x[0]))
             for x, y in PAIRS]
    fine = differences(rows[variant, B], rows[variant, C], A[0])

    def decrease(first, second):
        return {key: value["abs"] > second["maxima"][key]["abs"]
                for key, value in first["maxima"].items()}

    return dict(cases=cases, pairs=pairs, fine_time_at_300s=fine,
                decreasing_time=decrease(pairs[0], fine), decreasing_space=decrease(pairs[2], pairs[3]))


def report(first, second):
    require(not first.samefile(second), "Deux journaux distincts requis")
    rows = read(first)
    other = read(second)
    compare(rows.values(), (other[k] for k in rows))
    protocol = Path(__file__).with_name("protocole-maillage11.md")
    return dict(protocol_sha256=hashlib.sha256(protocol.read_bytes()).hexdigest(),
                network_sha256=NETWORK, commands=PLANS,
                studies={v: study(rows, v) for v in PLANS})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", nargs=2, type=Path)
    print(json.dumps(report(*parser.parse_args().logs), indent=2, ensure_ascii=False, allow_nan=False))
