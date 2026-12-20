"""Screen terminal CDF sectors and replay cumulative cut trials accepted from J."""
from collections import defaultdict, deque
import json
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

from cut import CDF, PORTS, assess, decisions, prepare, read_trial
from group import valve
from islands import components, kind, service
from read import bar, check, corpus, measure
from sectors import encode, parse


def catalog(dat, source):
    decisions(dat)
    nodes, links, nominal = source
    cdf = ET.parse(dat / CDF).getroot()
    closed = {v.get("id") for group in cdf if len(group) == 1 for d in group for v in d
              if kind(v) == "valve" and v.get("value") == "0" and v.get("id") in links}
    regulated = {v.get("id") for group in cdf for d in group for v in d if kind(v) == "controlValve"}
    zones = {}
    groups = list(components(nodes, links, lambda k, e: k not in closed and not service(e)
                             and kind(e) != "compressorStation"))
    owner = {node: min(g) for g in groups for node in g}
    inside, border = defaultdict(set), defaultdict(set)
    for k, e in links.items():
        a, b = owner[e.get("from")], owner[e.get("to")]
        if a == b:
            inside[a].add(k)
        else:
            border[a].add(k)
            border[b].add(k)
    for g in groups:
        name = min(g)
        ports = border[name] - closed
        if not ports or ports & regulated or not any(nominal.get(k, 0) > 0 for k in g):
            continue
        if any(kind(nodes[k]) == "source" or nominal.get(k, 0) < 0 for k in g):
            continue
        if not all(service(links[k]) and links[k].get("to") in g for k in ports):
            continue
        # The bench applies only fixed terminal losses of 0.75 bar on both sides.
        if not all(links[k].find("{*}pressureLoss" + side) is not None
                   and bar(links[k], "pressureLoss" + side) == 75000
                   for k in ports for side in ("In", "Out")):
            continue
        if not all(kind(links[k]) in ("pipe", "valve", "shortPipe") for k in inside[name]):
            continue
        pipes = {k for k in inside[name] if kind(links[k]) == "pipe"}
        low = max(bar(nodes[k], "pressureMin") for k in g)
        high = min([bar(nodes[k], "pressureMax") for k in g]
                   + [bar(links[k], "pressureMax") for k in pipes]
                   + [bar(links[k], "pressureOutMax") for k in ports])
        if low < high:
            closures = closed & (inside[name] | border[name])
            zones[name] = (g, inside[name], pipes, sorted(ports), closures, round((low+high)/2))
    return zones


def detours(links, flow, closed, added):
    # Replace each oriented flow by the shortest eligible directed walk.
    # An existing positive regulator transfer may be reduced but never reversed.
    graph = defaultdict(list)
    for k, e in links.items():
        if k not in closed and (kind(e) in ("pipe", "valve", "shortPipe") or service(e)):
            a, b = e.get("from"), e.get("to")
            graph[a].append((b, k, 1))
            graph[b].append((a, k, -1))
    paths = {}
    for key in sorted(added):
        a, b = links[key].get("from"), links[key].get("to")
        paths[key] = []
        if flow[key] == 0:
            continue
        if flow[key] < 0:
            a, b = b, a
        amount = abs(flow[key])
        queue, prev = deque([a]), {a: None}
        while queue and b not in prev:
            u = queue.popleft()
            for v, k, sign in graph[u]:
                if v in prev or (service(links[k]) and flow[k] + sign*amount < 0):
                    continue
                prev[v] = (u, k, sign)
                queue.append(v)
        check(b in prev, f"no conservative seed detour for {key}")
        while b != a:
            b, k, sign = prev[b]
            flow[k] += sign * amount
            paths[key].append((k, sign))
        paths[key].reverse()
        flow[key] = 0.0
    return paths


def extend(source, parent, zone):
    nodes, links, _ = source
    area, edges, pipes, ports, closures, midpoint = zone
    head, data, end = parent
    _, old = measure(parent, *source)
    check(old & area and not set(ports) & head["added_targets_pa"].keys(), "already treated")
    closed = closures | set(head["closed_elements"])
    warm = {k: data[k].copy() for k in ("p", "flow", "internal")}
    warm.update(previous_controls=head["controls"], previous_closed=head["closed_elements"],
                closed_elements=sorted(closed), new_ports=ports, targets=head["added_targets_pa"].copy())
    factor = midpoint / max(data["p"][links[k].get("to")] for k in ports)
    for k in area:
        warm["p"][k] *= factor
    for k in pipes:
        warm["internal"][k] = [factor*x for x in data["internal"][k]]
    for k in ports:
        e = links[k]
        target = warm["targets"][k] = warm["p"][e.get("to")]
        check(min(valve(e, data["p"][e.get("from")], target).values()) > 0
              and all(bar(e, "pressureLoss"+s) == 75000 for s in ("In", "Out")),
              f"inlet screen {k}")
    added = closed - set(head["closed_elements"])
    paths = detours(links, warm["flow"], closed, added)
    seed, _ = measure((head, {**data, **warm}, end), *source)
    check(seed["balance"], "seed mass imbalance")
    summary = dict(nodes=len(area), pipes=len(pipes), node_violations=len(old & area),
                   pipe_violations=len(old & pipes), added_closed=sorted(added),
                   targets_pa={k: warm["targets"][k] for k in ports}, detours=paths)
    return warm, summary, old


def read_step(folder, record, warm, case):
    check((folder / "sector.json").read_bytes() == encode(warm)
          and (folder / "status").read_text().strip() == "0", "seed or Cargo failure")
    return read_trial(folder / "sector.log", record[0], warm, case)


def replay(dat, baseline, j, root, names, write=False):
    source, record = corpus(dat), parse(baseline, "S")
    zones = catalog(dat, source)
    warm, _, old, area, edges, pipes = prepare(source, record)
    sectors = [PORTS]
    trial = read_step(j, record, warm, "J")
    accepted = assess(source, record, trial, old, area, edges, pipes)
    check(accepted["effect"], "J not accepted")
    record = trial
    results = {}
    for idx, name in enumerate(names):
        check(name in zones and not area & zones[name][0], "unknown or overlapping sector")
        group, links, tubes, ports, _, _ = zone = zones[name]
        warm, summary, old = extend(source, record, zone)
        area, edges, pipes = area | group, edges | links, pipes | tubes
        sectors.append(ports)
        folder = root / name
        results[name] = dict(plan=summary)
        if write and idx == len(names)-1:
            folder.mkdir(parents=True)
            (folder / "sector.json").write_bytes(encode(warm))
            break
        trial = read_step(folder, record, warm, "K")
        report = assess(source, record, trial, old, area, edges, pipes, sectors)
        results[name]["result"] = report
        if not report["effect"]:
            return results, False
        record = trial
    return results, True


if __name__ == "__main__":
    args = sys.argv[1:]
    write = bool(args and args[-1] == "prepare")
    if write:
        args.pop()
    if len(args) < 5:
        raise SystemExit("chain.py DAT I_LOG J_OUT ROOT innode_114 [...] [prepare]")
    steps, success = replay(*map(Path, args[:4]), args[4:], write)
    print(json.dumps(dict(steps=steps, global_feasibility="unassessed"), indent=2, allow_nan=False))
    sys.exit(0 if success else 2)
