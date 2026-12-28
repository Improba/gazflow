"""Contrôle du témoin en Y à partir de la sortie du test Rust, Python standard."""
import hashlib
import json
import math
import sys
from pathlib import Path

PROTOCOL = "dbeae96a9e959f9f968a247f5f207491e315224cfc25dae9e866d7e367f6865e"
VALVE_PROTOCOL = "599459b7982a7ce17bf0b153c44970e7e672838e9c37d9586d7a7df6055931fc"
ARRIVAL_PROTOCOL = "5ea63e9fe3d45ee0a730f9a79e54a1cf2e1f810d0a522622ec91a981a30774a7"
WINDOWS = {
    "uniform": (),
    "commands": ((0, 10),),
    "arrivals": ((1.75, 12.25), (13.75, 20.25)),
    "propagation": ((1.75, 20.25),),
}
P0 = 3_000_000
A = math.pi / 4
Q = 1000 * A / 400
BASE = 4800 * A * P0 / 400**2
# Nom, retard, amplitude et point de départ dans les unités SI du résultat.
PROBES = (
    ("p_j", 4, 1000, P0), ("p_a", 12, 2000, P0), ("p_b", 12, 2000, P0),
    ("q_sj", 4, Q, 0), ("q_ja", 4, 0.36 * Q, 0), ("q_jb", 4, 0.64 * Q, 0),
)
DX = (50, 25, 12.5)
DT = (0.25, 0.125, 0.0625)


def require(ok, why):
    if not ok:
        raise ValueError(why)


def wave(t):
    return min(1, max(0, (t - 2) / 2)) - min(2, max(0, t - 6))


def stock(t):
    # Primitive de la somme des changements de pente de la source.
    return BASE + Q * sum(m * max(0, t - k)**2 / 2
                          for k, m in ((2, 0.5), (4, -0.5), (6, -1), (8, 1)))


def front(points, delay, reverse):
    # Le plateau de durée 2 s sépare les fenêtres de recherche des deux fronts.
    start, end = (delay + 5, 21) if reverse else (0, delay + 5)
    y = [(t, (1 - u) / 2 if reverse else u) for t, u in points if start <= t <= end]
    intervals = []
    for threshold in (0.1, 0.5, 0.9):
        hits = [(a, b, a + (b - a) * (threshold - x) / (z - x))
                for (a, x), (b, z) in zip(y, y[1:]) if x < threshold <= z]
        intervals.append(hits)
    exact = [delay + (6 if reverse else 2) + dt for dt in (0.2, 1, 1.8)]
    result = {
        "intervals_s": intervals,
        "ambiguous": sum(len(hits) != 1 for hits in intervals),
        "outside": sum(len(hits) == 1 and not hits[0][0] <= ref <= hits[0][1]
                       for hits, ref in zip(intervals, exact)),
    }
    if all(len(hits) == 1 for hits in intervals):
        t10, t50, t90 = (hits[0][2] for hits in intervals)
        result["bias_s"] = t50 - delay - (7 if reverse else 3)
        result["width_s"] = t90 - t10
    return result


def probe(rows, index, delay, amplitude, baseline):
    points = [(0, 0)] + [(r[0], (r[index] - baseline) / amplitude) for r in rows]
    errors = [(t, abs(y - wave(t - delay))) for t, y in points]
    return {
        "max_relative_to_amplitude": max(e for _, e in errors),
        "max_si": amplitude * max(e for _, e in errors),
        "common_si": amplitude * max(e for t, e in errors if t % 0.25 == 0),
        "overshoot": max(0, max(abs(y) - 1 for _, y in points)),
        "rise": front(points, delay, False),
        "reversal": front(points, delay, True),
    }


def assess(run):
    rows = run["rows"]
    t = 0
    for row in rows:
        local = any(start <= t < end for start, end in WINDOWS[run["windows"]])
        t += 0.0625 if local else run["dt"]
        require(len(row) == 10 and all(map(math.isfinite, row)) and row[0] == t,
                f"valeur ou date invalide à {t} s")
    require(t == 21 and run["stages"] == 2 * len(rows), "horizon ou étages")
    require(sum(r[0] % 0.25 == 0 for r in rows) == 84, "dates communes")
    junction = max(abs(r[4] - r[5] - r[6]) for r in rows)
    per_step = max(abs(r[8]) for r in rows)
    cumulative = max(abs(r[9]) for r in rows)
    require(max(per_step, cumulative) <= 1e-7 and junction <= 1e-8, "bilan")
    return {
        "steps": len(rows), "stages": run["stages"],
        "junction_kg_s": junction, "step_kg": per_step, "cumulative_kg": cumulative,
        "max_stock_error_kg": max(abs(r[7] - stock(r[0])) for r in rows),
        "probes": {name: probe(rows, i, *spec)
                   for i, (name, *spec) in enumerate(PROBES, 1)},
    }


