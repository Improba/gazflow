"""Prescreen isolated GasLib-4197 branches, then audit one grouped stationary trial."""
from collections import Counter, defaultdict
from decimal import Decimal
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

from islands import kind, service, terminal_losses, verify_islands
from read import CONTINUITY, REG, TARGET, audit, bar, check, corpus, decode, measure, value


PAIR = "a786d8a7265d48e47744b56d8c45486d8b36cb8d97f146fa9f5009e02acd3295"
ADDED = {"controlValve_17": 476325, "controlValve_62": 276325, "controlValve_120": 301325}
TARGETS = {REG: TARGET, **ADDED}
FLOW = "1000m_cube_per_hour"


def cuts(links):
    # Keep every other link, even when its observed flow is zero.
    adj = defaultdict(list)
    for k, e in links.items():
        i, j = e.get("from"), e.get("to")
        adj[i].append((j, k))
        adj[j].append((i, k))
    for k, e in links.items():
        if not service(e):
            continue
        i, j = e.get("from"), e.get("to")
        tree, edges, todo = {j: None}, set(), [j]
        while todo and i not in tree:
            u = todo.pop()
            for v, key in adj[u]:
                if key == k:
                    continue
                edges.add(key)
                if v not in tree:
                    tree[v] = (u, key)
                    todo.append(v)
        yield k, (None if i in tree else tree), edges


def path_rates(tree, edges, links, sink, q):
    check(len(edges) == len(tree)-1, "not a tree")
    rates = dict.fromkeys(sorted(edges), 0)
    while tree[sink] is not None:
        parent, k = tree[sink]
        rates[k] = q if links[k].get("to") == sink else -q
        sink = parent
    return rates


def margin(e, q):
    return min(q-value(e, "flowMin", FLOW), value(e, "flowMax", FLOW)-q)


def valve(e, p1, p2):
    drop = p1-p2-terminal_losses(e)
    return dict(inlet=p1-bar(e, "pressureInMin"), outlet=bar(e, "pressureOutMax")-p2,
                drop_lower=drop-bar(e, "pressureDifferentialMin"),
                drop_upper=bar(e, "pressureDifferentialMax")-drop)


def branch(k, group, data, source):
    nodes, links, nominal = source
    sink = group["sink"]
    p, flow = data["p"], data["flow"]
    e = links[k]
    inlet, outlet = e.get("from"), e.get("to")
    rho = data["density"][sink]
    rate = -data["injection"][sink]/rho
    flows = {key: flow[key]*3.6/rho for key in group["edges"]+[k]}
    bounds = {key: margin(links[key], v) for key, v in flows.items()}
    bounds[sink] = margin(nodes[sink], rate*3.6)
    ps = {key: p[key] for key in group["nodes"]+[inlet]}
    nm = {key: min(x-bar(nodes[key], "pressureMin"), bar(nodes[key], "pressureMax")-x)
          for key, x in ps.items()}
    pm = {}
    for key in group["edges"]:
        pipe = links[key]
        if kind(pipe) == "pipe":
            pm[key] = bar(pipe, "pressureMax") - max(
                p[pipe.get("from")], p[pipe.get("to")], *data["internal"][key])
    vm = valve(e, p[inlet], p[outlet])
    mode = data["modes"][k]
    active = (mode == {"element": "regulator", "mode": {"pressure": "regulating"}}
              and flow[k] > 0 and vm["drop_lower"] > 0
              and abs(p[outlet]-group["target_pa"]) <= 1)
    return dict(sink=sink, mode=mode, active=active,
                direct_open=flow[k] > 0 and abs(p[inlet]-p[outlet]-terminal_losses(e)) <= 1,
                local=min(*nm.values(), *pm.values(), *vm.values(), *bounds.values()) >= 0,
                delivered=abs(rate-nominal[sink]) <= CONTINUITY*nominal[sink],
                sink_normal_m3_h=rate*3600, pressure_pa=ps, valve_margins_pa=vm,
                node_margins_pa=nm, pipe_margins_pa=pm,
                flows_thousand_normal_m3_h=flows, flow_margins_thousand_normal_m3_h=bounds)


