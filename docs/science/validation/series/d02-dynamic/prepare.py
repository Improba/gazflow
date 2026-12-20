"""Evaluator only. One draw, two independent B05 grids and a masked archive."""
import argparse
from hashlib import sha256
import math
from pathlib import Path
import runpy
import secrets

from frozen import COUNT, REFERENCE, STEP_MS, digest, number, read, require, sources, spec, write


def uniform(seed, name):
    block = sha256(f"{seed}/{name}".encode()).digest()[:8]
    return int.from_bytes(block, "big") / 2**64


def dynamic_case(protocol, nonce):
    ref = protocol["reference"]
    a, b, c = [math.tau * uniform(nonce, name) for name in "abc"]
    grid = range(0, protocol["duration_s"] + 1, ref["profile_step_s"])
    coupled = protocol["schema"] == "gazflow-d02-dynamic-coupled/1"
    rate = 2 if coupled else 1
    b_rate = [-(4 + 1.5 * math.sin(math.tau*(rate*t)/21600+a)) for t in grid]
    d_rate = [-(14 + 4 * math.sin(math.tau*(rate*t)/28800+b) + 2 * math.cos(math.tau*(rate*t)/10800+c)) for t in grid]
    seeds = {"ab": 10., "bd": 6., "ac": 8., "dc": -8.}
    if coupled:
        seeds["bc"] = 1.
    return {"size": 4, "variant": protocol["schema"], "network": protocol["network"],
            "pressure_pa_abs": {"A": ref["supply_pa_abs"]},
            "source_pressure_pa_abs": dict.fromkeys("ABCD", ref["supply_pa_abs"]),
            "flow_kg_s": {"B": b_rate, "D": d_rate}, "profile_step_s": ref["profile_step_s"],
            "seed_flow_kg_s": seeds,
            "darcy": dict.fromkeys(seeds, ref["darcy"]),
            "contract": {"duration_s": protocol["duration_s"], "isothermal_sound_m_s": ref["sound_m_s"],
                         "sample_interval_s": protocol["sample_interval_s"],
                         "limits": {"max_mach_isothermal": ref["max_mach_isothermal"]}}}


def reference_check(run, ref):
    rows = run["readings"]
    require(run["status"] == "converged" and len(rows) == COUNT, "Incomplete dynamic reference")
    for i, row in enumerate(rows):
        require(row["time_s"] == i * STEP_MS / 1000 and row["pressure_pa_abs"]["A"] == ref["supply_pa_abs"]
                and 0 <= row["max_mach_isothermal"] < ref["max_mach_isothermal"]
                and abs(row["stock_defect_kg"]) <= ref["max_stock_defect_kg"]
                and all(number(p) and p > 0 for p in row["pressure_pa_abs"].values())
                and all(number(q) for port in ("inlet_flow_kg_s", "outlet_flow_kg_s")
                        for q in row[port].values()), f"Invalid reference at {i}")
    stock = [r["linepack_kg"] for r in rows]
    split = max(abs(r["inlet_flow_kg_s"]["dc"] - r["outlet_flow_kg_s"]["dc"]) for r in rows)
    require(max(stock) - min(stock) >= ref["min_linepack_swing_kg"]
            and split >= ref["min_inlet_outlet_difference_kg_s"], "No resolved dynamic storage")
    return {"cells": run["cells"], "versions": run["versions"], "linepack_swing_kg": max(stock) - min(stock),
            "max_port_difference_kg_s": split, "max_mach": max(r["max_mach_isothermal"] for r in rows),
            "max_stock_defect_kg": max(abs(r["stock_defect_kg"]) for r in rows)}


