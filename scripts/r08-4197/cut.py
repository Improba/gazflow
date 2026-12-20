"""Partial GasLib-4197 CDF cut from I. Rebuild the seed and audit J independently."""
from collections import defaultdict, deque
from hashlib import sha256
import json
import math
from pathlib import Path
import re
import sys
import xml.etree.ElementTree as ET

from group import margin, valve
from islands import components, kind, reference_scale, service, verify_islands
from read import CONTINUITY, REG, bar, check, corpus, measure, value, verify_fields
from sectors import audit, digest, encode, parse

CDF = "GasLib-4197-v1-20211129.cdf"
CDF_SHA = "58f1902e70cdc1919a79e9cb784b03b5c8598a6430540b6474e811b800397918"
I = "d679090a2346964640703d7615db87eae9e6f3de1d6414b2a3ad6ed07b4ceefb"
SINK = "sink_517"
CLOSED = ("valve_382", "valve_412")
PORTS = ("controlValve_72", "controlValve_73", "controlValve_74")


def decisions(dat):
    raw = (dat / CDF).read_bytes()
    check(sha256(raw).hexdigest() == CDF_SHA, "CDF fingerprint")
    wanted = {"valve_32": ("dG_54", "1"), "valve_381": ("dG_370", "1"),
              "valve_382": ("dG_371", "0"), "valve_412": ("dG_388", "0")}
    seen = {}
    for group in ET.fromstring(raw):
        for decision in group:
            for entry in decision:
                k = entry.get("id")
                check(k not in PORTS, "unexpected regulator decision")
                if k in wanted:
                    check(k not in seen and len(group) == len(decision) == 1
                          and kind(entry) == "valve", "ambiguous CDF decision")
                    seen[k] = (group.get("id"), entry.get("value"))
    check(seen == wanted, "wrong local CDF decisions")


def sector(nodes, links, closed):
    return next(g for g in components(nodes, links, lambda k, e: k not in closed
                and not service(e) and kind(e) != "compressorStation") if SINK in g)


def reroute(links, area, flow):
    # Replace each old inflow by an oriented walk through a nearby regulator.
    adj = defaultdict(list)
    for k, e in links.items():
        if k not in CLOSED and kind(e) in ("pipe", "valve", "shortPipe"):
            i, j = e.get("from"), e.get("to")
            adj[i].append((j, k, 1))
            adj[j].append((i, k, -1))

    def send(start, end, rate):
        prev = {start: None}
        todo = deque([start])
        while todo and end not in prev:
            u = todo.popleft()
            for v, k, sign in adj[u]:
                if v not in prev:
                    prev[v] = (u, k, sign)
                    todo.append(v)
        check(end in prev, "missing passive detour")
        while end != start:
            end, k, sign = prev[end]
            flow[k] += sign * rate

    for k, port in zip(CLOSED, (PORTS[0], PORTS[2])):
        a, b = links[k].get("from"), links[k].get("to")
        outside, inside, rate = (b, a, -flow[k]) if a in area else (a, b, flow[k])
        check(rate > 0 and flow[port] == 0, "unexpected initial flow")
        send(outside, links[port].get("from"), rate)
        send(links[port].get("to"), inside, rate)
        flow[k], flow[port] = 0.0, rate


