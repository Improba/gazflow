#!/usr/bin/env python3
"""Independent XML, mass, equipment and trajectory checks on the active C12 day."""
import argparse
import copy
import hashlib
import json
import math
from pathlib import Path
import runpy
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
base = SimpleNamespace(**runpy.run_path(str(HERE.parent / "c12-582" / "audit.py")))
require, near, number, limit = base.require, base.near, base.number, base.limit
STATION, ANCHOR, PA, MASS = base.STATION, base.ANCHOR, base.PA, base.MASS
SHA = "99689b3e6a4432773c1e8bba62822629ca3cc74f29a50a4b33780e2a8e8a71ee"
protocol = (HERE / "protocol.json").read_bytes()
require(hashlib.sha256(protocol).hexdigest() == SHA, "day protocol SHA")
SPEC = json.loads(protocol)
L = SPEC["limits"]
DT = SPEC["step_s"]
HORIZON = SPEC["horizon_s"]
HOURS = SPEC["redistribute"]["hours"]
# Calculated before the simulations from the ordered C12 controls and the six explicit knots.
SCHEDULES = {
    "hold": "1d59ecb298853ae579b16695336e98b59013b11d1a7c63f2447189348b1b9ffd",
    "redistribute": "a1763a54222f8e6573404444bedd4ad2aed4aa6f9640e3fee9287445a504badb",
}


def delta(t):
    """Extra withdrawal at 122. The opposite shift at 109 preserves total service."""
    require(0 <= t <= HORIZON, "out of range")
    h = t / 3600.
    if h <= 3:
        return h / 3
    if h <= 9:
        return (6 - h) / 3
    return min(h - 12, 0) / 3


def require_coverage(times):
    require(times == list(range(DT, HORIZON + 1, DT)), "missing, shifted or duplicated step")


def critical_nomination(records):
    """Independently guard the summary even if the XML checker later changes."""
    for row in records:
        margin = row["margin_pa"]
        require(math.isfinite(margin) and margin >= -L["pressure_pa"],
                f"nominated pressure {row['node']} at {row['t']} s, margin {margin} Pa")
    return min(records, key=lambda r: r["margin_pa"])


def check_totals(supply, delivered, fuel, change, target):
    near(supply - delivered - fuel, change, L["independent_day_balance_kg"], "external mass")
    near(delivered, target, L["daily_delivery_error_kg"], "daily delivery")
    near(change, 0, L["terminal_inventory_delta_kg"], "inventory drift")


def schedule_check(header, steady):
    stamp = steady["stamp"]
    require(stamp == header["steady_stamp"] and stamp["network_sha256"] == SPEC["network_sha256"]
            and stamp["boundaries_sha256"] == SPEC["steady_controls_sha256"], "steady stamp")
    expected = copy.deepcopy(stamp)
    expected["solver_options"]["step_control"]["adaptive"] = False
    expected["boundaries_sha256"] = SCHEDULES[header["trial"]]
    require(expected == header["stamp"], "changed model or solver")
    active = steady["verified"]["state"]["mass_flow_kg_s"]
    command = copy.deepcopy(steady["controls"])
    command["closed_elements"] = [k for k in command["closed_elements"] if k in active]
    for group in ["stations", "regulation"]:
        command[group] = {k: v for k, v in command[group].items() if k in active}
    require(command["mass_injection_kg_s"].pop("sink_21") == 0, "inactive sink")
    schedule = header["schedule"]
    require(schedule.keys() == {"knots"} and len(schedule["knots"]) == len(HOURS), "knots")
    for h, knot in zip(HOURS, schedule["knots"]):
        expected = copy.deepcopy(command)
        if header["trial"] == "redistribute":
            expected["mass_injection_kg_s"]["sink_122"] -= delta(h*3600)
            expected["mass_injection_kg_s"]["sink_109"] += delta(h*3600)
        require(knot == {"time_s": h*3600, "transition": "linear" if h else "hold",
                         "conditions": expected}, f"modified commands at h={h}")


