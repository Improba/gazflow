"""Comparer le réglage de service, la précision renforcée et le retour du stock."""
import json
from pathlib import Path
import sys

from pression import PILOT, check, summarize_day


def read(path):
    return json.loads(path.read_text())


def tuned(doc):
    trials = doc["day"]["shooting"]["trials"]
    check(trials and "difference_kg" in trials[-1] and abs(trials[-1]["difference_kg"]) < 1e-4,
          "correction terminale non établie")
    commands = read(PILOT)
    commands[-1]["delta_pa"] += trials[-1]["offset_pa"]
    return commands


def inspect(base, doc, commands):
    for k in ("adjustments", "nomination", "stamp", "result", "conditions"):
        check(doc[k] == base[k], f"départ modifié ({k})")
    day = doc["day"]
    check(day["initial_mass_kg"] == base["day"]["initial_mass_kg"], "stock de départ")
    solver = day["solver"]
    check(solver["relative_tolerance"] == 2e-13 and solver["continuity_tolerance"] == 1e-14,
          "tolérances")
    report = summarize_day(day, commands)
    report["solver"] = solver
    previous = {s["t_s"]: s for s in base["day"]["steps"]}
    shared = [(s, previous[s["t_s"]]) for s in day["steps"] if s["t_s"] in previous]
    report["common_times"] = len(shared)
    if shared:
        report["max_difference_at_common_times"] = {
            k: max(abs(s[k]-ref[k]) for s, ref in shared)
            for k in ("p_309_pa", "p_677_pa", "linepack_kg", "net_boundary_kg")
        }
    return report


def summary(out):
    base = read(out / "day.json")
    doc = read(out / "strict.json")
    strict = inspect(base, doc, read(PILOT))
    check(doc["day"]["schedule_sha256"] == base["day"]["schedule_sha256"], "programme")
    result = dict(strict=strict, shooting=doc["day"].get("shooting"))
    if (out / "adjusted.json").is_file():
        commands = tuned(doc)
        result["final_delta_pa"] = commands[-1]["delta_pa"]
        result["adjusted"] = inspect(base, read(out / "adjusted.json"), commands)
    return result


if __name__ == "__main__":
    path = Path(sys.argv[1])
    if sys.argv[2:] == ["--proposal"]:
        result = tuned(read(path / "strict.json"))
    else:
        check(len(sys.argv) == 2, "arguments")
        result = summary(path)
    print(json.dumps(result, indent=2, allow_nan=False, sort_keys=True))
