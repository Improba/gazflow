"""Rebuild all terminal pressure intervals and audit one simultaneous stationary trial."""
from collections import Counter
from decimal import Decimal
from hashlib import sha256
import json
import math
from pathlib import Path
import struct
import sys

from group import PAIR, cuts, decode_trial, margin, path_rates, valve, xml_pa
from isolated import inspect, log
from islands import kind, verify_islands
from read import CONTINUITY, REG, bar, check, corpus, decode, measure
from scaled import study

F_LOG = "d4a1bbbcbf1d43b0b022854a83f9de14ee03bf5b7f4de36c98bdc7cb3bdcaf5f"
EXPECTED = {f"controlValve_{n}" for n in (17,27,28,47,62,64,67,82,113,115,116,120)}


def selection(source, b):
    nodes, links, nominal = source
    groups, occupied = {}, set()
    count = Counter()
    for k, tree, edges in cuts(links):
        if not tree:
            count["other_path"] += 1
            continue
        if any(kind(nodes[n]) == "source" for n in tree):
            count["has_source"] += 1
            continue
        if any(kind(links[p]) != "pipe" for p in edges):
            count["other_equipment"] += 1
            continue
        if len(edges)+1 != len(tree):
            count["cycle"] += 1
            continue
        exits = sorted(tree.keys() & nominal.keys())
        if not exits or min(nominal[n] for n in exits) < 0 or max(nominal[n] for n in exits) <= 0:
            count["not_pure_delivery"] += 1
            continue
        e = links[k]
        area = set(tree) | {e.get("from")}
        check(area.isdisjoint(occupied) and e.find("{*}pressureSet") is None, k)
        occupied.update(area)
        low = max(xml_pa(nodes[n],"pressureMin") for n in tree)
        high = min([xml_pa(nodes[n],"pressureMax") for n in tree]
                   + [xml_pa(links[p],"pressureMax") for p in edges]
                   + [xml_pa(e,"pressureOutMax")])
        midpoint = (low+high)/Decimal(2)
        check(low < midpoint < high and midpoint == int(midpoint), "empty or fractional interval")
        target = int(midpoint)
        inlet = b["p"][e.get("from")]
        vm = valve(e,inlet,target)
        check(min(vm.values()) >= 0 and vm["drop_lower"] > 0, "inlet incompatible in B")
        groups[k] = dict(tree=tree, edges=sorted(edges), exits=exits,
                         interval_pa=[int(low),int(high)], target_pa=target)
        count["selected"] += 1
    check(groups.keys() == EXPECTED, "different terminal trees")
    return groups, dict(count)


def seed(groups, b, links):
    p, inside = b["p"].copy(), b["internal"].copy()
    for k, g in groups.items():
        if k == REG:
            continue
        root = b["p"][links[k].get("to")]
        for n in g["tree"]:
            p[n] = g["target_pa"] * (p[n]/root)
        for key in g["edges"]:
            inside[key] = [g["target_pa"] * (x/root) for x in inside[key]]
    digest = sha256()
    for field in (p, b["flow"], inside):
        for key in sorted(field):
            x = field[key]
            for v in x if isinstance(x,list) else [x]:
                digest.update(struct.pack("<d", v))
    return dict(warm_start_B_log_sha256=PAIR, seed_sha256=digest.hexdigest())


def sector(k, g, data, source, tol):
    nodes, links, q = source
    p, flow, inj, rho = (data[key] for key in ("p","flow","injection","density"))
    e = links[k]
    inlet, port = e.get("from"), e.get("to")
    vm = valve(e,p[inlet],p[port])
    nm = {n:min(p[n]-bar(nodes[n],"pressureMin"),bar(nodes[n],"pressureMax")-p[n])
          for n in sorted(set(g["tree"])|{inlet})}
    pm = {key:bar(links[key],"pressureMax") - max(p[links[key].get("from")],
          p[links[key].get("to")], *data["internal"][key]) for key in g["edges"]}
    # Sum signed per-exit withdrawals on their unique paths, including zero-flow spurs.
    exits = g["exits"]
    paths = {n:{**path_rates(g["tree"],g["edges"],links,n,q[n]),k:q[n]} for n in exits}
    delivered = {n:-inj[n]/rho[n] for n in exits}
    rate_margins = {n:min(margin(nodes[n],delivered[n]*3.6),margin(nodes[n],q[n]*3.6))
                    for n in exits}
    mass_errors = {}
    for key in [k]+g["edges"]:
        mass_errors[key] = flow[key]-math.fsum(paths[n][key]*rho[n] for n in exits)
        # One supply. Check both the signed nomination sum and the recorded mass
        # converted at each positive-demand terminal's normal density.
        rates = [math.fsum(paths[n][key] for n in exits)]
        rates.extend(flow[key]/rho[n] for n in exits if q[n] > 0)
        rate_margins[key] = min(margin(links[key],v*3.6) for v in rates)
    service = (all(abs(delivered[n]-q[n]) <= CONTINUITY*q[n] for n in exits)
               and max(map(abs,mass_errors.values())) <= tol and min(rate_margins.values()) >= 0)
    active = (data["modes"][k] == {"element":"regulator","mode":{"pressure":"regulating"}}
              and flow[k] > 0 and abs(p[port]-g["target_pa"]) <= 1 and vm["drop_lower"] > 0)
    outside = sorted(key for key,v in {**nm, **pm}.items() if v < 0)
    return dict(interval_pa=g["interval_pa"], target_pa=g["target_pa"], active=active,
                service=service, local=not outside and min(vm.values()) >= 0,
                inlet_pa=p[inlet], port_pa=p[port], valve_margins_pa=vm,
                flow_kg_s=flow[k], normal_m3_h=math.fsum(q[n] for n in exits)*3600,
                delivered_normal_m3_h={n:v*3600 for n,v in delivered.items()},
                terminal_pa={n:p[n] for n in exits}, min_flow_margin_normal_m3_h=min(rate_margins.values())*1000,
                max_path_error_kg_s=max(map(abs,mass_errors.values())), outside=outside,
                min_node_margin_pa=min(nm.values()), min_pipe_margin_pa=min(pm.values(),default=None),
                node_count=len(g["tree"]), pipe_count=len(pm))


