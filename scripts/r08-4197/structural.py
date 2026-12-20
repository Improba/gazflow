"""Stationary cut certificates from the original GasLib files only."""
from collections import defaultdict
from decimal import Decimal
from hashlib import sha256
import json
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

from cut import CDF, CDF_SHA
from islands import kind
from read import FILES, NET, SCN, check


def load(dat):
    def parse(name, digest):
        raw = (dat / name).read_bytes()
        check(sha256(raw).hexdigest() == digest, name)
        return ET.fromstring(raw)

    network = parse(NET, FILES[NET])
    scenario, = parse(SCN, FILES[SCN]).findall("{*}scenario")
    decisions = parse(CDF, CDF_SHA)
    nodes = {e.get("id"): e for e in network.find("{*}nodes")}
    links = {e.get("id"): e for e in network.find("{*}connections")}
    check(len(nodes) == 4197 and len(links) == 4466, "network counts")
    withdrawals = {}
    for e in scenario.findall("{*}node"):
        k = e.get("id")
        q, = e.findall("{*}flow")
        check(k not in withdrawals and q.get("bound") == "both"
              and q.get("unit") == "1000m_cube_per_hour", "fixed nomination")
        check((e.get("type"), kind(nodes[k])) in (("entry", "source"), ("exit", "sink")),
              "nomination sign")
        v = Decimal(q.get("value")) * 1000
        withdrawals[k] = v if e.get("type") == "exit" else -v
    check(withdrawals.keys() == {k for k, e in nodes.items() if kind(e) in ("source", "sink")},
          "service coverage")
    return nodes, links, withdrawals, decisions


def switches(decisions):
    """Only unanimous decisions restrict this upper bound on connectivity."""
    owner, closed, bypass = {}, {}, {}
    for group in decisions:
        options = [{e.get("id"): e for e in option} for option in group]
        for k in set().union(*(row.keys() for row in options)):
            check(k not in owner, f"several groups for {k}")
            owner[k] = group.get("id")
            if all(k in row and row[k].get("value") == "0" for row in options):
                closed[k] = owner[k]
            if all(k in row and row[k].get("value") == "1"
                   and row[k].get("mode") == "bypass" for row in options):
                bypass[k] = owner[k]
    return owner, closed, bypass


def graph(links, closed):
    # Relax all signs, nonzero capacity bounds and other switching decisions.
    result = defaultdict(list)
    for k, e in links.items():
        if k not in closed:
            a, b = e.get("from"), e.get("to")
            result[a].append((b, k))
            result[b].append((a, k))
    return result


def side(edges, start, omitted):
    seen, todo = {start}, [start]
    while todo:
        for v, key in edges[todo.pop()]:
            if key != omitted and v not in seen:
                seen.add(v)
                todo.append(v)
    return seen


def boundary(links, area):
    return {k for k, e in links.items() if (e.get("from") in area) != (e.get("to") in area)}


def witness(nodes, links, withdrawals, edges, closed, key):
    """One external inlet is indispensable if the cut contains only withdrawals."""
    e = links[key]
    area = side(edges, e.get("to"), key)
    if e.get("from") in area or any(kind(nodes[n]) == "source" for n in area):
        return None
    if any(kind(links[k]) == "compressorStation" for n in area for _, k in edges[n]):
        return None
    service = {n: withdrawals[n] for n in sorted(area & withdrawals.keys()) if withdrawals[n]}
    if not service or any(q < 0 for q in service.values()):
        return None
    border = boundary(links, area)
    check(key in border and (border - {key}) <= closed.keys(), "incomplete cut")
    return dict(inlet=key, upstream=e.get("from"), downstream=e.get("to"),
                nodes=sorted(area), closed_boundary={k: closed[k] for k in sorted(border - {key})},
                withdrawals_normal_m3_h={k: str(v) for k, v in service.items()},
                sum_normal_m3_h=str(sum(service.values())), required_mass_flow="positive")


def valve_375_cut(nodes, links, withdrawals, decisions, closed):
    """Falsify the closed option without assuming a common gas density."""
    gate = "valve_375"
    regulators = {"controlValve_52", "controlValve_84"}
    group, = (g for g in decisions if g.get("id") == "dG_36")
    options = {d.get("id"): d[0].get("value") for d in group
               if len(d) == 1 and d[0].get("id") == gate}
    check(len(group) == 2 and options == {"dG_36_d_1": "1", "dG_36_d_2": "0"},
          "gate options")
    area = side(graph(links, closed.keys() | regulators), links[gate].get("from"), gate)
    border = boundary(links, area)
    check(border - closed.keys() == regulators | {gate}, "extra inlet")
    check(all(links[k].get("from") in area and kind(links[k]) == "controlValve"
              and links[k].get("internalBypassRequired") == "0" for k in regulators),
          "possible reverse bypass")
    sources = sorted(k for k in area if kind(nodes[k]) == "source")
    check(all(withdrawals[k] == 0 for k in sources), "nonzero source")
    service = {n: withdrawals[n] for n in sorted(area & withdrawals.keys()) if withdrawals[n]}
    check(service and all(v > 0 for v in service.values()), "additional injection")
    limits = {}
    for k in sorted(regulators):
        q = links[k].find("{*}flowMin")
        check(q.get("unit") == "1000m_cube_per_hour", "flow bound unit")
        limits[k] = max(Decimal(0), -1000 * Decimal(q.get("value")))
    total, reverse = sum(service.values()), sum(limits.values())
    check(reverse > 0, "positive reverse allowance expected")
    return dict(nodes=sorted(area), zero_sources=sources,
                withdrawals_normal_m3_h={k: str(v) for k, v in service.items()},
                sum_normal_m3_h=str(total),
                closed_boundary={k: closed[k] for k in sorted(border & closed.keys())},
                hypothetical_inflow_limits_normal_m3_h={k: str(v) for k, v in limits.items()},
                necessary_density_ratio_if_reverse_allowed=str(total / reverse),
                rejected_if_forward_regulation="dG_36_d_2",
                necessary_if_forward_regulation="dG_36_d_1",
                necessary_flow_from=links[gate].get("to"), necessary_flow_to=links[gate].get("from"))


def audit(nodes, links, withdrawals, decisions):
    owner, closed, bypass = switches(decisions)
    all_links, fixed = graph(links, {}), graph(links, closed)
    indispensable, conflicts = {}, {}
    for k, e in sorted(links.items()):
        if kind(e) != "controlValve" or k in closed:
            continue
        necessary = witness(nodes, links, withdrawals, all_links, {}, k)
        if necessary is None:
            necessary = witness(nodes, links, withdrawals, fixed, closed, k)
        if necessary:
            indispensable[k] = necessary
            if k in bypass and e.get("internalBypassRequired") == "0":
                conflicts[k] = dict(group=bypass[k], mode="bypass", internal_bypass=False,
                                    external_path=False, cut=necessary)
    return dict(input_sha256={NET: FILES[NET], SCN: FILES[SCN], CDF: CDF_SHA},
                absent_in_net={k: owner[k] for k in sorted(owner.keys() - links.keys())},
                valve_375=valve_375_cut(nodes, links, withdrawals, decisions, closed),
                mandatory_forward=indispensable, strict_bypass_conflicts=conflicts,
                global_physical_feasibility="unassessed")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("structural.py DAT")
    print(json.dumps(audit(*load(Path(sys.argv[1]))), indent=2, allow_nan=False))