def station_check(station, machine_xml):
    machine, = station["machines"]
    drive, = station["drives"]
    require(station["mode"] == "compression" and not station["violated_limits"]
            and station["configuration_id"] == "config_2" and machine["machine_id"] == "compressor_1"
            and station["active_equation"] == "setpoint"
            and station["setpoint"] == {"quantity": "inlet_mass_flow_kg_s", "value": 64.0}
            and machine["head_j_kg"] > 0 and drive["input_power_w"] > 0
            and 0 < drive["shaft_power_w"] <= drive["maximum_shaft_power_w"], "machine")
    fuel = station["fuel_kg_s"]
    require(fuel > 0 and drive["drive_id"] == machine_xml.get("drive")
            and number(machine_xml, "speedMin") <= 60*machine["speed_per_s"] <= number(machine_xml, "speedMax"),
            "speed or fuel")
    near(station["m_in_kg_s"], 64, MASS, "inlet")
    base.balance(station["m_in_kg_s"], station["m_out_kg_s"], fuel)
    near(drive["fuel_kg_s"], fuel, MASS, "drive fuel")
    near(machine["mass_flow_kg_s"], station["m_out_kg_s"], MASS, "machine flow")
    near(drive["input_power_w"]/drive["net_calorific_value_j_kg"], fuel, MASS, "energy balance")
    return fuel, drive["shaft_power_w"], drive["input_power_w"]


def inventory(pipes, volumes, p, q, arcs, initial=False):
    require(len(pipes) == 278 and pipes.keys() == volumes.keys(), "pipe coverage")
    stocks = {}
    for key, volume in volumes.items():
        edge = arcs[key]
        first, last = pipes[key]
        for end, port in [(first, "from"), (last, "to")]:
            near(end["pressure_pa_abs"], p[edge.get(port)], PA, key)
            require(math.isfinite(end["density_kg_m3"]) and end["density_kg_m3"] > 0, key)
            base.XML["check_flow"](edge, end["mass_flow_kg_s"])
        near(first["mass_flow_kg_s"], q[key], MASS, key)
        if initial:
            near(last["mass_flow_kg_s"], q[key], MASS, key)
        stocks[key] = volume * (first["density_kg_m3"] + last["density_kg_m3"]) / 2
    return stocks


