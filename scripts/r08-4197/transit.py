"""Audit the transition from K to a metered transit through the 110/100 pair."""
from collections import defaultdict, deque
from hashlib import sha256
import json
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

from chain import catalog, extend, read_step
from cut import CDF, assess, operating_margins, zero_drag
from islands import candidates, components, kind, service, terminal_losses
from read import bar, check, corpus, measure
from sectors import encode, parse

K = "fb4a0d761f610cb1a56a54f71328cb78c2225b4059ed5ffc0130c4d1cebeb2f7"
K_DATA = "68bee12c7f1c088404ac9e895af5607fd0817ff5389b7cacd2d0696e414df1c1"
HISTORY = ("1059", "114", "100", "1061", "2664", "2106", "1081", "1181", "2368")
GAUGE, CUT, PA = "innode_2274", "valve_413", 3550662.5
SWITCHED = {"controlValve_3", "controlValve_11"}
FIRST, SECOND = "controlValve_110", "controlValve_100"
EXPECTED = {"innode_" + n for n in ("1256", "1492", "2274", "2823", "3139", "3204", "978")}


def inlet(source, dat):
    nodes, links, nominal = source
    g, border, edges = candidates(*source)[GAUGE]
    check(border == {FIRST: "in", SECOND: "out"} and not g & nominal.keys(), "island cut")
    check(service(links[FIRST]) and service(links[SECOND]), "internal bypass")
    path = "shortPipe_317"
    pair = {links[FIRST].get("to"), links[SECOND].get("from")}
    check({links[path].get("from"), links[path].get("to")} == pair, "transit path")
    tree = g - pair
    pipes = edges - {CUT, path}
    check(len(tree) == 7 and len(pipes) == 6 and all(kind(links[k]) == "pipe" and
          {links[k].get("from"), links[k].get("to")} <= tree for k in pipes), "isolated tree")
    check(next(a for a in components(nodes, links, lambda k, e: k != CUT)
               if GAUGE in a) == tree, "unserved component")
    check(next(a for a in components(nodes, links, lambda k, e: k not in (CUT, FIRST, SECOND))
               if links[FIRST].get("to") in a) == pair, "external bypass")
    low = max(bar(nodes[k], "pressureMin") for k in tree)
    high = min(min(bar(nodes[k], "pressureMax") for k in tree),
               min(bar(links[k], "pressureMax") for k in pipes))
    check((low + high)/2 == PA, "isolated reference")
    cdf = ET.parse(dat / CDF).getroot()
    expected = {FIRST: ("dG_43", "1", "bypass"), CUT: ("dG_389", "0", None),
                "valve_421": ("dG_395", "0", None), "valve_422": ("dG_396", "0", None)}
    found = {}
    for group in cdf:
        for option in group:
            for entry in option:
                k = entry.get("id")
                check(k != SECOND, "unexpected decision on 100")
                if k in expected:
                    check(k not in found and len(group) == len(option) == 1, "combined decision")
                    found[k] = (group.get("id"), entry.get("value"), entry.get("mode"))
    check(found == expected, "CDF selection")
    return tree, pipes, pair


def initialize(dat, root):
    source = corpus(dat)
    zones = catalog(dat, source)
    record = parse(root / "innode_2368" / "sector.log", "K")
    head, data, end = record
    check((root / "innode_2368" / "status").read_text().strip() == "0" and head["controls"] == K
          and sha256(encode(data)).hexdigest() == K_DATA
          and head["relative"] == 1e-8 and head["continuity"] == 1e-12
          and head["max_cell_m"] == 2000 and end["floating_pa"].keys() == EXPECTED, "K identity")
    history = [zones["innode_" + n] for n in HISTORY]
    local = [set().union(*(z[i] for z in history)) for i in range(3)]
    groups = [z[3] for z in history]
    _, old = measure(record, *source)
    audit = assess(source, record, record, old, *local, groups)
    check(audit["effect"] and (audit["node_violations"], audit["pipe_violations"]) ==
          (400, 1201), "K baseline")
    tree, pipes, pair = inlet(source, dat)
    return source, record, local, groups, tree, pipes, pair, zones["innode_2716"]


