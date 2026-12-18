"""One E120 retry with exactly five re-scaled B pressures and the archived flow field."""
from hashlib import sha256
import json
from pathlib import Path
import struct
import sys

from group import ADDED, PAIR, compare, decode_trial, select
from isolated import decision, inspect, log
from read import check, corpus, decode
from restart import LINK, terminal

E_LOG = "2a7c53c716bb3015c4c62f73cb1404fe2dbde633ce160ca9a4a22beb8a2dbd44"
E_COMMAND = "12cddb95b6814396903261bda9df38e15d9cc9d4bc626cc6ff28099fbedd12f7"
KEY = "controlValve_120"


def seed(group, b, links):
    port = links[KEY].get("to")
    check(port == "innode_3211" and len(group["nodes"]) == 5 and len(group["edges"]) == 4
          and all(not b["internal"][k] for k in group["edges"]), "E120 geometry")
    p = b["p"]
    scale = {k:ADDED[KEY]*(p[k]/p[port]) for k in group["nodes"]}
    digest = sha256()
    for field in ({**p,**scale}, b["flow"], b["internal"]):
        for k in sorted(field):
            x = field[k]
            for v in x if isinstance(x, list) else [x]:
                digest.update(struct.pack("<d", v))
    return dict(warm_start_B_log_sha256=PAIR, initial_pa=scale, seed_sha256=digest.hexdigest())


def parse(raw, previous, header):
    trace, rows = [], []
    for line in raw.decode().splitlines():
        if line.startswith("R08-TRACE "):
            trace.append(json.loads(line.split(" ",1)[1]))
        else:
            rows.append(line)
    record = decode_trial("\n".join(rows).encode(), {**previous, **header},
                          "F120", {KEY:ADDED[KEY]})
    check(record[0]["controls"] == E_COMMAND, "different E120 commands")
    if trace:
        check(len(trace) == 1 and trace[0]["stage"] == "failed" and trace[0]["warm"] is True
              and trace[0]["device"] == LINK and trace[0]["reason"]
              and "refusal" in record[2], "unexpected warm diagnostic")
    return record, trace


def study(dat, pair, c, d, e, f=None):
    check(sha256(e).hexdigest() == E_LOG, "original E log required")
    old = inspect(dat, pair, c, d, e, True)
    e120 = old["cases"]["E120"]
    check(old["supported"] == ["E62"] and e120["same_blocker"]
          and e120["controls"]["controls"] == E_COMMAND, "E120 refusal changed")
    source = corpus(dat)
    b = decode(pair)["B"]
    screen = select(source,b[1])
    header = seed(screen["groups"][KEY], b[1], source[1])
    result = dict(original_E_sha256=E_LOG, original_E120=e120, seed=header,
                  global_feasibility="unassessed")
    if f is None:
        return result
    record, trace = parse(f,b[0],header)
    out = compare(screen, source, b, record, f)
    sol = out["F120"]
    result.update(log_sha256=sha256(f).hexdigest(), provenance=record[0],
                  solution=sol, newton_trace=trace, scaled_effect=False)
    if "refusal" in sol:
        check(sol["refusal"]["model_stamp"] == e120["solution"]["refusal"]["model_stamp"],
              "model stamp")
        return result
    data = record[1]
    check(data["modes"].keys() == b[1]["modes"].keys(), "mode coverage")
    watch = terminal(source,data)
    new, changed = out["new_pressure_violations"],out["floating_set_changed"]
    branches = out["branches"]
    result.update(branches=branches, controlValve_28=watch, floating_set_changed=changed,
                  changed_modes=sorted(x for x,v in data["modes"].items() if v != b[1]["modes"][x]),
                  new_pressure_violations=new, remedied_pressure_violations=out["remedied_pressure_violations"],
                  scaled_effect=decision(sol,branches,KEY,watch,new,changed))
    return result


if __name__ == "__main__":
    if len(sys.argv) not in (6,7):
        sys.exit("usage: scaled.py DAT AB_LOG C_FOLDER D_FOLDER E_FOLDER [F_FOLDER]")
    dat, pair, c, d, e = map(Path, sys.argv[1:6])
    f = log(Path(sys.argv[6]),"f") if len(sys.argv) == 7 else None
    outcome = study(dat, pair.read_bytes(), log(c,"c"), log(d,"d"), log(e,"e"), f)
    print(json.dumps(outcome, indent=2, allow_nan=False, ensure_ascii=False))
    sys.exit(0 if f is None or outcome["scaled_effect"] else 2)