class Day:
    def __init__(self, header, steady, xml):
        self.nodes, self.arcs, scenario, self.settings, commands, self.machine = xml
        self.closed = base.check_controls(steady, self.settings, commands)
        self.controls = steady["controls"]
        self.state = steady["verified"]["state"]
        self.trial = header["trial"]
        self.p0 = self.state["pressure_pa_abs"]
        self.q0 = self.state["mass_flow_kg_s"]
        self.idle = {k for group in steady["verified"]["idle"] for k in group}
        self.boundaries = {n.get("id"): n for n in scenario.findall("{*}node")}
        self.volumes = {k: math.pi * (number(e, "diameter")/2000)**2 * number(e, "length") * 1000
                        for k, e in self.arcs.items() if e.tag.endswith("}pipe")}
        schedule_check(header, steady)
        require(header["verification"]["scaled_residual"] <= header["stamp"]["solver_options"]["relative_tolerance"]
                and header["verification"]["relative_mass_imbalance"]
                <= header["stamp"]["solver_options"]["continuity_tolerance"], "stationary replay")
        fuel, _, _ = station_check(header["station"], self.machine)
        near(fuel, self.state["station"]["fuel_kg_s"], MASS, "initial fuel")
        self.initial = inventory(header["pipes"], self.volumes, self.p0, self.q0, self.arcs, True)
        self.margins = []
        for k, n in self.boundaries.items():
            for bound in n.findall("{*}pressure") + n.findall("{*}contractPressureMax"):
                limit_pa = float(bound.get("value")) * 1e5 + (101325.0 if bound.get("unit") == "barg" else 0)
                self.margins.append((k, limit_pa, 1 if bound.get("bound") == "lower" else -1))

    def observe(self, sample, previous):
        t = sample["time_s"]
        require(sample["detailed"] is True and sample["integrator"] == SPEC["integrator"], "method")
        p, q, injection = sample["p"], sample["q"], sample["injections"]
        require(p.keys() == self.p0.keys() == injection.keys() and q.keys() == self.q0.keys(), "coverage")
        p = {**p, **dict.fromkeys(self.idle, 5e6)}
        near(p[ANCHOR], 8390000., PA, "anchor")
        offset = delta(t) if self.trial == "redistribute" else 0
        residual = {}
        for key, node in self.nodes.items():
            rate = injection.get(key, 0.)
            residual[key] = -rate
            limit(p[key], number(node, "pressureMin") * 1e5, number(node, "pressureMax") * 1e5, key)
            expected = 0.
            if key in self.boundaries:
                expected = base.XML["signed_nomination"](self.boundaries[key], p[key])
                expected += {"sink_122": -offset, "sink_109": offset}.get(key, 0.)
                base.XML["check_flow"](node, rate if node.tag.endswith("source") else -rate)
            if key != ANCHOR:
                near(rate, expected, MASS, "delivery " + key)
        station = sample["station"]
        fuel, shaft, power = station_check(station, self.machine)
        stocks = inventory(sample["pipes"], self.volumes, p, q, self.arcs)
        stock = math.fsum(stocks.values())
        near(stock, sample["linepack_kg"], L["independent_day_balance_kg"], "reported stock")
        cell_error = 0.
        for key, edge in self.arcs.items():
            a, b = edge.get("from"), edge.get("to")
            kind = edge.tag.split("}")[-1]
            flow = outlet = q.get(key, 0.)
            base.XML["check_flow"](edge, flow)
            if key in self.closed:
                require(flow == 0., f"closed {key}")
            if key in self.settings and (direction := self.settings[key].get("flowDirection")):
                require((flow if direction == "0" else -flow) >= -MASS, f"direction {key}")
            if kind == "valve":
                require(abs(p[a]-p[b]) <= number(edge, "pressureDifferentialMax") * 1e5 + PA, key)
            if kind == "shortPipe" or (kind == "valve" and key not in self.closed):
                near(p[a], p[b], PA, key)
            if kind == "pipe":
                limit(max(p[a], p[b]), 0, number(edge, "pressureMax") * 1e5, key)
                outlet = sample["pipes"][key][-1]["mass_flow_kg_s"]
                cell_error = max(cell_error, abs(flow - outlet - (stocks[key]-previous[key])/DT))
            elif key == STATION:
                limit(p[a], number(edge, "pressureInMin") * 1e5, math.inf, key)
                limit(p[b], 0, number(edge, "pressureOutMax") * 1e5, key)
                require(p[b] > p[a], "pressure gain")
                near(flow, station["m_in_kg_s"], MASS, key)
                outlet = station["m_out_kg_s"]
            elif kind in ("controlValve", "compressorStation"):
                base.XML["check_device"](edge, self.controls, flow, p[a], p[b])
            residual[a] += flow
            residual[b] -= outlet
        node_error = max(map(abs, residual.values()))
        require(node_error <= MASS and cell_error <= MASS, "node or cell balance")
        dp = max(abs(p[k]-p0) for k, p0 in self.p0.items())
        dq = max(max(abs(q[k]-q0) for k, q0 in self.q0.items()),
                 max(abs(sample["pipes"][k][-1]["mass_flow_kg_s"]-self.q0[k]) for k in stocks))
        if self.trial == "hold":
            require(dp <= L["hold_drift_pa"] and dq <= L["hold_drift_kg_s"], f"drift {dp}, {dq}")
        net = DT * (math.fsum(injection.values()) - fuel)
        near(net, sample["net_kg"], L["independent_day_balance_kg"], "step inflow")
        near(stock - math.fsum(previous.values()), net + sample["step_error_kg"],
             L["independent_day_balance_kg"], "step inventory")
        margin, critical = min(((p[k]-level)*direction, k) for k, level, direction in self.margins)
        rates = [injection.get(k, 0.) for k in self.boundaries]
        return stocks, dict(t=t, stock_kg=stock, fuel_kg_s=fuel, shaft_w=shaft, power_w=power,
            served_kg_s=-math.fsum(q for q in rates if q < 0), supply_kg_s=math.fsum(q for q in rates if q > 0),
            margin_pa=margin, node=critical, suction_pa=p["innode_401"], discharge_pa=p["innode_402"],
            sink_122_pa=p["sink_122"], sink_109_pa=p["sink_109"], node_error_kg_s=node_error,
            cell_error_kg_s=cell_error, max_delta_pa=dp, max_delta_kg_s=dq,
            step_error_kg=sample["step_error_kg"], cumulative_error_kg=sample["cumulative_error_kg"])


