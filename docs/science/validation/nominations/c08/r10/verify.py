"""Audit the twelve stationary R10 cases, including all rejected grid points."""
from hashlib import sha256
import json
from math import isfinite
from pathlib import Path
import re
import sys

from reference import FLOORS, GRID, HERE, LAWS, MASS, OUTAGES, P0, PRESSURE, predict, raw

FROZEN = {
    "precision.md": "e610d8b6cf1c777fd54cbd7e2bdeadb5968b6714c239a2af37b10c76c9be83ac",
    "criteria.md": "5dd97c9d7553898c9f5c529dcc042f88601d6e665aca1326ca11557e8ad100b3",
    "reference.py": "273886db49be7de7d65a8871131ab9a730e1b9ec3589f963bcc77ab9477e4cf5",
}
TOL = dict(mass_kg_s=MASS, pressure_pa=PRESSURE, replay_relative=1e-6)


def check(test, why):
    if not test:
        raise ValueError(why)


def near(value, expected, tolerance=MASS):
    check(type(value) in (float,int) and isfinite(value)
          and abs(value-expected) <= tolerance, f"{value} != {expected} ± {tolerance}")
    return abs(value-expected)


def unique(items):
    result = {}
    for key,value in items:
        check(key not in result, f"duplicate {key}")
        result[key] = value
    return result


def read(log, status):
    check(status.strip() == "0", "test process failed")
    lines = log.decode().splitlines()
    footer, = [s for s in lines if s.startswith("test result:")]
    check(footer.startswith("test result: ok. 1 passed; 0 failed;"), "libtest")
    records = []
    for line in lines:
        if line.startswith("R10-"):
            check(line.startswith("R10-DATA "), "unrecognized record")
            records.append(json.loads(line[9:], object_pairs_hook=unique))
    check([(r["friction"],r["floor_pa"]) for r in records] ==
          [(law,p) for law in LAWS for p in FLOORS], "missing or reordered study")
    return records


def boundaries(data, ref, *, rejection=False):
    check(set(data) == {"s","d"}, "boundaries")
    for node, q in (("s",ref["q"]),("d",-ref["q"])):
        b = data[node]
        check(b["pressure_anchor"] is (node == "s"), "wrong pressure reference")
        near(b["delivered_injection_kg_s"],q)
        for side in ("min","max"):
            near(b["nominated_injection_kg_s"][side],q)
    near(data["s"]["pressure_pa_abs"],P0,PRESSURE)
    measured = data["d"]["pressure_pa_abs"]
    if rejection:
        # Keep a complete numerical nonconformity report instead of stopping at the first one.
        check(type(measured) in (float,int) and isfinite(measured) and 0 < measured <= P0,
              "invalid delivery pressure")
        return abs(measured-ref["p"])
    return near(measured,ref["p"],PRESSURE)


def failed(row, ref, floor):
    near(row["requested_kg_s"],ref["q"])
    err = row["failure"]
    check(err["hydraulic_error"] is None and err["best_phase_one"] is None
          and err["diagnostics"], "simulation error or missing reason")
    margins = unique((m["object"],m) for m in err["violations"])
    check(margins.keys() == ref["violations"].keys(), "missing or unexpected violation")
    for key,delta in ref["violations"].items():
        m = margins[key]
        spec = (("node_pressure","Pa","min",PRESSURE) if key == "d"
                else ("edge_flow","kg/s","max",MASS))
        check((m["quantity"],m["unit"],m["side"],m["tolerance_si"]) == spec
              and m["value_si"] < -spec[-1], "rejection margin")
        measured = err["boundaries"]["d"]["pressure_pa_abs"]
        near(m["value_si"],measured-floor if key == "d" else delta,spec[-1])
    return boundaries(err["boundaries"],ref,rejection=True)