def prepare(source, record):
    nodes, links, nominal = source
    head, data, _ = record
    check(head["controls"] == I and head["target_pa"] == 141825 and head["device"] == REG,
          "expected I")
    old, summary = audit(source, record, 5)
    p = data["p"]
    gaps = {k: bar(e, "pressureMax") - p[k] for k, e in nodes.items()}
    check(min(gaps, key=gaps.get) == SINK and all(p[k] >= bar(e, "pressureMin")
          for k, e in nodes.items()), "worst margin changed")
    original, area = (sector(nodes, links, c) for c in ((), CLOSED))
    edges = {k for k, e in links.items() if e.get("from") in area and e.get("to") in area}
    boundary = {k for k, e in links.items() if (e.get("from") in area) != (e.get("to") in area)}
    pipes = {k for k in edges if kind(links[k]) == "pipe"}
    check(len(original) == 886 and len(area) == len(pipes) == 140
          and edges - pipes == {"valve_32"} and boundary == set(CLOSED + PORTS)
          and all(links[k].get("to") in area for k in PORTS), "cut geometry")
    exits = area & nominal.keys()
    check(len(exits) == 33 and all(kind(nodes[k]) == "sink" and nominal[k] >= 0
                                   for k in exits), "local nominations")
    low = max(bar(nodes[k], "pressureMin") for k in area)
    high = min(min(bar(nodes[k], "pressureMax") for k in area),
               min(bar(links[k], "pressureMax") for k in pipes),
               min(bar(links[k], "pressureOutMax") for k in PORTS))
    check(low < high and len(old & area) == 32 and len(old & pipes) == 105, "local bounds")
    warm = {k: data[k].copy() for k in ("p", "internal", "flow")}
    targets = warm["targets"] = head["added_targets_pa"].copy()
    factor = round((low + high) / 2) / max(p[links[k].get("to")] for k in PORTS)
    for k in area:
        warm["p"][k] *= factor
    for k in pipes:
        warm["internal"][k] = [factor * v for v in data["internal"][k]]
    for k in PORTS:
        e = links[k]
        target = targets[k] = warm["p"][e.get("to")]
        check(data["modes"][k]["mode"] == "automatic_closed" and data["flow"][k] == 0
              and min(valve(e, p[e.get("from")], target).values()) > 0, "inlet screen")
    reroute(links, area, warm["flow"])
    # The guess conserves mass, without claiming momentum balance.
    check(measure((head, {**data, **warm}, record[2]), *source)[0]["balance"], "seed mass")
    summary.update(worst_node=SINK, pressure_pa=p[SINK], min_pa=bar(nodes[SINK], "pressureMin"),
                   max_pa=bar(nodes[SINK], "pressureMax"), passive_nodes=len(original),
                   passive_violations=len(original & old),
                   original_common_lower_pa=max(bar(nodes[k], "pressureMin") for k in original),
                   original_common_upper_pa=min(bar(nodes[k], "pressureMax") for k in original),
                   cut_nodes=len(area), cut_pipes=len(pipes), cut_node_violations=len(old & area),
                   cut_pipe_violations=len(old & pipes), common_pa=[low, high],
                   exit_count=len(exits), nominated_normal_m3_h=3600*math.fsum(nominal[k] for k in exits),
                   observed_flow_kg_s={k: data["flow"][k] for k in CLOSED + PORTS},
                   targets_pa={k: targets[k] for k in PORTS},
                   capacity_normal_m3_h={k: 1000*value(links[k], "flowMax", "1000m_cube_per_hour")
                                         for k in PORTS})
    return warm, summary, old, area, edges, pipes


def read_trial(path, parent, warm, case="J"):
    closed = warm.get("closed_elements", list(CLOSED))
    lines = path.read_text().splitlines()
    footer, = [line for line in lines if line.startswith("test result:")]
    check(footer.startswith("test result: ok. 1 passed; 0 failed;"), "libtest")
    begin = end = None
    data = {}
    for line in lines:
        if not line.startswith("R08-"):
            continue
        tag, payload = line.split(" ", 1)
        item = json.loads(payload)
        check(item["case"] == case and end is None, "unexpected or late data")
        if tag == "R08-BEGIN":
            expected = dict(parent, case=case, previous_controls=parent["controls"], controls=item["controls"],
                            added_targets_pa=warm["targets"], closed_elements=closed,
                            seed_sha256=digest(warm), sector_input_sha256=sha256(encode(warm)).hexdigest())
            if case in ("L", "M"):
                expected.update(bypass_110_rejected=True, isolated_pa=3550662.5)
            check(begin is None and item == expected and item["controls"] != parent["controls"]
                  and re.fullmatch("[0-9a-f]{64}", item["controls"]), "changed experiment")
            begin = item
        elif tag == "R08-DATA":
            check(begin and item["field"] in ("p", "flow", "internal", "injection", "modes",
                                             "density", "node_density"), "unexpected data")
            field = data.setdefault(item["field"], {})
            for k, v in item["data"]:
                check(k not in field, "duplicate measurement")
                field[k] = v
        else:
            check(tag == "R08-END" and begin, "invalid trailer")
            end = item
    check(end, "incomplete trial")
    return begin, data, end


def impact(source, previous, data, tol):
    """Report deterioration even when the set of pressure violations shrinks."""
    nodes, links, _ = source

    def margins(fields):
        p = fields["p"]
        return {k: min(p[k] - bar(e, "pressureMin"), bar(e, "pressureMax") - p[k])
                for k, e in nodes.items()}

    def outside(fields):
        return {k for k, m in fields["modes"].items() if m["mode"] == "outside_technical_limits"}

    before, after = margins(previous), margins(data)
    worst = min(after, key=after.get)
    losses = {k: before[k] - v for k, v in after.items() if v < 0 and v < before[k]}
    old, current = outside(previous), outside(data)
    flow_outside, near_zero = {}, {}
    for k, e in links.items():
        q = data["flow"][k]
        upstream = e.get("to" if q < 0 else "from")
        v = q * 3.6 / data["node_density"][upstream]
        slack = margin(e, v)
        if slack < 0:
            row = dict(flow_kg_s=q, margin_normal_m3_h=1000*slack)
            if abs(q) <= tol and margin(e, 0) >= 0:
                near_zero[k] = row
            else:
                flow_outside[k] = row
    return dict(worst_node=worst, worst_margin_change_pa=after[worst] - min(before.values()),
                max_pressure_pa=max(data["p"].values()),
                largest_margin_loss_pa=max(losses.values(), default=0),
                largest_margin_loss_node=max(losses, key=losses.get, default=None),
                outside_technical_limits=sorted(current), entered=sorted(current-old),
                left=sorted(old-current), outside_flow=flow_outside, near_zero_flow=near_zero)


