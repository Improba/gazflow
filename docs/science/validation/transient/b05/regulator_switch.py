"""Audit two computed mode changes against characteristics, through t=3 s < L/c."""
import argparse
from hashlib import sha256
import json
import math
from pathlib import Path
import re


GRIDS = [(64, .125), (128, .125), (128, .0625), (256, .0625), (256, .03125)]
AREA, C, L = .16 * math.pi, 400., 1600.
Q, CAP, DP = 50., 4_500_000., 1000.
T = L/C
A = 85/64
B = T-A
DELTA = DP * math.sin(math.pi*A/T)**2
P0 = CAP-DELTA
SCALES = dict(p_pa=DP, in_kg_s=AREA*DP/C, out_kg_s=AREA*DP/C, mass_kg=AREA*L*DP/C**2)


def require(ok, label):
    if not ok:
        raise ValueError(label)


def reference(t):
    # J- reaches the regulator from x=ct. J+ reaches the outlet from x=L-ct.
    h = DP * math.sin(math.pi*t/T)**2
    excess = max(h-DELTA, 0.)
    def integral(x):
        return DP*(x/2 - T/(4*math.pi)*math.sin(2*math.pi*x/T))
    stop = min(B, max(A, t))
    curtailed = integral(stop)-integral(A)-DELTA*(stop-A)
    mass = AREA*L*(P0+DP/2)/C**2 - AREA/C*(integral(t)+curtailed)
    return dict(p_pa=min(CAP, P0+h), in_kg_s=Q-AREA/C*excess, out_kg_s=Q+AREA/C*h,
                mass_kg=mass, mode="pressure" if A < t < B else "flow")


def number(x):
    return type(x) in (float, int) and math.isfinite(x)


def grid(record, cells, dt):
    label = f"{cells} cells, dt={dt}"
    require(record["cells"] == cells and record["dt_s"] == dt
            and number(record["p0_pa"]) and abs(record["p0_pa"]-P0) <= math.ulp(P0), label)
    steps = record["samples"]
    require(len(steps) == round(3/dt), f"{label} incomplete")
    previous, running, intervals = "flow", 0., []
    maxima, common = dict.fromkeys(SCALES, 0.), dict.fromkeys(SCALES, 0.)
    for index, row in enumerate(steps, 1):
        t = index*dt
        where = f"{label} t={t}"
        require(all(number(row[k]) for k in (*SCALES, "t", "step_kg", "cumulative_kg"))
                and row["t"] == t, where+" sample")
        expected = reference(t)
        changed = row["mode"] != previous
        require(row["changed"] is changed and row["mode"] == expected["mode"], where+" mode")
        if changed:
            intervals.append([t-dt, t])
        previous = row["mode"]
        running += row["step_kg"]
        require(abs(row["step_kg"]) <= 1e-12*row["mass_kg"]
                and abs(row["step_kg"]) <= 1e-8 and row["cumulative_kg"] == running, where+" balance")
        for field, scale in SCALES.items():
            error = abs(row[field]-expected[field])
            require(error <= .0125*scale, where+" "+field)
            maxima[field] = max(maxima[field], error)
            if t % .5 == 0:
                common[field] = max(common[field], error)
    require(abs(running) <= min(1e-7, 1e-11*steps[-1]["mass_kg"]), label+" final balance")
    require(len(intervals) == 2 and all(lo < t < hi for (lo, hi), t in zip(intervals, (A, B))),
            label+" switch brackets")
    return dict(cells=cells, dt_s=dt, intervals_s=intervals, max_error=maxima,
                common_max_error=common, cumulative_kg=running)


def unique(pairs):
    obj = dict(pairs)
    require(len(obj) == len(pairs), "duplicate JSON key")
    return obj


def audit(text):
    lines = text.splitlines()
    markers = [(i, s.split("R03-REG ", 1)[1]) for i, s in enumerate(lines) if "R03-REG " in s]
    endings = [(i, s) for i, s in enumerate(lines) if s.startswith("test result:")]
    require(len(markers) == len(GRIDS) and len(endings) == 1 and endings[0][0] > markers[-1][0]
            and re.match(r"test result: ok\. 1 passed; 0 failed;", endings[0][1]), "incomplete test")
    reports = [grid(json.loads(raw, object_pairs_hook=unique), cells, dt)
               for (_, raw), (cells, dt) in zip(markers, GRIDS)]
    for coarse, fine in ((reports[0], reports[2]), (reports[2], reports[4])):
        for field in SCALES:
            require(fine["common_max_error"][field] <= .6 * coarse["common_max_error"][field],
                    f"refinement {fine['cells']} {field}")
    overlap = [[max(r["intervals_s"][i][0] for r in reports),
                min(r["intervals_s"][i][1] for r in reports)] for i in range(2)]
    return dict(scope="single frictionless regulator, imposed TR-BDF2, 0 to 3 s",
                exact_s=[A, B], common_intervals_s=overlap, grids=reports)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    args = parser.parse_args()
    try:
        raw = args.log.read_bytes()
        result = audit(raw.decode())
        print(json.dumps(dict(result, log_sha256=sha256(raw).hexdigest()), indent=2, allow_nan=False))
    except (OSError, ValueError, KeyError, TypeError, IndexError, OverflowError) as error:
        parser.exit(1, f"R03 refusé, {error}\n")