def start_l(source, record, zone, tree, pipes, pair):
    nodes, links, _ = source
    warm, plan, old = extend(source, record, zone)
    # The 110/100 pair shares a zero-loss connection. Respect both service envelopes.
    low = max(bar(links[SECOND], "pressureInMin"),
              warm["targets"][SECOND] + terminal_losses(links[SECOND]),
              max(bar(nodes[k], "pressureMin") for k in pair))
    high = min(bar(links[FIRST], "pressureOutMax"),
               warm["p"][links[FIRST].get("from")] - terminal_losses(links[FIRST]),
               min(bar(nodes[k], "pressureMax") for k in pair))
    check(low < high, "empty admissible interstage interval")
    target = round((low + high)/2)
    warm["case"] = "L"
    warm["closed_elements"] = sorted(warm["closed_elements"] + [CUT])
    warm["new_ports"] = [SECOND, FIRST]
    warm["targets"][FIRST] = float(target)
    plan["targets_pa"][FIRST] = target
    plan["added_closed"].append(CUT)
    plan["isolated_pa"] = PA
    factor = PA / warm["p"][GAUGE]
    for k in tree:
        warm["p"][k] *= factor
    for k in pipes:
        warm["internal"][k] = [factor*v for v in warm["internal"][k]]
    for k in pair:
        warm["p"][k] = float(target)
    q = warm["flow"]
    check(q[CUT] == 0 and q[FIRST] == q["shortPipe_317"] == q[SECOND] > 0, "flow detour")
    return warm, plan, old


def verify(source, parent, trial, old, local, groups, tree, pipes):
    _, data, end = trial
    report = assess(source, parent, trial, old, *local, groups, split_2274=tree)
    report["verified"] = False
    if "refusal" in report:
        return report
    p, q = data["p"], data["flow"]
    # Recompute the same absolute conservation bound, never the observed residual.
    tol = measure(trial, *source)[0]["tolerance_kg_s"]
    idle = max(abs(q[k]) for k in pipes | {CUT})
    stagnant = max(abs(data["injection"][k]) for k in tree)
    through = [q[k] for k in (FIRST, "shortPipe_317", SECOND)]
    refs = end["floating_pa"].keys()
    nodes = source[0]
    below = sorted(k for k, n in nodes.items() if p[k] < bar(n, "pressureMin"))
    outlet = source[1]["controlValve_78"]
    gap = p[outlet.get("to")] - (p[outlet.get("from")] - terminal_losses(outlet))
    report.update(pressure_below_minimum=below, isolated_reference_pa=p[GAUGE],
                  reference_3133_pa=p["innode_3133"], closure_gap_78_pa=gap,
                  mode_78=data["modes"]["controlValve_78"]["mode"],
                  isolated_peak_kg_s=idle, isolated_injection_kg_s=stagnant, through_kg_s=through,
                  reference_ids_preserved=refs | {GAUGE} == EXPECTED,
                  pressure_sink_924_pa=p["sink_924"], pressure_sink_1009_pa=p["sink_1009"],
                  pressure_sink_892_pa=p["sink_892"])
    report["verified"] = (
        report["hydraulic_checks"] and refs == EXPECTED - {GAUGE}
        and abs(p[GAUGE] - PA) <= 1 and idle <= tol and stagnant <= tol
        and min(through) > tol and max(through) - min(through) <= tol
        and all(report["ports"][k]["active"] for k in (FIRST, SECOND))
        and all(report["ports"][k]["active"] for k in SWITCHED & report["ports"].keys())
        and not report["impact"]["entered"]
        and not set(report["impact"]["outside_flow"]) - {"controlValve_" + n for n in ("1", "3", "8", "12")}
        and not below)
    return report


