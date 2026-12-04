"""Run the headless full-order morgen endpoint model on a neutral transient case."""

import json
import math
import re
import subprocess
import tempfile
from pathlib import Path

from oracle_io import cli, load_case, output

MORGEN = Path("/opt/morgen-1.2")


def convert(inputs, folder):
    net, closure, gas = (inputs[name] for name in ("network", "closure", "gas"))
    if closure.get("friction_law") != "morgen_1_2_nikuradse" or gas["eos"] != "ideal":
        raise ValueError("morgen adapter requires explicitly aligned ideal EOS and morgen_1_2_nikuradse friction")
    if any(edge["kind"] != "pipe" for edge in net["edges"]) or net.get("gas_sources"):
        raise ValueError("morgen adapter supports a single gas and plain pipes")
    nodes = {node["id"]: node["elevation_m"] for node in net["nodes"]}
    if len(set(nodes.values())) != 1 or closure.get("gravity_m_s2") != 0:
        raise ValueError("morgen adapter requires a flat network with explicitly disabled gravity")
    ids = {name: index for index, name in enumerate(sorted(nodes), 1)}
    starts = [edge["from"] for edge in net["edges"]]
    ends = [edge["to"] for edge in net["edges"]]
    supply = [name for name in ids if starts.count(name) == 1 and name not in ends]
    delivery = [name for name in ids if ends.count(name) == 1 and name not in starts]
    boundary = inputs["boundary_conditions"]
    pressure = dict(boundary["pressure_pa_abs"])
    injection = {name: value for name, value in boundary["mass_injection_kg_s"].items() if value or name in delivery}
    if not supply or not delivery or set(supply) != set(pressure) or set(delivery) != set(injection):
        raise ValueError("morgen recognizes pressure supplies and demand flows only at correctly oriented leaves")
    steps = inputs["transient"]
    dt, horizon = steps["dt_s"], steps["duration_s"]
    if not (type(dt) is int and type(horizon) is int and 0 < dt <= horizon and horizon % dt == 0):
        raise ValueError("positive integer dt_s must divide duration_s")
    interval = steps.get("output_interval_s", dt)
    if not (type(interval) is int and dt <= interval <= horizon and interval % dt == 0 and horizon % interval == 0):
        raise ValueError("output_interval_s must be a positive multiple of dt_s that divides duration_s")
    series = [(0, pressure.copy(), injection.copy())]
    for event in steps.get("steps", []):
        time = event["time_s"]
        if not (type(time) is int and series[-1][0] < time <= horizon and time % dt == 0):
            raise ValueError("step changes must be strictly ordered on the chosen time grid")
        if not set(event.get("pressure_pa_abs", {})) <= set(supply) or not set(event.get("mass_injection_kg_s", {})) <= set(delivery):
            raise ValueError("step changes may update only boundary nodes of the same kind")
        pressure.update(event.get("pressure_pa_abs", {}))
        injection.update(event.get("mass_injection_kg_s", {}))
        series.append((time, pressure.copy(), injection.copy()))
    if any(v <= 0 for _, values, _ in series for v in values.values()) or any(v > 0 for _, _, values in series for v in values.values()):
        raise ValueError("supply pressures must be positive and delivery injections nonpositive")

    scenario = folder / "networks/lv"
    scenario.mkdir(parents=True)
    header = "# type,from,to,length_m,diameter_m,height_diff_m,roughness_m\n"
    edges = [f"P,{ids[e['from']]},{ids[e['to']]},{e['length_m']},{e['diameter_m']},{nodes[e['to']]-nodes[e['from']]},{e['roughness_m']}" for e in net["edges"]]
    (scenario.with_suffix(".net")).write_text(header + "\n".join(edges) + "\n")
    # In morgen 1.2 format_scenario.m, "|" separates instants and ";" separates the boundary nodes.
    up = "|".join(";".join(str(pressures[name] / 1e5) for name in supply) for _, pressures, _ in series)
    uq = "|".join(";".join(str(-flows[name]) for name in delivery) for _, _, flows in series)
    ut = "|".join(str(t) for t, _, _ in series)
    (scenario / "case.ini").write_text(f"T0 = {gas['temperature_k'] - 273.15}\nRs = {gas['specific_gas_constant_j_kg_k']}\ntH = {horizon}\nup = {up}\nuq = {uq}\nut = {ut}\n")
    # Keep the distribution's initialization iterations, convergence tolerances and CFL settings.
    distribution = (MORGEN / "morgen.ini").read_text().splitlines()
    # Octave 7's textscan can turn inline comments or empty lines into unnamed fields.
    config = "\n".join(line.partition("#")[0].strip() for line in distribution if line.partition("#")[0].strip()) + "\n"
    for setting, choice in (("model_friction","nikuradse"),("model_compressibility","ideal"),("model_gravity","static")):
        config, count = re.subn(rf"^{setting}\s*=.*$", f"{setting} = {choice}", config, flags=re.MULTILINE)
        if count != 1:
            raise RuntimeError(f"unrecognized morgen configuration: {setting}")
    (folder / "morgen.ini").write_text(config)
    return supply, delivery, dt, horizon, interval