def xml_pa(e, field):
    child = e.find("{*}"+field)
    check(child.get("unit") == "bar", field)
    return Decimal(child.get("value")) * 100000


def select(source, baseline):
    nodes, links, nominal = source
    counts = Counter()
    groups = {}
    for k, tree, edges in cuts(links):
        counts["no_bypass"] += 1
        if tree is None:
            counts["other_path"] += 1
            continue
        counts["bridge"] += 1
        if any(kind(nodes[n]) == "source" for n in tree):
            counts["source_downstream"] += 1
            continue
        exits = set(tree) & nominal.keys()
        if len(exits) != 1:
            counts["multiple_exits" if exits else "no_exit"] += 1
            continue
        counts["single_exit"] += 1
        sink, = exits
        e, s = links[k], nodes[sink]
        q = nominal[sink]*3.6
        low, high = (xml_pa(s, field) for field in ("pressureMin", "pressureMax"))
        target = float((low+high)/2)
        g = groups[k] = dict(sink=sink, edges=sorted(edges), nodes=sorted(tree),
                             normal_m3_h=q*1000, range_pa=[float(low), float(high)], target_pa=target,
                             outlet_max_pa=float(xml_pa(e, "pressureOutMax")),
                             flow_bounds_normal_m3_h=[value(e, key, FLOW)*1000
                                                      for key in ("flowMin", "flowMax")])
        if q <= 0:
            g["screen"] = "no_withdrawal"
            continue
        if not edges or any(kind(links[key]) != "pipe" for key in edges):
            g["screen"] = "direct_port" if not edges else "other_device"
            continue
        rates = path_rates(tree, edges, links, sink, q)
        rates[k] = q
        g["signed_rates_thousand_normal_m3_h"] = rates
        g["min_flow_margin_thousand_normal_m3_h"] = min(
            margin(s, q), *(margin(links[key], v) for key, v in rates.items()))
        g["at_B_inlet_pa"] = vm = valve(e, baseline["p"][e.get("from")], target)
        obs = branch(k, g, baseline, source)
        g["B_sink_margin_pa"] = obs["node_margins_pa"][sink]
        g["B_pipe_violations"] = sorted(key for key, v in obs["pipe_margins_pa"].items() if v < 0)
        valid = (g["min_flow_margin_thousand_normal_m3_h"] >= 0 and min(vm.values()) >= 0
                 and vm["drop_lower"] > 0 and obs["delivered"]
                 and min(obs["flow_margins_thousand_normal_m3_h"].values()) >= 0
                 and all(bar(nodes[n], "pressureMin") <= target <= bar(nodes[n], "pressureMax")
                         for n in tree)
                 and all(target <= bar(links[key], "pressureMax") for key in edges))
        if k == REG:
            check(valid and obs["active"] and obs["local"], "B lost original effect")
            g["screen"] = "control"
        elif (low+high)/2 == xml_pa(e, "pressureOutMax"):
            # Exact XML equality is distinct from binary floating-point subtraction.
            g["screen"] = "outlet_boundary"
        elif not (valid and obs["direct_open"] and g["B_sink_margin_pa"] < 0):
            g["screen"] = "incompatible"
        else:
            g["screen"] = "candidate"
    picked = {k:g["target_pa"] for k,g in groups.items() if g["screen"] == "candidate"}
    check(picked == ADDED, "different candidates")
    occupied = set()
    for k in TARGETS:
        area = set(groups[k]["nodes"]) | {links[k].get("from")}
        check(occupied.isdisjoint(area), "overlapping branches")
        occupied.update(area)
    return dict(counts=dict(counts), groups=groups, added_targets_pa=picked)


def decode_c(raw, previous, *, warm_controls=None):
    case = "C" if warm_controls is None else "D"
    return decode_trial(raw, previous, case, ADDED, warm_controls)


