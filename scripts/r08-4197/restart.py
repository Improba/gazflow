"""Audit D against the unchanged archived C refusal, retaining both decisions."""
from hashlib import sha256
import json
from pathlib import Path
import sys

from group import compare, decode_c, evaluate, margin, valve
from read import CONTINUITY, bar, check, corpus, decode

C_LOG = "86277c8b7a8c061ecf9691f5bdd663d5ebc43b1a40ce711cd799891e4a5d3dc1"
C_CONTROLS = "59ab1729896164e4c7273a02569ab8305f6dae8822568d990b7060fe124b0001"
LINK, UP, END = "controlValve_28", "sink_112", "sink_178"


def terminal(source, data):
    nodes, links, nominal = source
    device = links[LINK]
    check({k for k,e in links.items() if END in (e.get("from"), e.get("to"))} == {LINK}
          and device.get("from") == UP and device.get("to") == END
          and device.get("internalBypassRequired") == "0" and nominal[END] > 0,
          "unexpected cut")
    p1, p2 = data["p"][UP], data["p"][END]
    mass = data["flow"][LINK]
    rho = data["density"][END]
    rate = mass/rho
    delivered = -data["injection"][END]/rho
    limits = valve(device, p1, p2)
    point = nodes[END]
    return dict(mode=data["modes"][LINK], upstream_pa=p1, downstream_pa=p2,
                mass_kg_s=mass, flow_normal_m3_h=rate*3600, nominal_normal_m3_h=nominal[END]*3600,
                delivered_normal_m3_h=delivered*3600,
                delivered=abs(delivered-nominal[END]) <= CONTINUITY*nominal[END],
                continuity_kg_s=mass+data["injection"][END],
                direct_open=mass > 0 and abs(limits["drop_lower"]) <= 1,
                valve_margins_pa=limits, valve_flow_margin_normal_m3_h=margin(device,rate*3.6)*1000,
                exit_flow_margin_normal_m3_h=margin(point,delivered*3.6)*1000,
                exit_margin_pa=min(p2-bar(point,"pressureMin"),bar(point,"pressureMax")-p2))


def replay(folder, pair, cold, trial=None):
    check(sha256(cold).hexdigest() == C_LOG, "original C log required")
    result = evaluate(folder, pair, cold)
    refusal = result["C"]["refusal"]
    check(not result["group_effect"] and refusal["status"] == "ill_posed"
          and refusal["objects"] == [LINK, END]
          and refusal["model_stamp"]["boundaries_sha256"] ==
              result["provenance"]["controls"] == C_CONTROLS, "original C refusal")
    source = corpus(folder)
    records = decode(pair)
    watch = {k:terminal(source, r[1]) for k,r in records.items()}
    for obs in watch.values():
        check(obs["direct_open"] and obs["delivered"] and obs["exit_margin_pa"] < 0
              and obs["valve_margins_pa"]["outlet"] < 0, "original terminal changed")
    result["controlValve_28"] = watch
    if trial is None:
        return result
    b = records["B"]
    d = decode_c(trial, b[0], warm_controls=C_CONTROLS)
    comparison = compare({"groups":result["groups"]}, source, b, d, trial)
    comparison.pop("groups")
    result["restart"] = comparison
    if "refusal" in comparison["D"]:
        error = comparison["D"]["refusal"]
        check(error["model_stamp"]["boundaries_sha256"] == C_CONTROLS
              and error["model_stamp"]["network_sha256"] == b[0]["network"], "refusal stamp")
        result["restart_effect"] = False
        return result
    watch["D"] = terminal(source, d[1])
    obs = watch["D"]
    result["restart_effect"] = (comparison["group_effect"] and obs["direct_open"]
        and obs["delivered"] and abs(obs["continuity_kg_s"]) <= comparison["D"]["tolerance_kg_s"]
        and min(obs["valve_flow_margin_normal_m3_h"], obs["exit_flow_margin_normal_m3_h"]) >= 0)
    return result


if __name__ == "__main__":
    if len(sys.argv) not in (5,7):
        sys.exit("usage: restart.py DAT ORIGINAL_AB_LOG C_LOG C_STATUS [D_LOG D_STATUS]")
    check(Path(sys.argv[4]).read_text().strip() == "0", "original C process failed")
    trial = None
    if len(sys.argv) == 7:
        check(Path(sys.argv[6]).read_text().strip() == "0", "D process failed")
        trial = Path(sys.argv[5]).read_bytes()
    outcome = replay(Path(sys.argv[1]), Path(sys.argv[2]).read_bytes(),
                     Path(sys.argv[3]).read_bytes(), trial)
    print(json.dumps(outcome, indent=2, allow_nan=False, ensure_ascii=False))
    sys.exit(0 if trial is None or outcome["restart_effect"] else 2)