def observations(protocol, case, rows, nonce):
    coupled = protocol["schema"] == "gazflow-d02-dynamic-coupled/1"
    noise_seed = nonce if coupled else 0
    generator = "d02-dynamic-coupled/1-observation" if coupled else "d02-dynamic/1-observation"
    policy = protocol["observations"]
    sensors = [{"id": name, "location": node, "unit": unit,
                "provenance": {"kind": "synthetic", "generator": generator, "seed": 0}}
               for name, node, unit in policy["channels"]]
    events = []
    for i, row in enumerate(rows):
        for name, node, unit in policy["channels"]:
            if unit == "pa_abs":
                value = row["pressure_pa_abs"][node]
                sigma = policy["pressure_stddev_pa"]
                if name == "pc" and i >= policy["bias_pc_start"]:
                    value += policy["bias_pc_pa"]
            else:
                rates = case["flow_kg_s"][node]
                index = row["time_s"] / case["profile_step_s"]
                lo = min(int(index), len(rates) - 2)
                fraction = index - lo
                value = rates[lo] * (1-fraction) + rates[lo+1] * fraction
                sigma = policy["flow_stddev_kg_s"]
            value += math.sqrt(12) * sigma * (uniform(noise_seed, f"{name}-{i}") - .5)
            quality = "good"
            if ((unit == "pa_abs" and i in policy["pressure_gaps"])
                    or (name == "pb" and i == policy["missing_pb"])
                    or (name == "qd" and i == policy["missing_qd"])):
                value, quality = None, "missing"
            elif name == "pc" and i == policy["suspect_pc"]:
                quality = "suspect"
            elif name == "qb" and i == policy["bad_qb"]:
                quality = "bad"
            events.append({"id": f"{name}-{i}", "sensor": name, "measured_utc_ms": i*STEP_MS,
                           "received_utc_ms": i*STEP_MS, "revision": 1, "quality": quality,
                           "value": value, "uncertainty_stddev": sigma})
    return {"schema_version": "gazflow-measurements/v1", "source": "D02 dynamic B05",
            "window_start_utc_ms": 0, "window_end_utc_ms": COUNT*STEP_MS,
            "replay_end_utc_ms": COUNT*STEP_MS, "sensors": sensors, "events": events}


def prepare(root, replay_seed):
    code = sources()
    protocol = spec()
    ref = protocol["reference"]
    solver = runpy.run_path(str(REFERENCE))["integrate"]
    private = root / "reserved"
    private.mkdir(parents=True, mode=0o700)
    visible = root / "measurements"
    visible.mkdir()
    nonce = secrets.token_hex(16) if replay_seed is None else read(replay_seed)["nonce"]
    seed = private / "seed.json"
    write(seed, {"nonce": nonce, "sources": code})
    print(f"seed_sha256={digest(seed)}", flush=True)
    case = dynamic_case(protocol, nonce)
    grids, stats = {}, {}
    for kind in ("coarse", "fine"):
        run = solver(case, ref[kind], protocol["duration_s"])
        stats[kind] = reference_check(run, ref)
        grids[kind] = run["readings"]
    for field, site, gate in (("pressure_pa_abs", "D", "max_coarse_fine_pa"),
                              ("inlet_flow_kg_s", "dc", "max_coarse_fine_kg_s")):
        gap = max(abs(x[field][site] - y[field][site])
                  for x, y in zip(grids["coarse"], grids["fine"], strict=True))
        stats[gate] = gap
        require(gap <= ref[gate], f"Inadequate reference refinement: {gate}={gap}")
    data = visible / "observations.json"
    truth = private / "truth.json"
    write(data, observations(protocol, case, grids["fine"], nonce))
    write(truth, {"checks": stats, "targets": protocol["targets"],
                  "rows": [[i*STEP_MS, r["pressure_pa_abs"]["D"], r["inlet_flow_kg_s"]["dc"]]
                           for i, r in enumerate(grids["fine"])]})
    manifest = root / "manifest.json"
    write(manifest, {"sources": code, "seed_sha256": digest(seed), "data_sha256": digest(data),
                     "truth_sha256": digest(truth)})
    print(f"manifest_sha256={digest(manifest)}", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--replay-seed", type=Path, help="Reproduce an existing frozen draw in a new directory")
    args = parser.parse_args()
    prepare(args.root, args.replay_seed)
