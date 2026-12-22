"""Contrôler les départs isolés et les journées complètes avec les bornes d'origine."""
import json
from pathlib import Path
import sys

from isoler import HERE, POCKET, REGULATORS, STATION, check, read
import verifier as prior  # secteurs54, ajouté au chemin par isoler

CODES = ("1590", "2476")
LIMIT_S = 300.


def verdict(day):
    """Réunir les critères de la journée. Le temps de calcul est un critère séparé."""
    return dict(limits=day["all_steps_pass"], stock_within_1kg=day["inventory_within_1kg"],
                under_300_s=day["elapsed_s"] < LIMIT_S)


def compare(folder, before, after, days):
    network = prior.load(folder)
    answers = {}
    for code in CODES:
        old, new = read(before / f"z{code}-res.json"), read(after / f"i{code}-res.json")
        a, b = [prior.stationary(folder, network, code, doc) for doc in (old, new)]
        check(a["technical_pass"] and b["technical_pass"], "bornes au départ")
        for key in ("mass_injection_kg_s", "normal_volume_flow"):
            check(old["conditions"][key] == new["conditions"][key], "frontières modifiées")
        p, q = [dict(doc["conditions"]["pressure_pa_abs"]) for doc in (old, new)]
        check(q.pop(POCKET) == old["result"]["p"][POCKET] and p == q, "pressions imposées")
        check(new["result"]["injection"].get(POCKET, 0.) == 0., "gaz injecté par l'ancrage")
        shift = {k: max(abs(x - new["result"][k][n]) for n, x in old["result"][k].items())
                 for k in ("p", "flow")}
        day = prior.day_report(read(days / f"jour{code}.json"), new, read(HERE / f"{code}act.json"))
        answers[code] = dict(closed=[*REGULATORS, STATION],
                             largest_start_change=dict(pressure_pa=shift["p"], flow_kg_s=shift["flow"]),
                             cdf_affected_groups=[a["cdf_affected_groups"], b["cdf_affected_groups"]],
                             limits_checked=b["limits_checked"], day=day, verdict=verdict(day))
    return answers


if __name__ == "__main__":
    print(json.dumps(compare(*map(Path, sys.argv[1:])), indent=2, sort_keys=True, allow_nan=False))