def split_detours(links, flow, closed, added, ports, collective=False):
    # A reverse step may only reduce an existing service or station flow to zero.
    adj = defaultdict(list)
    switched = SWITCHED & set(ports)
    stations = {"compressorStation_11", "compressorStation_12"} if collective else set()
    for k in stations:
        check(links[k].get("internalBypassRequired") == "1" and flow[k] > 0, "station seed")
    for k, e in links.items():
        if k in closed or not (kind(e) in ("pipe", "shortPipe", "valve", "resistor")
                               or (service(e) and (flow[k] > 1e-10 or k in ports)) or k in stations or k in switched):
            continue
        a, b = e.get("from"), e.get("to")
        adj[a].append((b, k, 1))
        adj[b].append((a, k, -1))
    paths = {}

    def send(a, needed, key):
        prev, todo = {a: None}, deque([a])
        while todo:
            b = todo.popleft()
            if needed(b) > 0:
                break
            for v, k, sign in adj[b]:
                directed = k in stations or k in switched or service(links[k])
                if v in prev or (directed and sign < 0 and flow[k] <= 0):
                    continue
                prev[v] = (b, k, sign)
                todo.append(v)
        else:
            raise ValueError(f"no residual path for {key}")
        sent, v, path = needed(b), b, []
        while v != a:
            v, k, sign = prev[v]
            path.append((k, sign))
            if (k in stations or k in switched or service(links[k])) and sign < 0:
                sent = min(sent, flow[k])
        check(sent > 0, "detour stalled")
        for k, sign in path:
            flow[k] += sign * sent
        paths.setdefault(key, []).append((sent, path[::-1]))
        return b, sent

    demand = defaultdict(float)
    for key in sorted(added | switched):
        a, b = links[key].get("from"), links[key].get("to")
        if flow[key] < 0:
            a, b = b, a
        left, flow[key] = abs(flow[key]), 0.
        if collective:
            demand[a] += left
            demand[b] -= left
        else:
            paths[key] = []
            while left > 0:
                _, sent = send(a, lambda v: left if v == b else 0., key)
                left -= sent
    # A group of closures can disconnect two former ends of one closed valve.
    # Route nodal deficits together, then verify every mass balance independently.
    for a in sorted(demand):
        while demand[a] > 1e-12:
            def needed(v):
                deficit = -demand.get(v, 0)
                return min(demand[a], deficit) if deficit > 1e-12 else 0.
            b, sent = send(a, needed, a)
            demand[a] -= sent
            demand[b] += sent
    return paths


def required_active(cdf):
    return {entry.get("id") for group in cdf if len(group) == 1
            for option in group if len(option) == 1 for entry in option
            if kind(entry) == "controlValve" and entry.get("value") == "1"
            and entry.get("mode") == "active" and entry.get("flowDirection") is None}


def fixed_closures(cdf, links):
    return {v.get("id") for group in cdf if len(group) == 1 for d in group for v in d
              if kind(v) == "valve" and v.get("value") == "0" and v.get("id") in links}


