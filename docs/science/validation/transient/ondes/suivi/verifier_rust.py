"""Numerical checks of gazflow-pipe. No reference field is passed to the executable."""
import hashlib
import json
import math
from pathlib import Path
import subprocess
import sys

from transport import Step
from mesurer import bench, experiment as wave, screen


def calculate(binary, payload):
    raw = json.dumps(payload, allow_nan=False).encode()
    data = json.loads(subprocess.run([binary], input=raw, stdout=subprocess.PIPE,
                                     check=True, timeout=60).stdout)
    bench.need(data["method"] == "isolated_characteristic_pipe/v1", "method")
    return data


def ramps(binary):
    def run(config, cells, dt, threshold):
        pipe = {key: config[key] for key in (*wave.CONFIG, "source_pa")}
        request = dict(pipe=pipe, cells=cells, friction=True, max_step_s=dt,
                       duration_s=config["horizon_s"],
                       closure=dict(kind="below", outlet_pa=threshold))
        data = calculate(binary, request)
        bench.need(abs(data["initial_mass_kg"]-bench.M0) <= 1e-11*bench.M0, "inventory")
        return data["action_s"], [Step(**item) for item in data["samples"]]
    result = screen(solver=run)
    result["scope"] = "gazflow-pipe, conduite isolée. Calcul distinct du réseau TR-BDF2."
    return result


def reflected(binary, a, f, friction, n):
    dt = 6/n
    source = [[0, 3e6], [a, 3e6], [a+2, 3e6-500], [f, 3e6-500]]
    request = dict(pipe=dict(wave.CONFIG, source_pa=source), cells=n,
                   friction=friction, max_step_s=dt, duration_s=wave.DATES[-1],
                   closure=dict(kind="at", time_s=f), profile_times_s=wave.DATES)
    data = calculate(binary, request)
    bench.need(data["action_s"] == f, "closure")
    bench.need(abs(data["initial_mass_kg"]-bench.M0) <= 1e-11*bench.M0, "inventory")
    t, closed_mass, peak = 0., None, 0.
    defects = []
    steps = iter(data["samples"])
    for target in (a, a+2, f, *wave.DATES):
        while t < target:
            s = Step(**next(steps))
            bench.need(s.t == min(target, t+dt), "step calendar")
            bench.need(all(math.isfinite(x) for x in vars(s).values()), "invalid sample")
            bench.need(0 <= s.local_defect_kg*n <= 1e-12*bench.M0, "local balance")
            bench.need(abs(s.defect_kg) <= 1e-12*bench.M0, "step balance")
            bench.need(abs(s.outlet_kg) <= 1e-9*(s.t-t), "outlet transfer")
            if closed_mass is not None:
                bench.need(abs(s.flow) <= 1e-9 and abs(s.inlet_kg) <= 1e-9*(s.t-t), "closed")
                bench.need(abs(s.mass-closed_mass) <= 1e-7, "isolated mass")
            if s.t == f:
                closed_mass = s.mass
            if not friction and s.t > 8:
                peak = max(peak, abs(s.outlet_pa-3e6-wave.wave(s.t-4, a, f)))
            defects.append(s.defect_kg)
            t = s.t
    bench.need(next(steps, None) is None, "extra step")
    bench.need(abs(math.fsum(defects)) <= 1e-11*bench.M0, "cumulative balance")
    if not friction:
        low, high = data["invariant_range_pa"]
        bench.need(-1000-1e-8 <= low <= high <= 1e-8, "overshoot")
    bench.need([item["time_s"] for item in data["profiles"]] == list(wave.DATES), "dates")
    fields = {}
    for item in data["profiles"]:
        cells = item["relative_pressure_pa_and_flow_kg_s"]
        bench.need(len(cells) == n and all(len(row) == 2 and
                   all(math.isfinite(x) for x in row) for row in cells), "fields")
        fields[item["time_s"]] = cells
    row = dict(n=n, steps=len(defects), maximum_step_defect_kg=max(map(abs, defects)))
    if not friction:
        row["outlet_peak_after_8_pa"] = peak
    return row, fields


def series(binary, a, f, friction):
    results = [reflected(binary, a, f, friction, n) for n in wave.GRIDS]
    previous = None
    for i, (row, fields) in enumerate(results):
        if friction and i+1 == len(results):
            break
        if friction:
            target = {t: wave.restrict(results[i+1][1][t]) for t in wave.DATES}
        else:
            target = {t: wave.exact(t, row["n"], a, f) for t in wave.DATES}
        diff = wave.errors(fields, target)
        row["l1"] = diff
        if previous is not None:
            row["ratio"] = {key: diff[key]/previous[key] for key in wave.FIELDS}
            bench.need(max(row["ratio"].values()) <= 1/math.sqrt(2), "L1 refinement")
        previous = diff
    return [row for row, _ in results]


def verify(binary):
    raw = Path(wave.__file__).with_name("protocole.md").read_bytes().replace(b"\r\n", b"\n")
    bench.need(hashlib.sha256(raw).hexdigest() == wave.PROTOCOL, "protocol")
    shifted = {phase+suffix: series(binary, a, f, friction)
               for phase, (a, f) in wave.PHASES.items()
               for suffix, friction in (("_ideal", False), ("_drag", True))}
    return dict(protocol=wave.PROTOCOL, ramps=ramps(binary), shifted=shifted)


if __name__ == "__main__":
    print(json.dumps(verify(Path(sys.argv[1]).resolve()), indent=2, allow_nan=False,
                     ensure_ascii=False))
