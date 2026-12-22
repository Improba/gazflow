"""Comparer les couplages de composition sur les journées 1590 et 2476."""
import importlib.util
import json
from math import sqrt
from pathlib import Path
import sys

C05 = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("pas55", C05 / "pas55" / "controler.py")
pas55 = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pas55)
check, read = pas55.check, pas55.read

CODES, STEPS_S = ("1590", "2476"), (300, 150, 75, 37.5)
COUPLINGS = {"lagged": None, "predicted": "predicted"}
FROZEN_PA = 1e-3


def frozen(hours):
    """Nœuds dont la pression ne bouge pas entre deux heures rondes, par heure."""
    times = sorted(hours)
    held = {t: set() for t in times}
    for a, b in zip(times, times[1:]):
        for node, p in hours[a].items():
            if abs(hours[b][node] - p) <= FROZEN_PA:
                held[a].add(node)
                held[b].add(node)
    return held


def gaps(a, b, excluded=None):
    """Écart maximal et quadratique moyen entre deux grilles aux heures rondes."""
    total, count, worst = 0., 0, (0., None, None)
    check(a.keys() == b.keys(), "heures différentes")
    for t, x in a.items():
        check(x.keys() == b[t].keys(), "nœuds différents")
        for node, p in x.items():
            if excluded and node in excluded[t]:
                continue
            d = abs(p - b[t][node])
            total, count = total + d*d, count + 1
            if d > worst[0]:
                worst = (d, node, t)
    check(count > 0, "aucun nœud comparé")
    return dict(rms_pa=sqrt(total/count), max_pa=worst[0], node=worst[1], at_s=worst[2],
                compared=count)


def decreasing(values):
    return all(b < a for a, b in zip(values, values[1:]))


def pressures(day):
    """Heures rondes atteintes. Une journée refusée garde le début accepté."""
    if "report" in day:
        return pas55.hourly(day)
    check("refusal" in day, "journée sans issue")
    states = {s["t_s"]: s["p"] for s in day["steps"] if "p" in s}
    check(sorted(states) == [3600.*h for h in range(1, len(states) + 1)], "heures rondes")
    return states


def pairs(hours, limit=None):
    """Écarts entre grilles successives, sur les heures communes ou jusqu'à une limite."""
    answers = {}
    for a, b in zip(STEPS_S, STEPS_S[1:]):
        times = [t for t in hours[a] if t in hours[b] and (limit is None or t <= limit)]
        x, y = ({t: hours[h][t] for t in times} for h in (a, b))
        held_x, held_y = frozen(x), frozen(y)
        either = {t: held_x[t] | held_y[t] for t in times}
        answers[f"{a:g}-{b:g}"] = dict(hours=len(times), all_nodes=gaps(x, y),
                                       moving_nodes=gaps(x, y, either))
    return answers


def judge(within, gaps_by_coupling):
    """Critères écrits avant calcul. None : une journée refusée empêche de conclure."""
    rms = {c: {p: v["moving_nodes"]["rms_pa"] for p, v in rows.items() if v["hours"] == 24}
           for c, rows in gaps_by_coupling.items()}
    peak = {c: [v["all_nodes"]["max_pa"] for v in rows.values()]
            for c, rows in gaps_by_coupling.items()}
    late, early = rms["lagged"], rms["predicted"]
    complete = {c: len(rms[c]) == len(rows) for c, rows in gaps_by_coupling.items()}
    smaller = all(early[p] < late[p] for p in early.keys() & late.keys())
    return dict(
        within_limits=all(within["predicted"]) and complete["predicted"],
        smaller_than_lagged=(None if smaller and not all(complete.values()) else smaller),
        moving_rms_decreases=complete["predicted"] and decreasing([*early.values()]),
        pas55_criterion={c: decreasing(peak[c]) if complete[c] else None for c in peak})


def compare(initial, folders):
    answers = {}
    for code in CODES:
        start = read(initial / f"i{code}-res.json")
        actions = read(pas55.ISOLATED / f"{code}act.json")
        within, hours, grids = {}, {}, {}
        for name, folder in folders.items():
            hours[name], grids[name], within[name] = {}, {}, []
            for h in STEPS_S:
                doc = read(folder / f"j{code}-{h}.json")
                day = doc["day"]
                options = day.get("solver") or day["refusal"]["model_stamp"]["solver_options"]
                check(options["step_control"]["max_seconds"] == h
                      and options.get("composition_coupling") == COUPLINGS[name]
                      and pas55.largest_step(day) <= h + 1e-7, "réglages")
                if "report" in day:
                    report = pas55.prior.day_report(doc, start, actions)
                    within[name].append(report["all_steps_pass"])
                else:
                    report = dict(refusal=day["refusal"]["reason"], last_s=day["steps"][-1]["t_s"])
                grids[name][f"{h:g}"] = dict(report, elapsed_s=day["elapsed_s"],
                                             peak_kib=day["peak_rss_kib"])
                hours[name][h] = pressures(day)
        shared = min(max(x) for rows in hours.values() for x in rows.values())
        rows = {name: pairs(hours[name]) for name in hours}
        answers[code] = dict(
            grids_s=grids, spread=rows, verdict=judge(within, rows),
            until_first_refusal=dict(last_s=shared,
                                     **{name: pairs(hours[name], shared) for name in hours}))
    return answers


if __name__ == "__main__":
    source, lagged, predicted = map(Path, sys.argv[1:])
    result = compare(source, dict(lagged=lagged, predicted=predicted))
    print(json.dumps(result, indent=1, allow_nan=False))
    sys.exit(0 if all(all(v is True for k, v in a["verdict"].items() if k != "pas55_criterion")
                      for a in result.values()) else 1)