def bundle(dat, source, names, retain_idle=False, attach_trees=False, switch=False):
    nodes, links, nominal = source
    cdf = ET.parse(dat / CDF).getroot()
    closed = fixed_closures(cdf, links)
    regulated = {v.get("id") for group in cdf for d in group for v in d if kind(v) == "controlValve"}
    regulated -= required_active(cdf)
    if retain_idle:
        # Keep a terminal, unserved tree connected rather than invent its gas inventory.
        keep = set()
        partition = list(components(nodes, links, lambda k, e: k not in closed))
        served = set().union(*(g for g in partition if g & nominal.keys()))
        for g in partition:
            if g & nominal.keys() or GAUGE in g:
                continue
            cut = {k for k in closed if (links[k].get("from") in g) != (links[k].get("to") in g)}
            if len(cut) == 1:
                keep.update(cut)
            elif attach_trees:
                direct = [k for k in cut if links[k].get("to") in served or links[k].get("from") in served]
                inside = [e for e in links.values() if e.get("from") in g and e.get("to") in g]
                if direct and len(inside) == len(g) - 1 and all(kind(e) == "pipe" for e in inside):
                    keep.add(min(direct))
        closed -= keep
    switched = SWITCHED if switch else set()
    groups = list(components(nodes, links, lambda k, e: k not in closed and k not in switched and
                  not service(e) and kind(e) != "compressorStation"))
    zones = []
    for name in names:
        g = next(zone for zone in groups if "innode_" + name in zone)
        inside, ports, cuts = set(), set(), set()
        for k, e in links.items():
            a, b = e.get("from") in g, e.get("to") in g
            if a and b:
                inside.add(k)
            if (a or b) and k in closed:
                cuts.add(k)
            elif b and not a:
                ports.add(k)
        pipes = {k for k in inside if kind(links[k]) == "pipe"}
        check(not any(kind(nodes[n]) == "source" for n in g) and
              all(kind(links[k]) in ("pipe", "valve", "shortPipe") for k in inside),
              "unsupported source or internal element")
        check(ports and not ports & regulated and all((service(links[k]) or k in switched) and
              (zero_drag(links[k]) or all(links[k].find("{*}pressureLoss" + side) is not None
                  and bar(links[k], "pressureLoss" + side) == 75000 for side in ("In", "Out")))
              for k in ports), "unsupported port")
        low = max(bar(nodes[k], "pressureMin") for k in g)
        high = min([bar(nodes[k], "pressureMax") for k in g]
                   + [bar(links[k], "pressureMax") for k in pipes]
                   + [bar(links[k], "pressureOutMax") for k in ports])
        check(low < high, "no common level")
        zones.append((g, inside, pipes, sorted(ports), cuts, round((low+high)/2)))
    return zones


def grouped(source, record, zones, collective=False):
    _, links, _ = source
    head, data, end = record
    _, old = measure(record, *source)
    closed = set(head["closed_elements"]).union(*(z[4] for z in zones))
    added = closed - set(head["closed_elements"])
    ports = sorted(k for z in zones for k in z[3])
    check(len(set(ports)) == len(ports) and not set(ports) & head["added_targets_pa"].keys(),
          "duplicated control")
    warm = {k: data[k].copy() for k in ("p", "flow", "internal")}
    warm.update(previous_controls=head["controls"], previous_closed=head["closed_elements"],
                closed_elements=sorted(closed), new_ports=ports, case="M",
                targets=head["added_targets_pa"].copy())
    for group, _, pipes, inlets, cuts, midpoint in zones:
        factor = midpoint / max(data["p"][links[k].get("to")] for k in inlets)
        for k in group:
            warm["p"][k] *= factor
        for k in pipes:
            warm["internal"][k] = [factor*v for v in data["internal"][k]]
        for k in inlets:
            warm["targets"][k] = warm["p"][links[k].get("to")]
    for k in ports:
        e = links[k]
        check(min(operating_margins(e, warm["p"][e.get("from")], warm["targets"][k]).values()) > 0,
              f"inlet screen {k}")
    paths = split_detours(links, warm["flow"], closed, added, ports, collective)
    check(measure((head, {**data, **warm}, end), *source)[0]["balance"], "mass after detours")
    group, pipes = (set().union(*(z[i] for z in zones)) for i in (0, 2))
    plan = dict(nodes=len(group), pipes=len(pipes), node_violations=len(old & group),
                pipe_violations=len(old & pipes), added_closed=sorted(added), detours=paths,
                targets_pa={k: warm["targets"][k] for k in ports})
    return warm, plan, old


ORDER = ("1063", "1067", "1068", "146", "1077", "1137", "1138", "1812")
BATCH = {"M": ORDER[:1], "M4": ORDER[:4], "M5": ORDER[:5], "M5b": ORDER[:5],
         "M5r": ORDER[:5], "M6r": ORDER[:6], "M7r": ORDER[:7], "M8r": ORDER,
         "M7t": ORDER[:7], "M8t": ORDER}
BATCH.update(M8c=(*BATCH["M7t"], "1255"), M10c=(*BATCH["M7t"], "190", "1255", "689"),
             M11c=(*BATCH["M8t"], "190", "1255", "689"))
