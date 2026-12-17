"""Recompute the stationary R08 pair from the original XML and observed SI fields."""
from hashlib import sha256
import json
import math
from pathlib import Path
import re
import sys
import xml.etree.ElementTree as ET

from islands import verify_islands

NET, SCN = "GasLib-4197.net", "Nominations-4197-v1-20220119/nomination_hot_2476.scn"
FILES = {
    NET: "fc7b6837dd0ea2189df97f1c6b580299811ebae5f46f529a578ae016b6c694b1",
    SCN: "a984c7d628ca9997ad0e526022a902b57eb6f931b1c82f1a1fc831302a621041",
    "GasLib-4197.cs": "f52af22b29a790480f7ca8e291dd5de7f0f4bbed0094cf6e2e2c88d2b43ca338",
}
REG, SINK, ANCHOR = "controlValve_116", "sink_926", "source_11"
PIPES = {"pipe_3201", "pipe_3200", "pipe_1166"}
DOWN = {"innode_3202", "innode_2802", "innode_1220", SINK}
TARGET = 141825
CONTINUITY = 1e-12


def check(ok, text):
    if not ok:
        raise ValueError(text)


def finite(v):
    return type(v) in (float, int) and math.isfinite(v)


def verify_fields(values, keys, positive=False):
    check(values.keys() == set(keys) and all(finite(v) and (not positive or v > 0)
          for v in values.values()), "coverage, sign or finite values")


def corpus(folder):
    for name, digest in FILES.items():
        check(sha256((folder/name).read_bytes()).hexdigest() == digest, name)
    net = ET.parse(folder/NET).getroot()
    nodes = {e.get("id"):e for e in net.find("{*}nodes")}
    links = {e.get("id"):e for e in net.find("{*}connections")}
    scn = ET.parse(folder/SCN).getroot().find("{*}scenario")
    nominal = {e.get("id"):value(e, "flow", "1000m_cube_per_hour")/3.6
               for e in scn.findall("{*}node")}
    check({k for k,e in links.items() if {e.get("from"), e.get("to")} & DOWN}
          == PIPES | {REG} and DOWN & nominal.keys() == {SINK}, "branch")
    valve = links[REG]
    check(valve.get("to") == "innode_3202" and valve.get("from") == "innode_3203"
          and valve.get("internalBypassRequired") == "0", "valve direction")
    for field, pa in dict(pressureInMin=151325, pressureOutMax=1101325,
                          pressureLossIn=100000, pressureLossOut=100000,
                          pressureDifferentialMin=0, pressureDifferentialMax=12000000).items():
        check(bar(valve, field) == pa, field)
    check(sum(bar(nodes[SINK], f) for f in ("pressureMin", "pressureMax")) == 2*TARGET,
          "setpoint")
    return nodes, links, nominal


def value(e, key, unit):
    child = e.find("{*}" + key)
    check(child.get("unit") == unit, key)
    return float(child.get("value"))


def bar(e, key):
    return value(e, key, "bar")*100000


def decode(raw):
    states = {}
    pending = None
    for line in raw.decode().splitlines():
        if not line.startswith("R08-"):
            continue
        tag, payload = line.split(" ", 1)
        item = json.loads(payload)
        key = item["case"]
        if tag == "R08-BEGIN":
            check(pending is None and key in ("A","B") and key not in states, "duplicate case")
            pending = key
            states[key] = (item, {}, {})
            check(item["inputs"] == FILES and item["device"] == REG
                  and item["target_pa"] == (None if key == "A" else TARGET)
                  and item["continuity"] == CONTINUITY and item["relative"] == 1e-8
                  and item["max_cell_m"] == 2000 and item["anchor_audit"] == "r08-islands/v1",
                  "protocol")
            for h in ("network", "baseline", "controls", "gas"):
                check(re.fullmatch("[0-9a-f]{64}", item[h]), h)
        elif tag == "R08-DATA":
            check(pending == key and item["field"] in ("p","internal","injection","density","flow","modes"),
                  "unframed data")
            values = states[key][1].setdefault(item["field"], {})
            for identifier, v in item["data"]:
                check(identifier not in values, "duplicate measurement")
                values[identifier] = v
        elif tag == "R08-END":
            check(pending == key, "unframed end")
            states[key][2].update(item)
            pending = None
        else:
            raise ValueError(tag)
    check(pending is None and set(states) == {"A","B"}, "incomplete pair")
    a,b = states["A"][0], states["B"][0]
    check(all(a[h] == b[h] for h in ("network", "baseline", "gas"))
          and a["controls"] == a["baseline"] != b["controls"], "unmatched pair")
    return states