def failures(result):
    if result["max_stock_error_kg"] > 0.001:
        yield "stock"
    for name, p in result["probes"].items():
        for key in ("max_relative_to_amplitude", "overshoot"):
            if p[key] > 0.05:
                yield f"{name} {key}"
        for key in ("rise", "reversal"):
            f = p[key]
            if "bias_s" not in f:
                yield f"{name} {key} crossings"
                continue
            if abs(f["bias_s"]) > 0.0625:
                yield f"{name} {key} phase"
            if abs(f["width_s"] - 1.6) > 0.125:
                yield f"{name} {key} width"


def campaign(records):
    required = {(dx, dt, "uniform") for dx in DX for dt in DT}
    required.update((12.5, 0.25, name) for name in WINDOWS if name != "uniform")
    data, traces = {}, {}
    report = {"grids": [], "failures": []}
    for run in records:
        dx, dt = run["dx"], run["dt"]
        key = (dx, dt, run.get("windows", "uniform"))
        require(key in required, "grille imprévue ou répétée")
        required.remove(key)
        floor = dx / (800 * (1 - 1 / math.sqrt(2)))
        require(abs(run["floor"] - floor) <= 1e-12, "plancher")
        if dt <= floor:
            require(run["stop"] == [0, 2] and "rows" not in run, "refus attendu")
            report["grids"].append(run)
        else:
            require("stop" not in run, "arrêt inattendu")
            require(run["newton"] == 1e-8, "options Newton hors du rejeu B05")
            data[key] = assess(run)
            if dx == 12.5 and (dt == 0.0625 or key[2] != "uniform"):
                traces[key[2]] = {r[0]: r[1:8] for r in run["rows"]}
            report["grids"].append({"dx": dx, "dt": dt, "windows": key[2],
                                    "floor": floor, **data[key]})
    require(not required, f"grilles absentes {required}")
    for name, *_ in PROBES:
        errors = [data[dx, dt, "uniform"]["probes"][name]["common_si"]
                  for dx, dt in zip(DX, DT)]
        if not errors[0] > errors[1] > errors[2]:
            report["failures"].append(f"{name} diagonal")
    report["failures"].extend(failures(data[12.5, 0.0625, "uniform"]))
    report["window_failures"] = {name: list(failures(data[12.5, 0.25, name]))
                                 for name in WINDOWS if name != "uniform"}
    # Diagnostic complémentaire. Des maxima égaux peuvent cacher un écart tardif.
    fine = traces.pop("uniform")
    report["versus_fine"] = {}
    for name, rows in traces.items():
        gaps = [[abs(x - y) for x, y in zip(row, fine[t])] for t, row in rows.items()]
        report["versus_fine"][name] = {
            "common_times": len(rows),
            "pressure_pa": max(max(d[:3]) for d in gaps),
            "flow_kg_s": max(max(d[3:6]) for d in gaps),
            "stock_kg": max(d[6] for d in gaps),
        }
    return report


def valves(records):
    expected = {(0.25, 0.25), (0.125, 0.125), (0.125, 0.01)}
    for run in records:
        key = run["dt"], run["tolerance"]
        require(key in expected, "essai de vanne imprévu ou répété")
        expected.remove(key)
        event = run["event"]
        left, right = event["bracket_start_s"], event["trigger_time_s"]
        action = event["action_time_s"]
        require(right > left and action == right + 1.5, "franchissement ou délai")
        require(event["tolerance_met"] == (right - left <= run["tolerance"]),
                "tolérance de datation")
        require((run["monitor"]["status"] == "unresolved") == (run["tolerance"] == 0.01),
                "résolution du déclenchement")
        require(abs(run["actual_error_kg"]) <= 0.001 and
                abs(run["ideal_error_kg"] - run["actual_error_kg"]
                    - (stock(action) - stock(8.5625))) < 1e-9, "inventaire isolé")
        run["contains_exact"] = left <= 7.0625 <= right
        run["trigger_error_s"] = right - 7.0625
    require(not expected, "essais de vanne incomplets")
    return records


if __name__ == "__main__":
    path = Path(__file__).with_name("protocole.md")
    require(hashlib.sha256(path.read_bytes()).hexdigest() == PROTOCOL, "protocole modifié")
    require(hashlib.sha256(path.with_name("fermeture.md").read_bytes()).hexdigest()
            == VALVE_PROTOCOL, "protocole de fermeture modifié")
    require(hashlib.sha256(path.with_name("arrivees.md").read_bytes()).hexdigest()
            == ARRIVAL_PROTOCOL, "protocole des temps de vol modifié")
    lines = Path(sys.argv[1]).read_text().splitlines()
    require(any("test result: ok. 3 passed" in line for line in lines), "tests Rust incomplets")
    result = campaign(json.loads(line.split("Y66 ", 1)[1]) for line in lines if "Y66 {" in line)
    result["valves"] = valves([json.loads(line.split("V66 ", 1)[1])
                               for line in lines if "V66 {" in line])
    print(json.dumps(result, indent=2, allow_nan=False))
    sys.exit(int(bool(result["failures"] or any(result["window_failures"].values()))))
