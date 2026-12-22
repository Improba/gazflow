"""Comparer les journées 1590 et 2476 à des pas maximaux de 300, 150 et 75 s."""
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "isolement55"))
from isoler import check, read
import verifier as prior  # secteurs54, ajouté au chemin par isoler

ISOLATED = Path(__file__).resolve().parents[1] / "isolement55"
CODES, STEPS_S = ("1590", "2476"), (300, 150, 75)
ADDED = {"p"}


def hourly(day):
    states = {s["t_s"]: s["p"] for s in day["steps"] if "p" in s}
    check(sorted(states) == [3600.*h for h in range(1, 25)], "heures rondes")
    return states


def spread(a, b):
    """Plus grand écart de pression aux heures rondes, avec son nœud et sa date."""
    worst = (0., None, None)
    for t, x in a.items():
        check(x.keys() == b[t].keys(), "nœuds différents")
        worst = max(worst, max(((abs(v - b[t][k]), k, t) for k, v in x.items()),
                               key=lambda w: w[0]), key=lambda w: w[0])
    return dict(zip(("pressure_pa", "node", "at_s"), worst))


def same_steps(old, new):
    """Les pas publiés avant la modification du noyau, sans la colonne ajoutée ici."""
    return old == [{k: v for k, v in s.items() if k not in ADDED} for s in new]


def largest_step(day):
    times = [0., *(s["t_s"] for s in day["steps"])]
    return max(b - a for a, b in zip(times, times[1:]))


def judge(reports, gaps):
    fine = [reports[h] for h in STEPS_S[1:]]
    return dict(fine_grids_within_limits=all(r["all_steps_pass"] for r in fine),
                spread_decreases=gaps["150-75"]["pressure_pa"] < gaps["300-150"]["pressure_pa"])


def compare(initial, days, reference):
    answers = {}
    for code in CODES:
        start = read(initial / f"i{code}-res.json")
        actions = read(ISOLATED / f"{code}act.json")
        docs = {h: read(days / f"j{code}-{h}.json") for h in STEPS_S}
        reports, hours = {}, {}
        for h, doc in docs.items():
            check(doc["day"]["solver"]["step_control"]["max_seconds"] == h
                  and largest_step(doc["day"]) <= h + 1e-7, "pas maximal")
            reports[h] = prior.day_report(doc, start, actions)
            hours[h] = hourly(doc["day"])
        gaps = {f"{a}-{b}": spread(hours[a], hours[b]) for a, b in zip(STEPS_S, STEPS_S[1:])}
        verdict = judge(reports, gaps)
        verdict["unchanged_at_300_s"] = same_steps(
            read(reference / f"jour{code}.json")["day"]["steps"], docs[300]["day"]["steps"])
        answers[code] = dict(grids_s=reports, spread=gaps, verdict=verdict)
    return answers


if __name__ == "__main__":
    result = compare(*map(Path, sys.argv[1:]))
    print(json.dumps(result, indent=1, allow_nan=False))
    sys.exit(0 if all(all(a["verdict"].values()) for a in result.values()) else 1)