def valve_margins(p_in, p_out):
    # The pressure-drop bounds apply inside the device, after terminal losses.
    drop = p_in - 100000 - (p_out + 100000)
    return dict(inlet=p_in-151325, outlet=1101325-p_out,
                drop_lower=drop, drop_upper=12000000-drop)


def measure(record, nodes, links, nominal):
    begin, data, end = record
    if "refusal" in end:
        error = end["refusal"]
        check(not data and error["status"] in ("not_converged", "ill_posed")
              and error["reason"], "invalid solver refusal")
        return {"refusal": error}, set()
    p, flow, inj, rho, internal = (data[k] for k in ("p","flow","injection","density","internal"))
    sinks = {k for k,e in nodes.items() if e.tag.endswith("}sink")}
    pipes = {k for k,e in links.items() if e.tag.endswith("}pipe")}
    verify_fields(p, nodes, True)
    verify_fields(inj, nodes)
    verify_fields(flow, links)
    verify_fields(rho, sinks, True)
    check(internal.keys() == pipes, "pipe coverage")
    margins, pipe_margin = {}, {}
    residual = {k: [q] for k,q in inj.items()}
    for k,e in nodes.items():
        margins[k] = min(p[k]-bar(e,"pressureMin"), bar(e,"pressureMax")-p[k])
    for k,e in links.items():
        i,j = e.get("from"), e.get("to")
        residual[i].append(-flow[k])
        residual[j].append(flow[k])
        if k in pipes:
            inside = internal[k]
            check(len(inside)+1 == math.ceil(value(e,"length","km")/2)
                  and all(finite(x) and x > 0 for x in inside), "pipe mesh")
            pipe_margin[k] = bar(e,"pressureMax") - max(p[i], p[j], *inside)
    through = math.fsum(q for q in inj.values() if q > 0)
    net = math.fsum(inj.values())
    worst = max(abs(math.fsum(v)) for v in residual.values())
    tol = CONTINUITY*through
    expected = {k: -nominal[k]*rho[k] if k in sinks else
                nominal[k]*value(nodes[k], "normDensity", "kg_per_m_cube")
                for k in nominal}
    service_gap = max(abs(inj[k] - expected.get(k, 0)) for k in nodes)
    density_gap = max(abs(-inj[k]/rho[k]-nominal[k]) for k in sinks)
    report = end["report"]
    check(finite(report["relative_mass_imbalance"]) and end["quality_iterations"] >= 1, "report")
    balance = (through > 0 and worst <= tol and abs(net) <= tol
               and all(finite(report[field]) and 0 <= report[field] <= 1e-8
                       for field in ("scaled_residual", "scaled_step"))
               and 0 <= report["relative_mass_imbalance"] <= CONTINUITY)
    service = (service_gap <= tol and abs(p[ANCHOR]-10101325) <= 1
               and abs(-inj[SINK]/rho[SINK]-nominal[SINK]) <= CONTINUITY*nominal[SINK])
    inlet = links[REG].get("from")
    m = valve_margins(p[inlet], p[links[REG].get("to")])
    local_nodes = sorted(DOWN | {inlet})
    outside = {k for k,v in {**margins, **pipe_margin}.items() if v < 0}
    p2 = p["innode_3202"]
    mode = end["mode"]
    active = (mode == {"element":"regulator","mode":{"pressure":"regulating"}}
              and flow[REG] > 0 and abs(p2-TARGET) <= 1 and m["drop_lower"] > 0)
    # Only one source of gas on this branch. Normal flow uses the terminal mixture.
    q_margin = {}
    for k in sorted(PIPES | {REG}):
        rate = flow[k]/rho[SINK]*3.6
        q_margin[k] = min(rate-value(links[k],"flowMin","1000m_cube_per_hour"),
                          value(links[k],"flowMax","1000m_cube_per_hour")-rate)
    rate = -inj[SINK]/rho[SINK]*3.6
    q_margin[SINK] = min(rate-value(nodes[SINK],"flowMin","1000m_cube_per_hour"),
                         value(nodes[SINK],"flowMax","1000m_cube_per_hour")-rate)
    local = (min(m.values()) >= 0 and min(q_margin.values()) >= 0
             and not (set(local_nodes) | PIPES) & outside)
    return dict(balance=balance, service=service, active=active, local=local,
        open=begin["target_pa"] is None and flow[REG] > 0 and abs(m["drop_lower"]) <= 1,
        mode=mode, report=report, quality_iterations=end["quality_iterations"],
        warning_count=end["warnings"], throughput_kg_s=through, net_kg_s=net,
        worst_nodal_kg_s=worst, tolerance_kg_s=tol, max_service_error_kg_s=service_gap,
        max_exit_error_normal_m3_h=density_gap*3600, anchor_pa=p[ANCHOR],
        anchor_kg_s=inj[ANCHOR], anchor_gap_kg_s=inj[ANCHOR]-expected[ANCHOR],
        sink_normal_m3_h=-inj[SINK]/rho[SINK]*3600, sink_margin_pa=margins[SINK],
        local_pressure_pa={k:p[k] for k in local_nodes},
        local_node_margins_pa={k:margins[k] for k in local_nodes},
        local_flow_kg_s={k:flow[k] for k in sorted(PIPES | {REG})},
        local_flow_margins_thousand_normal_m3_h=q_margin,
        local_pipe_margins_pa={k:pipe_margin[k] for k in sorted(PIPES)},
        valve_margins_pa=m, node_violations=len(outside & nodes.keys()),
        pipe_violations=len(outside & pipes), worst_node_pa=min(margins.values()),
        worst_pipe_pa=min(pipe_margin.values())), outside