BATCH.update(N9=(*BATCH["M7t"], "1062", "1185"), N10=(*BATCH["M8c"], "1062", "1185"),
             N12=(*BATCH["M10c"], "1062", "1185"), N13=(*BATCH["M11c"], "1062", "1185"))


def restart(dat, source, record, case):
    switch = case.startswith("N")
    collective = case.endswith("c") or switch
    attach = case.endswith("t") or collective
    reseed = case.endswith("r") or attach
    zones = bundle(dat, source, BATCH[case], case.endswith("b") or reseed, attach, switch)
    warm, plan, old = grouped(source, record, zones, collective)
    selected = set().union(*(z[1] for z in zones))
    fixed = fixed_closures(ET.parse(dat / CDF).getroot(), source[1])
    plan["deferred_internal_closures"] = sorted((selected & fixed) - set(warm["closed_elements"]))
    if switch:
        check(SWITCHED <= set(warm["new_ports"]) and all(warm["flow"][k] > 0 for k in SWITCHED),
              "switched regulator seed")
        plan["bypass_to_service"] = sorted(SWITCHED)
    if reseed:
        # This is an initial guess only. No added pressure constraint or changed discharge.
        nodes, _, nominal = source
        g, border, edges = candidates(*source)["innode_3133"]
        check(g == {"innode_3133", "innode_4"} and edges == {"resistor_27"}
              and not g & nominal.keys()
              and border == {"controlValve_40": "out", "controlValve_78": "out"}
              and all(record[1]["flow"][k] == 0 for k in edges | border.keys()), "3133 boundary")
        upper = min(bar(nodes[n], "pressureMax") for n in g)
        for k in g:
            warm["p"][k] = upper
        plan["initial_3133_pa"] = upper
    return warm, plan, old, zones


def main():
    args = sys.argv[1:]
    write = bool(args and args[-1] == "prepare")
    if write:
        args.pop()
    cases = ("L", *BATCH)
    if len(args) != 4 or args[-1] not in cases:
        raise SystemExit("transit.py DAT ROOT_K OUT " + "|".join(cases) + " [prepare]")
    dat, root, target = map(Path, args[:3])
    source, record, local, groups, tree, pipes, pair, zone = initialize(dat, root)
    result = dict(cdf_complete=False, global_feasibility="unassessed")
    for case in ("L", args[-1]):
        if case == "L":
            warm, plan, old = start_l(source, record, zone, tree, pipes, pair)
            local[0].update(tree | pair)
            local[1].update(pipes | {CUT, "shortPipe_317"})
            local[2].update(pipes)
            groups.append([FIRST])
            zones = [zone]
        else:
            warm, plan, old, zones = restart(dat, source, record, case)
            plan["sectors"] = list(BATCH[case])
            active = required_active(ET.parse(dat / CDF).getroot()) & set(warm["new_ports"])
            plan["required_active"] = sorted(active)
            groups.extend([k] for k in sorted(active))
        for z in zones:
            for i in range(3):
                local[i].update(z[i])
            groups.append(z[3])
        folder = target / case
        raw = encode(warm)
        key = "detour_edges" if case == "L" else "detour_paths"
        if case.endswith("c") or case.startswith("N"):
            key = "paths_by_initial_node"
        plan[key] = {k: len(v) for k, v in plan.pop("detours").items()}
        result[case] = dict(plan=plan, input_sha256=sha256(raw).hexdigest())
        if case == args[-1] and write:
            folder.mkdir(parents=True)
            (folder / "sector.json").write_bytes(raw)
            break
        trial = read_step(folder, record, warm, warm["case"])
        report = verify(source, record, trial, old, local, groups, tree, pipes)
        result[case]["result"] = report
        if not report["verified"] or case == args[-1]:
            break
        record = trial
    print(json.dumps(result, indent=2, allow_nan=False))
    return 0 if args[-1] in result and (write or result[args[-1]]["result"]["verified"]) else 2


if __name__ == "__main__":
    sys.exit(main())