def assess(summary, sectors, expected, resolved, new, floating_changed):
    return (summary["balance"] and summary["service"] and summary["active"] and summary["local"]
            and not new and not floating_changed and expected <= set(resolved)
            and sectors.keys() == EXPECTED
            and all(s["active"] and s["service"] and s["local"] for s in sectors.values()))


def island(summary):
    return next(x for x in summary["islands"] if x["representative"] == "innode_3139")


def history(dat,pair,c,d,e,f):
    check(sha256(f).hexdigest() == F_LOG, "original F120 log")
    previous = study(dat,pair,c,d,e,f)
    check(previous["scaled_effect"], "F120 not reproduced")
    hist = inspect(dat,pair,c,d,e,True)
    check(hist["supported"] == ["E62"], "E refusals changed")
    return dict(C_D_refusal=hist["original_C_D_refusal"],
                E17=hist["cases"]["E17"], E62=hist["cases"]["E62"],
                E120=hist["cases"]["E120"], F120=previous)


def run(dat,pair,c,d,e,f,trial=None):
    old = history(dat,pair,c,d,e,f)
    source = corpus(dat)
    b = decode(pair)["B"]
    groups, counts = selection(source,b[1])
    summary, before = measure(b,*source)
    baseline = {k:sector(k,g,b[1],source,summary["tolerance_kg_s"]) for k,g in groups.items()}
    check(all(s["service"] for s in baseline.values()), "inconsistent baseline service")
    expected = {key for s in baseline.values() for key in s["outside"]}
    check(len(expected & source[0].keys()) == 28 and len(expected & source[1].keys()) == 62
          and expected <= before, "different baseline violations")
    initial = seed(groups,b[1],source[1])
    targets = {k:g["target_pa"] for k,g in groups.items() if k != REG}
    check(groups[REG]["target_pa"] == b[0]["target_pa"], "changed B")
    result = dict(previous=old, selection=counts, B=baseline, required_repairs=sorted(expected),
                  original_B_floating_pa=b[2]["floating_pa"],
                  predicted_seed=initial, added_targets_pa=targets, global_feasibility="unassessed")
    if trial is None:
        return result
    record = decode_trial(trial,{**b[0],**initial},"G",targets)
    check(record[0]["controls"] not in {old[x]["controls"]["controls"] for x in ("E17","E62","E120")}
          and record[0]["controls"] != old["C_D_refusal"]["model_stamp"]["boundaries_sha256"],
          "repeated historical controls")
    sol, after = measure(record,*source)
    result.update(log_sha256=sha256(trial).hexdigest(), provenance=record[0],
                  solution=sol, radial_effect=False)
    if "refusal" in sol:
        check(sol["refusal"]["model_stamp"] == {**old["C_D_refusal"]["model_stamp"],
              "boundaries_sha256":record[0]["controls"]}, "refusal stamp")
        return result
    _,data,end = record
    check(data["modes"].keys() == b[1]["modes"].keys()
          and data["modes"][REG] == end["mode"], "missing or inconsistent device modes")
    sol["islands"] = verify_islands(*source,data["p"],data["flow"],data["injection"],
                                     data["modes"],end["floating_pa"],CONTINUITY)
    sol["floating_pa"] = end["floating_pa"]
    sectors = {k:sector(k,g,data,source,sol["tolerance_kg_s"]) for k,g in groups.items()}
    resolved = sorted(before-after)
    new = after-before
    # The baseline has only upper violations. Catch a switch to an undershoot, too.
    check(all(b[1]["p"][k] >= bar(n,"pressureMin") for k,n in source[0].items()), "B pressure floor")
    new.update(k for k,n in source[0].items() if data["p"][k] < bar(n,"pressureMin"))
    changed = end["floating_pa"].keys() != b[2]["floating_pa"].keys()
    result.update(sectors=sectors, floating_set_changed=changed, island_83=island(sol),
                  modes_changed=sorted(k for k,v in data["modes"].items() if v != b[1]["modes"][k]),
                  new_pressure_violations=sorted(new), remedied_pressure_violations=resolved,
                  missing_repairs=sorted(expected-set(resolved)),
                  radial_effect=assess(sol,sectors,expected,resolved,new,changed))
    return result


if __name__ == "__main__":
    if len(sys.argv) not in (7,8):
        sys.exit("usage: radial.py DAT AB_LOG C_FOLDER D_FOLDER E_FOLDER F_FOLDER [G_FOLDER]")
    dat, ab, c, d, e, f = map(Path, sys.argv[1:7])
    trial = log(Path(sys.argv[7]),"g") if len(sys.argv) == 8 else None
    outcome = run(dat,ab.read_bytes(),log(c,"c"),log(d,"d"),log(e,"e"),log(f,"f"),trial)
    print(json.dumps(outcome, indent=2, allow_nan=False, ensure_ascii=False))
    sys.exit(0 if trial is None or outcome["radial_effect"] else 2)