def decode_trial(raw, previous, case, targets, warm_controls=None):
    begin = end = None
    data = {}
    for line in raw.decode().splitlines():
        if not line.startswith("R08-"):
            continue
        tag, payload = line.split(" ", 1)
        item = json.loads(payload)
        check(item["case"] == case and end is None, "unexpected record")
        if tag == "R08-BEGIN":
            check(begin is None and re.fullmatch("[0-9a-f]{64}", item["controls"])
                  and item["controls"] not in (previous["controls"], previous["baseline"]),
                  "group controls")
            expected = {**previous, "case": case, "added_targets_pa": targets,
                        "previous_controls": previous["controls"], "controls": item["controls"]}
            if warm_controls is not None:
                expected.update(warm_start_B_log_sha256=PAIR, controls=warm_controls)
            check(item == expected, "trial changed")
            begin = item
        elif tag == "R08-DATA":
            check(begin and item["field"] in ("p","internal","injection","density","flow","modes"),
                  "group data")
            field = data.setdefault(item["field"], {})
            for identifier, v in item["data"]:
                check(identifier not in field, "duplicate measurement")
                field[identifier] = v
        elif tag == "R08-END":
            check(begin, "missing header")
            end = item
        else:
            raise ValueError(tag)
    check(end and "test result: ok. 1 passed; 0 failed;" in raw.decode(), f"incomplete {case}")
    return begin, data, end


def accept(summary, observed, new, floating_changed):
    return ("refusal" not in summary and summary["balance"] and summary["service"]
            and not new and not floating_changed and set(observed) == TARGETS.keys()
            and all(b["active"] and b["delivered"] and b["local"] for b in observed.values()))


def evaluate(folder, pair, trial=None):
    check(sha256(pair).hexdigest() == PAIR, "original R08 pair required")
    report = audit(folder, pair)
    check(report["local_effect"] and not report["new_pressure_violations"]
          and not report["floating_set_changed"], "invalid B")
    source = corpus(folder)
    b = decode(pair)["B"]
    result = select(source, b[1])
    result.update(pair_sha256=PAIR, global_feasibility="unassessed")
    if trial is None:
        return result
    return compare(result, source, b, decode_c(trial, b[0]), trial)


def compare(result, source, b, record, trial):
    begin, data, end = record
    summary, outside = measure(record, *source)
    result[begin["case"]] = summary
    result.update(group_sha256=sha256(trial).hexdigest(), provenance=begin, group_effect=False)
    if "refusal" in summary:
        return result
    check(data["modes"][REG] == end["mode"], "inconsistent regulated mode")
    summary["islands"] = verify_islands(*source, data["p"], data["flow"], data["injection"],
                                        data["modes"], end["floating_pa"], CONTINUITY)
    summary["floating_pa"] = end["floating_pa"]
    _, old = measure(b, *source)
    observed = {k:branch(k, result["groups"][k], data, source) for k in TARGETS}
    changed = end["floating_pa"].keys() != b[2]["floating_pa"].keys()
    result.update(branches=observed, floating_set_changed=changed,
                  new_pressure_violations=sorted(outside-old),
                  remedied_pressure_violations=sorted(old-outside),
                  group_effect=accept(summary, observed, outside-old, changed))
    return result


if __name__ == "__main__":
    if len(sys.argv) not in (3, 5):
        sys.exit("usage: group.py DAT ORIGINAL_AB_LOG [C_LOG C_STATUS]")
    trial = None
    if len(sys.argv) == 5:
        check(Path(sys.argv[4]).read_text().strip() == "0", "test process failed")
        trial = Path(sys.argv[3]).read_bytes()
    outcome = evaluate(Path(sys.argv[1]), Path(sys.argv[2]).read_bytes(), trial)
    print(json.dumps(outcome, indent=2, allow_nan=False, ensure_ascii=False))
    sys.exit(0 if trial is None or outcome["group_effect"] else 2)
