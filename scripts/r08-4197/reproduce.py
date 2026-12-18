"""Fresh uninstrumented R08 trials. Archive readers and their pinned logs stay separate."""
from hashlib import sha256
import json
from pathlib import Path
import sys

from group import ADDED, accept, branch, decode_trial, select
from islands import verify_islands
from isolated import CASES, decision, log, records
from radial import assess, island, sector, selection, seed as radial_seed
from read import CONTINUITY, REG, audit, bar, check, corpus, decode, measure
from restart import C_CONTROLS, END, LINK, terminal
from scaled import E_COMMAND, KEY, seed as scaled_seed


# Commands identify the experiment. No historical run log is a dependency here.
CONTROLS = {
    "C": C_CONTROLS, "D": C_CONTROLS, "E120": E_COMMAND, "F120": E_COMMAND,
    "E17": "f27f208b61f5a7d91b48ff68c5929e80f2bd8fba2add25fa095bca3b9b28cd89",
    "E62": "7008df3ba66cf4f4e31077a4811ee584b9a287df3326f3eea012f02fad0a04c8",
    "G": "d1533a520681eaf3dbd145e8fa710af1799d5f105a52ff8b11d4356d0272a81e",
}


def uninstrumented(raw, passed):
    check(b"R08-TRACE" not in raw, "instrumentation is not part of a fresh replay")
    result, = [line for line in raw.decode().splitlines() if line.startswith("test result:")]
    check(result.startswith(f"test result: ok. {passed} passed; 0 failed;"), "libtest failure")


def check_case(record, b, source, before, expected, groups, trees):
    header, data, end = record
    case = header["case"]
    check(header["controls"] == CONTROLS[case], "changed commands")
    summary, after = measure(record, *source)
    result = dict(provenance=header, solution=summary, effect=False)
    if "refusal" in summary:
        reason = summary["refusal"]
        stamp = reason["model_stamp"]
        check(stamp["network_sha256"] == header["network"]
              and stamp["boundaries_sha256"] == header["controls"]
              and stamp["solver_options"]["continuity_tolerance"] == CONTINUITY
              and stamp["solver_options"]["relative_tolerance"] == header["relative"],
              "inconsistent refusal")
        result["matches_outcome"] = (case in ("C","D","E120") and reason["status"] == "ill_posed"
                                     and reason.get("objects") == [LINK,END])
        return result
    check(data["modes"].keys() == b[1]["modes"].keys()
          and data["modes"][REG] == end["mode"], "mode coverage")
    summary["islands"] = verify_islands(*source,data["p"],data["flow"],data["injection"],
                                        data["modes"],end["floating_pa"],CONTINUITY)
    changed = end["floating_pa"].keys() != b[2]["floating_pa"].keys()
    new = after-before
    new.update(k for k,n in source[0].items() if data["p"][k] < bar(n,"pressureMin"))
    resolved = before-after
    watch = terminal(source,data)
    result.update(controlValve_28=watch, floating_set_changed=changed, floating_pa=end["floating_pa"],
                  new_pressure_violations=sorted(new), remedied_pressure_violations=sorted(resolved))
    if case == "G":
        sectors = {k:sector(k,g,data,source,summary["tolerance_kg_s"]) for k,g in trees.items()}
        result.update(sectors=sectors, missing_repairs=sorted(expected-resolved),
                      effect=assess(summary,sectors,expected,resolved,new,changed))
    else:
        branches = {k:branch(k,groups[k],data,source) for k in (REG,*ADDED)}
        result["branches"] = branches
        if case in ("C","D"):
            result["effect"] = accept(summary,branches,new,changed)
        else:
            args = (summary,branches,KEY if case == "F120" else CASES[case],watch,new)
            result["effect"] = decision(*args,changed)
            if case == "E17":
                # A physically supplied branch still failed the independent gauge criterion.
                cut = island(summary)
                result["matches_outcome"] = (changed and decision(*args,False)
                    and not cut["floating"] and not cut["transit"]
                    and cut["cut"]["controlValve_83"]["mode"] == {"closing_boundary":"wide_open"})
                return result
    result["matches_outcome"] = case in ("E62","F120","G") and result["effect"]
    return result


def reproduce(dat, files):
    for k,raw in files.items():
        uninstrumented(raw,2 if k == "r08" else 1)
    hashes = {k:sha256(raw).hexdigest() for k,raw in files.items()}
    ab = audit(dat,files["r08"])
    check(ab["local_effect"] and not ab["new_pressure_violations"]
          and not ab["floating_set_changed"], "invalid fresh A/B control")
    source = corpus(dat)
    b = decode(files["r08"])["B"]
    summary, before = measure(b,*source)
    check(all(b[1]["p"][k] >= bar(n,"pressureMin") for k,n in source[0].items()), "B pressure floor")
    groups = select(source,b[1])["groups"]
    trees, _ = selection(source,b[1])
    baseline = [sector(k,g,b[1],source,summary["tolerance_kg_s"]) for k,g in trees.items()]
    check(all(x["service"] for x in baseline), "B sector service")
    expected = {key for x in baseline for key in x["outside"]}
    check(len(expected & source[0].keys()) == 28 and len(expected & source[1].keys()) == 62
          and expected <= before and trees[REG]["target_pa"] == b[0]["target_pa"], "B scope")
    warm = dict(fresh_ab=True, warm_start_B_log_sha256=hashes["r08"])
    f = scaled_seed(groups[KEY],b[1],source[1])
    g = radial_seed(trees,b[1],source[1])
    trials = [decode_trial(files["c"],b[0],"C",ADDED),
              decode_trial(files["d"],{**b[0],**warm},"D",ADDED)]
    trials.extend(row for _,row,_ in records(files["e"],b[0]))
    trials.append(decode_trial(files["f"],{**b[0],**f,**warm},"F120",{KEY:ADDED[KEY]}))
    trials.append(decode_trial(files["g"],{**b[0],**g,**warm},"G",
                               {k:v["target_pa"] for k,v in trees.items() if k != REG}))
    cases = {r[0]["case"]:check_case(r,b,source,before,expected,groups,trees) for r in trials}
    check(cases.keys() == CONTROLS.keys(), "missing trial")
    return dict(mode="fresh", log_sha256=hashes, archived_logs_verified=False,
                newton_diagnostics="not_measured", global_feasibility="unassessed",
                AB=ab, cases=cases, radial_effect=cases["G"]["effect"],
                outcomes_reproduced=all(c["matches_outcome"] for c in cases.values()))


if __name__ == "__main__":
    if len(sys.argv) != 4 or sys.argv[1] != "--fresh":
        sys.exit("usage: reproduce.py --fresh DAT OUT")
    try:
        result = reproduce(Path(sys.argv[2]),
            {k:log(Path(sys.argv[3]),k) for k in ("r08","c","d","e","f","g")})
    except (OSError,ValueError,TypeError,KeyError,IndexError,StopIteration) as error:
        sys.exit(f"invalid fresh replay: {error}")
    print(json.dumps(result,indent=2,allow_nan=False,ensure_ascii=False))
    sys.exit(0 if result["outcomes_reproduced"] else 2)