def witness(item, ref, caps, law, floor, relative):
    point = item["witness"]
    replay = point["replay"]
    values = replay["values"]
    stamp = replay["model_stamp"]
    model, solver = stamp["model_options"], stamp["solver_options"]
    check(replay["status"] == "converged" and model["eos"] == "ideal_gas"
          and model["friction"] == law and not any(model[k] for k in ("quality","thermal","convective_term"))
          and solver["continuity_tolerance"] == 1e-12 and solver["relative_tolerance"] == relative
          and solver["max_iterations"] == 80
          and all(re.fullmatch("[a-f0-9]{64}",stamp[k]) for k in ("network_sha256","boundaries_sha256")),
          "replay model or solver changed")
    for k in ("scaled_residual","scaled_step","relative_mass_imbalance"):
        limit = 1e-12 if k == "relative_mass_imbalance" else relative
        check(0 <= replay["report"][k] <= limit, k)
    check(point["replay_references"] == {"s":P0} and not point["out_of_service"]
          and not values["floating_pressure_anchors_pa_abs"], "reference or island")
    closure = values["closure"]
    check(closure["eos"] == dict(model="ideal_gas", cp_j_kg_k=2200)
          and closure["temperature_k"] == raw["gas_temperature_k"]
          and closure["friction"] == {"dynamic":law} and closure["constant_viscosity_pa_s"] is None
          and closure["composition"] == [1]+[0]*20, "gas or model")
    check(values["pipe_internal_pressure_pa_abs"] == {k:[] for k in caps}
          and values["pipe_cells"].keys() == caps.keys()
          and all(len(c)==1 and c[0]["reynolds"]>=4000 for c in values["pipe_cells"].values()),
          "mesh or regime")
    q = ref["q"]
    check(point["controls"]["pressure_pa_abs"] == {"s":P0}
          and set(point["controls"]["mass_injection_kg_s"]) == {"d"}, "controls")
    near(point["controls"]["mass_injection_kg_s"]["d"],-q)
    near(item["verified_delivery_kg_s"],q)
    error = boundaries(point["boundaries"],ref)
    p,flow,inj = (values[k] for k in ("pressure_pa_abs","mass_flow_kg_s","net_injection_kg_s"))
    check(p.keys() == inj.keys() == {"s","d"} and flow.keys() == caps.keys(), "outage coverage")
    near(p["s"],P0,PRESSURE)
    error = max(error,near(p["d"],ref["p"],PRESSURE))
    near(inj["s"],q)
    near(inj["d"],-q)
    near(sum(flow.values()),q)
    check(floor-PRESSURE <= p["d"] <= p["s"] <= 5500000+PRESSURE, "pressure bounds")
    margins = unique(((m["object"],m["quantity"],m["side"]),m) for m in point["margins"])
    check(all(0 <= m["tolerance_si"] and m["value_si"] >= -m["tolerance_si"]
              for m in margins.values()), "violated witness margin")
    def margin(key,quantity,side,delta,tol):
        m = margins[key,quantity,side]
        check(m["tolerance_si"] == tol and m["unit"] == ("Pa" if tol == PRESSURE else "kg/s"),
              "altered limit")
        near(m["value_si"],delta,tol)
    margin("d","node_pressure","min",p["d"]-floor,PRESSURE)
    for k,cap in caps.items():
        near(flow[k],ref["flows"][k])
        check(0 < flow[k] <= cap+MASS, "pipe capacity")
        margin(k,"edge_flow","max",cap-flow[k],MASS)
        margin(k,"edge_flow","min",cap+flow[k],MASS)
        margin(k,"pipe_pressure","max",5500000-p["s"],PRESSURE)
    return error


def interval(actual, lo, hi):
    near(actual["minimum_kg_s"],lo)
    near(actual["maximum_kg_s"],hi)