def counterexamples(day, sample):
    tests = [
        ("hidden fuel", ("station", "fuel_kg_s"), 0.),
        ("drive speed", ("station", "machines", 0, "speed_per_s"), 0.),
        ("pressure", ("p", "sink_122"), 1e5),
        ("delivery", ("injections", "sink_109"), 0.),
        ("pipe outlet", ("pipes", "pipe_256", 1, "mass_flow_kg_s"), 0.),
        ("density", ("pipes", "pipe_256", 0, "density_kg_m3"), 1.),
        ("reported inventory", ("linepack_kg",), 0.),
    ]
    for label, path, value in tests:
        altered = copy.deepcopy(sample)
        row = altered
        for key in path[:-1]:
            row = row[key]
        row[path[-1]] = value
        try:
            day.observe(altered, day.initial)
        except ValueError:
            continue
        raise AssertionError(f"false positive on {label}")
    return [label for label, _, _ in tests]


def initial_ok(equilibrium, solver):
    report = equilibrium["report"]
    tol = solver["relative_tolerance"]
    return (equilibrium["is_equilibrium"] is True and report["scaled_residual"] <= tol
            and report["relative_mass_imbalance"] <= solver["continuity_tolerance"]
            and equilibrium["max_relative_pressure_mismatch"] <= tol
            and equilibrium["max_relative_density_mismatch"] <= tol)