def zero_drag(e):
    if e.get("id") not in ("controlValve_31", "controlValve_35"):
        return False
    check(e.find("{*}pressureSet") is None and all(
          e.find("{*}pressureLoss" + side) is None and
          e.find("{*}dragFactor" + side).get("value") == "0" and
          value(e, "diameter" + side, "mm") > 0 for side in ("In", "Out")), "terminal drag")
    return True


def operating_margins(e, upstream, downstream):
    if not zero_drag(e):
        return valve(e, upstream, downstream)
    drop = upstream - downstream
    return dict(inlet=upstream-bar(e, "pressureInMin"), outlet=bar(e, "pressureOutMax")-downstream,
                drop_lower=drop-bar(e, "pressureDifferentialMin"),
                drop_upper=bar(e, "pressureDifferentialMax")-drop)


def assess(source, previous, trial, old, area, edges, pipes, sectors=(PORTS,), *, split_2274=None):
    inlets = {k for group in sectors for k in group}
    closed = set(trial[0]["closed_elements"])
    head, data, end = trial
    nodes, links, nominal = source
    summary, outside = measure(trial, *source)
    result = dict(controls=head["controls"], effect=False)
    if "refusal" in summary:
        error = summary["refusal"]
        stamp = error["model_stamp"]
        check(stamp["network_sha256"] == head["network"]
              and stamp["boundaries_sha256"] == head["controls"]
              and stamp["solver_options"]["continuity_tolerance"] == CONTINUITY
              and stamp["solver_options"]["relative_tolerance"] == head["relative"],
              "inconsistent refusal")
        return {**result, "refusal": error}

    p, q, rho, modes = (data[k] for k in ("p", "flow", "node_density", "modes"))
    verify_fields(rho, nodes, True)
    check(all(rho[n] == v for n, v in data["density"].items()), "inconsistent exit density")
    check(modes.keys() == previous[1]["modes"].keys() and modes[REG] == end["mode"],
          "mode coverage")
    # An active regulator no longer contracts the two ends of its internal bypass.
    switched = {k for k in inlets if not service(links[k])}
    if switched:
        check(head["case"] == "M" and switched == {"controlValve_3", "controlValve_11"}
              and all(k in head["added_targets_pa"] and
                      links[k].get("internalBypassRequired") == "1" for k in switched),
              "unexpected active bypass change")
    live = {k: e for k, e in links.items() if k not in closed | switched}
    # The all-open reader fixes 39 passive components. Reuse its checks only
    # after proving the cut leaves all candidate islands and the flow scale intact.
    def partition(graph):
        return {frozenset(g) for g in components(nodes, graph, lambda k, e: not service(e))}

    before, after = partition(links), partition(live)
    split = set()
    if split_2274 is not None:
        split = {frozenset(split_2274), frozenset({"innode_3188", "innode_3169"})}
        check(head["case"] in ("L", "M") and split <= after - before
              and frozenset().union(*split) in before and "valve_413" in closed,
              "unverified 2274 split")
    check(len(after) >= 40 and all(g <= area or not g & area for g in after)
          and all(any(nominal.get(k, 0) != 0 for k in g) for g in after - before - split)
          and reference_scale(nodes, links, data["injection"]) ==
              reference_scale(nodes, live, data["injection"]), "unexpected island change")
    islands = verify_islands(nodes, links, nominal, p, q, data["injection"], modes,
                             end["floating_pa"], CONTINUITY, targets=head["added_targets_pa"])
    changed = end["floating_pa"].keys() != previous[2]["floating_pa"].keys()
    tol = summary["tolerance_kg_s"]
    result["impact"] = impact(source, previous[1], data, tol)
    if changed:
        keys = end["floating_pa"].keys() ^ previous[2]["floating_pa"].keys()
        result["impact"]["changed_islands"] = [v for v in islands if v["representative"] in keys]
    rates = {}
    for k in sorted(edges | closed | inlets):
        upstream = links[k].get("to" if q[k] < 0 else "from")
        rates[k] = 3.6 * q[k] / rho[upstream]
    flow_margin = min(margin(links[k], v) for k, v in rates.items())
    exits = area & nominal.keys()
    delivered = {k: -data["injection"][k] / rho[k] for k in exits}
    flow_margin = min(flow_margin, *(margin(nodes[k], 3.6*v) for k, v in delivered.items()))
    service_ok = all(abs(v - nominal[k]) <= CONTINUITY * abs(nominal[k]) for k, v in delivered.items())
    gates, ports = {}, {}
    local_valves = {k for k in edges if kind(links[k]) == "valve"}
    for k in sorted(closed | local_valves | {"valve_381"}):
        e = links[k]
        gap = abs(p[e.get("from")] - p[e.get("to")])
        limit = bar(e, "pressureDifferentialMax") - gap
        ok = limit >= 0 and (q[k] == 0 if k in closed else gap <= 1)
        gates[k] = dict(flow_kg_s=q[k], differential_margin_pa=limit, ok=ok)
    for k, target in head["added_targets_pa"].items():
        e = links[k]
        p1, p2 = p[e.get("from")], p[e.get("to")]
        mode = modes[k]["mode"]
        vm = operating_margins(e, p1, p2)
        active = (mode == {"pressure": "regulating"} and q[k] > tol
                  and abs(p2 - target) <= 1 and vm["drop_lower"] > 0)
        standby = mode == "automatic_closed" and abs(q[k]) <= tol and p2 > target
        ok = (modes[k]["element"] == "regulator" and
              (standby if k == "controlValve_10" else active or (k in inlets and standby)))
        if k != "controlValve_10":
            ok = ok and min(vm.values()) >= 0
        ports[k] = dict(mode=mode, flow_kg_s=q[k], outlet_pa=p2, target_pa=target,
                        valve_margins_pa=vm, active=active, ok=ok)
    missed, new = (area | pipes) & outside, outside - old
    inlet_nodes = {links[k].get("from") for k in inlets}
    ok = (all(summary[k] for k in ("service", "balance", "active", "local"))
          and service_ok and flow_margin >= 0 and all(g["ok"] for g in gates.values())
          and all(v["ok"] for v in ports.values())
          and all(any(ports[k]["active"] for k in group) for group in sectors)
          and not missed and not new and not inlet_nodes & outside)
    if split_2274 is not None:
        result["hydraulic_checks"] = ok
    result.update(effect=ok and not changed, pressure_pa=p[SINK], sink_margin_pa=min(
        p[SINK]-bar(nodes[SINK], "pressureMin"), bar(nodes[SINK], "pressureMax")-p[SINK]),
        cut_service=service_ok, min_flow_margin_thousand_normal_m3_h=flow_margin,
        floating_set_changed=changed, floating_pa=end["floating_pa"], gates=gates,
        ports={k: dict(ports[k], normal_m3_h=1000*rates[k]) for k in sorted(inlets)},
        inlet_pressure_violations=sorted(inlet_nodes & outside),
        failed_controls=sorted(k for k, v in ports.items() if not v["ok"]),
        unresolved_cut=sorted(missed), new_pressure_violations=sorted(new),
        remedied_nodes=len((old-outside) & nodes.keys()),
        remedied_pipes=len((old-outside) & links.keys()),
        **{k: summary[k] for k in ("node_violations", "pipe_violations", "worst_node_pa",
           "worst_pipe_pa", "service", "balance", "worst_nodal_kg_s", "quality_iterations",
           "warning_count", "max_exit_error_normal_m3_h")})
    return result


def main():
    if len(sys.argv) not in (4, 5) or (len(sys.argv) == 5 and sys.argv[4] != "prepare"):
        raise SystemExit("cut.py DAT I_LOG OUT [prepare]")
    dat, baseline, root = map(Path, sys.argv[1:4])
    decisions(dat)
    source, record = corpus(dat), parse(baseline, "S")
    warm, summary, *context = prepare(source, record)
    raw = encode(warm)
    result = dict(I=summary, input_sha256=sha256(raw).hexdigest(), cdf_sha256=CDF_SHA,
                  baseline_sha256=sha256(baseline.read_bytes()).hexdigest(),
                  global_feasibility="unassessed")
    if len(sys.argv) == 5:
        root.mkdir(exist_ok=True)
        with (root / "sector.json").open("xb") as file:
            file.write(raw)
    else:
        check((root / "sector.json").read_bytes() == raw and
              (root / "status").read_text().strip() == "0", "seed or Cargo failure")
        trial = read_trial(root / "sector.log", record[0], warm)
        result["J"] = assess(source, record, trial, *context)
    print(json.dumps(result, indent=2, allow_nan=False))
    return 0 if "J" not in result or result["J"]["effect"] else 2


if __name__ == "__main__":
    sys.exit(main())