def assess(item, law, floor, outage, relative):
    ref = predict(law,floor,outage)
    caps, top, trials = ref["caps"], ref["upper"], ref["trials"]
    cut = [dict(owner=dict(kind="pipe",id=k,forward=True),capacity_kg_s=v) for k,v in caps.items()]
    check(item["outage_pipe"] == outage and item["graph"] ==
          dict(status="bounded",upper_kg_s=top,cut=cut), "wrong outage or cut")
    failures = item["failed_replays"]
    check(len(failures)+1 == len(trials), "missing or extra trial")
    errors = [failed(row,r,floor) for row,r in zip(failures,trials)]
    misses = [dict(requested_kg_s=t["q"],observed_pa=row["failure"]["boundaries"]["d"]["pressure_pa_abs"],
                   predicted_pa=t["p"],error_pa=e)
              for row,t,e in zip(failures,trials,errors) if e > PRESSURE]
    last = trials[-1]
    errors.append(witness(item,last,caps,law,floor,relative))
    interval(item["unserved"],8-top,8-last["q"])
    near(item["reserve_margin_verified_kg_s"],last["q"]-8)
    near(item["reserve_margin_upper_kg_s"],top-8)
    first = failures[0]["failure"] if failures else None
    nearest = failures[-1]["failure"] if failures else None
    return dict(outage=outage,upper=top,verified=item["verified_delivery_kg_s"],
                exit_pa=item["witness"]["boundaries"]["d"]["pressure_pa_abs"],
                flows=item["witness"]["replay"]["values"]["mass_flow_kg_s"],
                unserved=item["unserved"], rejected=len(failures),
                first_violations=first["violations"] if first else [],
                preceding_exit_pa=nearest["boundaries"]["d"]["pressure_pa_abs"] if nearest else None,
                max_pressure_error_pa=max(errors),pressure_mismatches=misses)


def audit(log, status):
    for k,v in FROZEN.items():
        check(sha256((HERE/k).read_bytes()).hexdigest() == v,k)
    studies = []
    networks = {}
    rows = read(log,status)
    declared = rows[0].get("solver_relative")
    check(declared is None or declared == 1e-11, "unknown protocol")
    relative = declared or 1e-8
    for row in rows:
        check(row.get("solver_relative") == declared, "mixed protocols")
        law,floor,result = row["friction"],row["floor_pa"],row["result"]
        check(row["geometry"] == raw and row["budget"] == GRID and row["tolerance"] == TOL
              and result["horizon"] == dict(year=0,demand_kg_s=8,reserve_fraction=0)
              and result["required_with_reserve_kg_s"] == 8, "trial inputs")
        cases = []
        for outage,item in zip(OUTAGES,result["cases"],strict=True):
            cases.append(assess(item,law,floor,outage,relative))
            stamp = item["witness"]["replay"]["model_stamp"]["network_sha256"]
            check(networks.setdefault((floor,outage),stamp) == stamp,"network changed by law")
        interval(result["firm_unserved"],5,max(8-c["verified"] for c in cases))
        studies.append(dict(law=law,floor_pa=floor,cases=cases,firm_unserved=result["firm_unserved"]))
    check(len(set(networks.values())) == 6, "network identities")
    all_cases = [c for s in studies for c in s["cases"]]
    misses = sum(len(c["pressure_mismatches"]) for c in all_cases)
    return dict(log_sha256=sha256(log).hexdigest(),frozen_sha256=FROZEN,
                solver_relative=relative,compliant=misses==0,pressure_mismatches=misses,
                witnesses=len(all_cases),refusals=sum(c["rejected"] for c in all_cases),
                max_pressure_error_pa=max(c["max_pressure_error_pa"] for c in all_cases),
                studies=studies)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: verify.py R10_OUTPUT_DIR")
    out = Path(sys.argv[1])
    try:
        summary = audit((out/"r10.log").read_bytes(),(out/"r10.status").read_text())
    except (OSError,ValueError,TypeError,KeyError,IndexError) as err:
        sys.exit(f"invalid R10: {err}")
    print(json.dumps(summary,indent=2,allow_nan=False))
    sys.exit(0 if summary["compliant"] else 2)