def audit(path, reference, data, trial):
    xml = base.read_xml(data)
    proof = reference.read_bytes()
    steady = json.loads(proof.splitlines()[1])
    require(steady["name"] == "published_demand" and steady["status"] == "replayed"
            and steady["protocol_sha256"] == SPEC["steady_protocol_sha256"] == base.SHA, "steady point")
    require(base.audit(reference, data)["replays"][1]["status"] == "verified", "stationary checks")
    digest = hashlib.sha256()
    samples = hashlib.sha256()
    records = []
    end = None
    warnings = set()
    with path.open("rb") as stream:
        first = stream.readline()
        digest.update(first)
        header = json.loads(first)
        require(header["event"] == "initial" and header["trial"] == trial and header["protocol_sha256"] == SHA
                and header["steady_transcript_sha256"] == hashlib.sha256(proof).hexdigest(), "input proof")
        day = Day(header, steady, xml)
        previous = day.initial
        withdrawals = {n: [] for n in day.boundaries if day.nodes[n].tag.endswith("sink")}
        for raw in stream:
            digest.update(raw)
            sample = json.loads(raw)
            require(end is None, "trailing record")
            if sample["event"] != "sample":
                end = sample
                continue
            samples.update(raw)
            t = sample["time_s"]
            require(t == DT*(len(records)+1), f"unexpected step {t}")
            try:
                previous, metrics = day.observe(sample, previous)
            except ValueError as exc:
                raise ValueError(f"{t} s, {exc}") from exc
            if not records:
                rejected = counterexamples(day, sample)
            old_error = records[-1]["cumulative_error_kg"] if records else 0.
            near(old_error + metrics["step_error_kg"], metrics["cumulative_error_kg"],
                 L["absolute_cumulative_solver_balance_kg"], "cumulative accounting")
            for n, taken in withdrawals.items():
                taken.append(-DT*sample["injections"].get(n, 0.))
            warnings.update(sample["warnings"])
            records.append(metrics)
    if end and end["event"] == "interrupted":
        raise ValueError(f"interrupted after {len(records)} steps, {end['error']}")
    require_coverage([r["t"] for r in records])
    require(end and end["event"] == "complete" and end["steps"] == end["stages"] == SPEC["steps"]
            and end["rejected"] == 0 and len(end["reductions"]) <= L["max_step_reductions"], "termination")

    def integrate(key):
        return DT*math.fsum(r[key] for r in records)

    def peak(key):
        high = max(records, key=lambda r: abs(r[key]))
        return {"absolute": abs(high[key]), "t_s": high["t"]}

    def extremes(key):
        low, high = (op(records, key=lambda r: r[key]) for op in [min, max])
        return {"min": low[key], "min_t_s": low["t"], "max": high[key], "max_t_s": high["t"]}

    initial = math.fsum(day.initial.values())
    change = records[-1]["stock_kg"] - initial
    supply, delivery, fuel = map(integrate, ["supply_kg_s", "served_kg_s", "fuel_kg_s"])
    targets = {k: -HORIZON * day.controls["mass_injection_kg_s"][k] for k in withdrawals}
    target = math.fsum(targets.values())
    error = max(abs(math.fsum(taken)-targets[k]) for k, taken in withdrawals.items())
    critical = critical_nomination(records)
    reasons = []
    if not initial_ok(end["initial_equilibrium"], header["stamp"]["solver_options"]):
        reasons.append("initial equilibrium")
    if abs(records[-1]["cumulative_error_kg"]) > L["absolute_cumulative_solver_balance_kg"]:
        reasons.append("solver cumulative mass")
    if error > L["daily_delivery_error_kg"]:
        reasons.append("daily delivery per sink")
    try:
        check_totals(supply, delivery, fuel, change, target)
    except ValueError as exc:
        reasons.append(str(exc))
    return dict(trial=trial, accepted=not reasons, failures=reasons, protocol_sha256=SHA,
        journal_sha256=digest.hexdigest(), samples_sha256=samples.hexdigest(),
        source_sha256=header["steady_transcript_sha256"], stamp=header["stamp"],
        initial_equilibrium=end["initial_equilibrium"], steps=len(records),
        full_hours=sum(r["t"] % 3600 == 0 for r in records), reductions=end["reductions"],
        stationary_kg=day.state["stock_kg"], initial_kg=initial, final_kg=records[-1]["stock_kg"],
        change_kg=change, supply_kg=supply, delivery_kg=delivery, target_kg=target,
        max_delivery_error_per_sink_kg=error, fuel_kg=fuel, shaft_mwh=integrate("shaft_w")/3.6e9,
        drive_input_mwh=integrate("power_w")/3.6e9, balance_kg=supply-delivery-fuel-change,
        solver_balance_kg=records[-1]["cumulative_error_kg"],
        min_nomination_margin_pa=critical["margin_pa"], node=critical["node"], t_s=critical["t"],
        peaks={k: peak(k) for k in ("node_error_kg_s", "cell_error_kg_s", "max_delta_pa",
                                    "max_delta_kg_s", "step_error_kg", "cumulative_error_kg")},
        extrema={k: extremes(k) for k in ("stock_kg", "sink_109_pa", "sink_122_pa", "suction_pa",
                                         "discharge_pa", "shaft_w", "fuel_kg_s")},
        rejected_mutations=rejected, warnings=sorted(warnings), runtime_s=end["runtime_s"],
        startup_s=header["elapsed_s"], peak_kib=end["peak_kib"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("journal", type=Path)
    parser.add_argument("stationary", type=Path)
    parser.add_argument("data", type=Path)
    parser.add_argument("--hold", type=Path, help="verify this hold first, then audit the modulation")
    args = parser.parse_args()
    trial = "redistribute" if args.hold else "hold"
    try:
        if args.hold:
            control = audit(args.hold, args.stationary, args.data, "hold")
            require(control["accepted"], "unqualified hold")
        verdict = audit(args.journal, args.stationary, args.data, trial)
        if args.hold:
            require(control["initial_kg"] == verdict["initial_kg"], "different initial inventories")
            verdict["hold_sha256"] = control["journal_sha256"]
    except (ValueError, KeyError, TypeError, IndexError, ZeroDivisionError, OSError) as exc:
        verdict = dict(accepted=False, protocol_sha256=SHA, trial=trial, failures=[str(exc)])
    print(json.dumps(verdict, ensure_ascii=False, indent=2, allow_nan=False))
    raise SystemExit(0 if verdict["accepted"] else 1)
