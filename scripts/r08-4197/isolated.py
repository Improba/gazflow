"""One independent cold start per extra setpoint, compared with archived B."""
from hashlib import sha256
import json
from pathlib import Path
import sys

from group import ADDED, TARGETS, branch, compare, decode_trial
from read import REG, check, corpus, decode, finite
from restart import C_CONTROLS, END, LINK, replay, terminal

D_LOG = "0b418f79c02448522c5f70689812b7b88f9db1e9887787ab4eb1204f72e2902c"
CASES = {"E"+k.split("_")[1]: k for k in ADDED}


def records(raw, previous):
    lines = raw.decode().splitlines()
    footer, = [s for s in lines if s.startswith("test result:")]
    check(footer.startswith("test result: ok. 1 passed; 0 failed;"), "libtest")
    commands = {C_CONTROLS}
    cases = iter(CASES)
    current = None
    for line in lines:
        if not line.startswith("R08-"):
            continue
        if line.startswith("R08-BEGIN "):
            check(current is None, "unfinished run")
            current = next(cases, None)
            rows, trace = [], []
        check(current, "unexpected record")
        if line.startswith("R08-TRACE "):
            trace.append(json.loads(line.split(" ", 1)[1]))
            continue
        rows.append(line)
        if line.startswith("R08-END "):
            k = CASES[current]
            record = decode_trial("\n".join(rows+[footer]).encode(), previous,
                                  current, {k:ADDED[k]})
            digest = record[0]["controls"]
            check(digest not in commands, "repeated controls")
            commands.add(digest)
            yield current, record, trace
            current = None
    check(current is None and next(cases, None) is None, "missing trial")


def diagnose(rows, refusal, required):
    if not rows and not required:
        return None
    expected = ["seed", "first_stage"] + (["failed"] if refusal else [])
    check([x["stage"] for x in rows] == expected, "missing Newton trace")
    for x in rows:
        check(x["device"] == LINK and x["pressure_ref_pa"] == 10101325
              and all(finite(x[k]) for k in ("flow_kg_s", "injection_kg_s", "upstream_pa",
                                             "downstream_pa", "flow_ref_kg_s"))
              and x["flow_ref_kg_s"] > 0 and x["injection_kg_s"] < 0
              and x["anchor_up"] is False and x["anchor_down"] is False
              and type(x["passing"]) is bool and type(x["iteration"]) is int
              and 0 <= x["iteration"] <= 80 and type(x["warm"]) is bool
              and (x["stage"] == "failed" or not x["warm"]), "invalid Newton probe")
        difference = x["downstream_pa"]-(x["upstream_pa"]-150000)
        arg = x["flow_kg_s"]/x["flow_ref_kg_s"] - difference/x["pressure_ref_pa"]
        x.update(open_gap_pa=difference, projection_argument=arg,
                 continuity_kg_s=x["flow_kg_s"]+x["injection_kg_s"])
        # Avoid classifying a round trip through dimensional units at an exact tie.
        if abs(arg) > 1e-14:
            check(x["passing"] == (arg > 0), "inconsistent pressure dependency")
    check(rows[0]["iteration"] == 0 and rows[0]["reason"] is None, "initial probe")
    if refusal:
        check(rows[-1]["reason"] and rows[-1]["report"], "missing failure")
        if refusal.get("objects") == [LINK, END]:
            check(not rows[-1]["passing"], "unexpected reference")
    return rows


def decision(summary, branches, k, watch, new, changed):
    commanded = {REG,k}
    return (summary["balance"] and summary["service"] and not new and not changed
            and branches.keys() == TARGETS.keys()
            and all(b["delivered"] and min(b["flow_margins_thousand_normal_m3_h"].values()) >= 0
                    and (b["active"] and b["local"] if key in commanded else b["direct_open"])
                    for key,b in branches.items())
            and watch["direct_open"] and watch["delivered"]
            and abs(watch["continuity_kg_s"]) <= summary["tolerance_kg_s"]
            and min(watch["valve_flow_margin_normal_m3_h"], watch["exit_flow_margin_normal_m3_h"]) >= 0)


def inspect(folder, pair, cold, restart, raw, trace):
    check(sha256(restart).hexdigest() == D_LOG, "original D log required")
    old = replay(folder, pair, cold, restart)
    failure = old["C"]["refusal"]
    check(failure == old["restart"]["D"]["refusal"], "historical refusals")
    source = corpus(folder)
    b = decode(pair)["B"]
    base = old["controlValve_28"]["B"]
    tests = {}
    for case, record, probes in records(raw, b[0]):
        k = CASES[case]
        out = compare({"groups":old["groups"]}, source, b, record, raw)
        summary = out[case]
        rejection = summary.get("refusal")
        t = tests[case] = dict(controls=record[0], solution=summary, isolated_effect=False,
                                diagnostics=diagnose(probes, rejection, trace))
        if rejection:
            check(rejection["model_stamp"] == {**failure["model_stamp"],
                  "boundaries_sha256":record[0]["controls"]}, "refusal stamp")
            t["same_blocker"] = (rejection["status"] == failure["status"] and
                                 rejection.get("objects") == failure["objects"])
            continue
        data = record[1]
        check(data["modes"].keys() == b[1]["modes"].keys(), "mode coverage")
        watch = terminal(source, data)
        new, changed = out["new_pressure_violations"], out["floating_set_changed"]
        branches = out["branches"]
        t.update(branches=branches, controlValve_28=watch, floating_set_changed=changed,
                 changed_modes=sorted(x for x,v in data["modes"].items() if v != b[1]["modes"][x]),
                 delta_28_vs_B={x:watch[x]-base[x] for x in
                                ("upstream_pa","downstream_pa","flow_normal_m3_h","mass_kg_s")},
                 new_pressure_violations=new, remedied_pressure_violations=out["remedied_pressure_violations"],
                 isolated_effect=decision(summary, branches, k, watch, new, changed))
    return dict(log_sha256=sha256(raw).hexdigest(), pair_sha256=old["pair_sha256"],
                cold_sha256=old["group_sha256"], restart_sha256=D_LOG, original_C_D_refusal=failure,
                B=dict(controlValve_28=base, branches={k:branch(k,old["groups"][k],b[1],source)
                                                    for k in TARGETS}),
                cases=tests, supported=[k for k,t in tests.items() if t["isolated_effect"]],
                global_feasibility="unassessed")


def log(folder, prefix):
    check((folder/(prefix+".status")).read_text().strip() == "0", "test process failed")
    return (folder/(prefix+".log")).read_bytes()


if __name__ == "__main__":
    if len(sys.argv) not in (6,7) or len(sys.argv) == 7 and sys.argv[6] != "--trace":
        sys.exit("usage: isolated.py DAT AB_LOG C_FOLDER D_FOLDER E_FOLDER [--trace]")
    dat, pair, c, d, e = map(Path, sys.argv[1:6])
    result = inspect(dat, pair.read_bytes(), log(c,"c"), log(d,"d"), log(e,"e"), len(sys.argv) == 7)
    print(json.dumps(result, indent=2, allow_nan=False, ensure_ascii=False))
    sys.exit(0 if len(result["supported"]) == 3 else 2)