def accept(a,b):
    return ("refusal" not in a and "refusal" not in b
            and a["open"] and a["sink_margin_pa"] < 0
            and b["active"] and b["local"] and b["sink_margin_pa"] >= 0
            and all(s["balance"] and s["service"] for s in (a,b)))


def audit(folder, raw):
    source = corpus(folder)
    records = decode(raw)
    # Frozen before replay, from both BEGIN records of the original failed harness.
    for field,digest in {
        "network":"c21d7cb34a52cd1c5cf0fbdf4d9f5cacf9ed769a018c3e993b9255f5883838fa",
        "gas":"6a5b1274d478892e1bf212818384cc24b719b98a95028013a3aecc526ebc866d",
        "baseline":"cb723f4f3a3142330b0d92732036190840f852222340256b90404cfc91137656",
    }.items():
        check(records["A"][0][field] == digest, f"original {field} changed")
    check(records["B"][0]["controls"] ==
          "bdbad90c92df198a18b1e9ebe04473a94c50ff8c0f1b8d6fd67216463eb7c98a",
          "original B controls changed")
    a,old = measure(records["A"], *source)
    b,new = measure(records["B"], *source)
    for key,summary in (("A",a),("B",b)):
        if "refusal" in summary:
            continue
        _,data,end = records[key]
        check(data["modes"][REG] == end["mode"], "inconsistent regulated mode")
        summary["islands"] = verify_islands(
            *source, data["p"], data["flow"], data["injection"], data["modes"],
            end["floating_pa"], CONTINUITY)
        summary["floating_pa"] = end["floating_pa"]
    complete = not any("refusal" in v for v in (a,b))
    return dict(log_sha256=sha256(raw).hexdigest(),
                provenance={k:v[0] for k,v in records.items()}, A=a, B=b,
                floating_set_changed=(a["floating_pa"].keys() != b["floating_pa"].keys())
                    if complete else None,
                new_pressure_violations=sorted(new-old) if complete else None,
                remedied_pressure_violations=sorted(old-new) if complete else None,
                local_effect=accept(a,b), global_feasibility="unassessed")


if __name__ == "__main__":
    result = audit(Path(sys.argv[1]), Path(sys.argv[2]).read_bytes())
    print(json.dumps(result, indent=2, allow_nan=False, ensure_ascii=False))
    sys.exit(0 if result["local_effect"] else 2)