def validate_trajectory(rows, supply, delivery, dt, horizon):
    sources = [(name, "mass_injection_kg_s") for name in supply]
    sinks = [(name, "pressure_pa_abs") for name in delivery]
    channels = sources + sinks
    if len(rows) != len(channels) or any(len(row) != horizon // dt + 1 for row in rows):
        raise ArithmeticError("unexpected morgen trajectory dimensions")
    first_nonfinite = None
    first_nonpositive_pressure = None
    for step, values in enumerate(zip(*rows)):
        for (node, field), value in zip(channels, values):
            if not math.isfinite(value):
                if first_nonfinite is None:
                    first_nonfinite = f"nonfinite {node}.{field} at t={step * dt} s"
            elif field == "pressure_pa_abs" and value <= 0 and first_nonpositive_pressure is None:
                first_nonpositive_pressure = f"nonpositive {node}.{field} at t={step * dt} s"
        if first_nonfinite:
            break
    problems = [problem for problem in (first_nonpositive_pressure, first_nonfinite) if problem]
    if problems:
        raise ArithmeticError("; ".join(problems))


def run(case):
    if case["kind"] != "transient":
        raise ValueError("morgen adapter requires a transient case")
    with tempfile.TemporaryDirectory() as temp:
        folder = Path(temp)
        for name in ("utils", "models", "solvers", "reductors", "morgen.m"):
            (folder / name).symlink_to(MORGEN / name)
        supply, delivery, dt, horizon, interval = convert(case["input"], folder)
        program = f"y = morgen('lv','case','ode_end','imex1',{{}},'dt={dt}'); dlmwrite('trajectory.csv',y,',','precision','%.17g');"
        run = subprocess.run(["octave-cli", "--no-history", "--quiet", "--eval", program],
                             cwd=temp, capture_output=True, text=True, timeout=600)
        if run.returncode or "hard-coded" in run.stdout or "Inaccurate steady-state" in run.stderr + run.stdout:
            raise RuntimeError(run.stdout[-3000:] + run.stderr[-3000:])
        lines = (folder / "trajectory.csv").read_text().splitlines()
        rows = [list(map(float, line.split(","))) for line in lines]
    validate_trajectory(rows, supply, delivery, dt, horizon)
    return {"steps": [
        {"time_s": step * dt,
         "nodes": {
             **{name: {"mass_injection_kg_s": rows[i][step]} for i, name in enumerate(supply)},
             **{name: {"pressure_pa_abs": rows[len(supply)+i][step] * 1e5} for i, name in enumerate(delivery)},
         }} for step in range(0, horizon // dt + 1, interval // dt)
    ]}


if __name__ == "__main__":
    args = cli()
    case, digest = load_case(args.case)
    result = run(case)
    command = f"back/oracles/run.sh morgen {case['id']} --generated-on {args.generated_on}"
    print(json.dumps(output(case, digest, "morgen ode_end / imex1", "1.2 / Octave 7.3.0", args.generated_on, command, result), indent=2, allow_nan=False))
