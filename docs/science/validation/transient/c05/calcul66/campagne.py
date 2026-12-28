"""Audit indépendant des journées aux commandes d'origine, hors pilote de stock."""
from collections import defaultdict
import json
import math
from pathlib import Path
import sys

from sondes import HERE, comparison, require, samples
from corridor import bank, corridor, trajectory
from relecture59 import check_windows

BASE = json.loads((HERE.parent / "convergence58/campagne.json").read_bytes())["cases"]


def selection(links, result):
    graph = defaultdict(list)
    ranking = []
    for key, link in links.items():
        flow = result["flow"][key]
        require(math.isfinite(flow), "débit permanent invalide")
        if not flow:
            continue
        a, b = link.get("from"), link.get("to")
        if flow < 0:
            a, b = b, a
        pipe, duration = None, 0.
        if key in result["pipe_density"]:
            pipe = key
            length = bank.value(link, "length", "km")*1000
            radius = bank.value(link, "diameter", "mm")/2000
            densities = result["pipe_density"][key]
            duration = math.pi*radius**2*length*math.fsum(densities)/len(densities)/abs(flow)
            require(math.isfinite(duration) and duration > 0, "temps de parcours")
            ranking.append((-abs(flow*(result["p"][a]-result["p"][b])), key, b))
        graph[b].append((a, pipe, duration))
    n = math.ceil(len(result["pipe_density"])/100)
    outlets = [target for _, _, target in sorted(ranking)[:n]]
    pipes = corridor(graph, outlets, 86400)
    require(pipes, "sélection vide")
    return dict(pipes=pipes, subdivisions=10)


def verify_start(day, grid, shared=False):
    check_windows(day, grid, grid/2 if shared else None, [(0, 7200)])
    cap = 9.375 if shared else grid/4
    require(day["post_jump"] == dict(span_s=300., max_seconds=cap), "démarrage modifié")
    t = 0.
    for step in day["steps"]:
        if t < 300:
            require(0 < step["t_s"]-t <= cap + 1e-8, "plafond initial")
        t = step["t_s"]


def audit(archive, directory, code, grid, fine, shared=False):
    program = bank.inputs(archive, directory/"reference/s2/inputs", code)
    net = bank.prior.load(archive)
    bounds = {n: (bank.bar(e, "pressureMin"), bank.bar(e, "pressureMax"))
              for n, e in net[0].items()}
    prefix = "debut" if shared else "auto"
    name = f"{'fines' if fine else prefix}{code}-{grid}"
    path = directory / (name + ".json")
    doc = json.loads(path.read_bytes())
    day = doc["day"]
    require(day["restart_s"] == 0 and day["sensitivity"] == "source"
            and day["actions"] == program and len(program) == 24, "rejeu incomplet")
    if shared:
        require(day["mesh_m"] == 2000, "maille de la journée")
    verify_start(day, grid, shared)
    samples(day)
    local = None if fine else selection(net[1], doc["result"])
    require(day.get("refinement") == local and
            day["parcel_reduction"] == dict(width=0.0001 if fine else 0.001, limit=8192),
            "classes différentes du choix a priori")
    initial = bank.fingerprint([doc[k] for k in ("conditions", "result", "bounds_density_kg_m3",
                                                "temperature_k", "nominated_reference_kg_s")]
                               + [day["initial_mass_kg"]])
    require(initial == BASE[code]["initial_sha256"], "départ modifié")
    steady = bank.prior.stationary(archive, net, code, doc)
    require(steady["technical_pass"] and steady["limits_checked"] == 23284, "permanent")
    flows = bank.monitor_flows(net[1], doc["bounds_density_kg_m3"])
    row, hours = bank.analyze(doc, code, "thermal_relaxation", grid, bounds, flows,
                              program, True, parcel_capacity=8192)
    p = doc["conditions"]["pressure_pa_abs"]["source_11"]
    require(all(abs(hour["source_11"]-(p + action["delta_pa"])) <= 1e-7
                for hour, action in zip(hours.values(), program, strict=True)), "pression imposée")
    balance = max(row["recomputed_max_balance_kg"], row["maximum_step_balance_kg"],
                  max(abs(s["cumulative_balance_kg"]) for s in day["steps"]))
    require(row["gates"]["limits_and_mass"] and balance <= 1e-7, name)
    summary = dict(sha256=bank.digest(path), trajectory=trajectory(day), initial=initial,
                   selection=bank.fingerprint(local), count=len(local["pipes"]) if local else 0,
                   balance_kg=balance,
                   **{k: row[k] for k in ("elapsed_s", "observed_steps", "rejected",
                       "stock_change_kg", "peak_rss_kib", "max_parcels_per_pipe",
                       "peak_total_parcels", "gates")})
    return summary, day, doc["result"]["p"]["innode_1758"]


def refusal(directory, code, grid, baseline):
    path = directory / f"depart{code}-{grid}.json"
    doc = json.loads(path.read_bytes())
    bank.configuration(doc, code, "thermal_relaxation", grid)
    day = doc["day"]
    reason = day["refusal"]["reason"]
    require(day["refusal"]["status"] == "ill_posed" and "inverse CFL at pipe_1002" in reason,
            "motif du refus")
    require(day["actions"] == baseline["actions"] and day["origin_sha256"] == baseline["origin_sha256"]
            and day["post_jump"] == dict(span_s=300., max_seconds=grid/16)
            and [s["t_s"] for s in day["steps"]] == ([4.6875] if grid == 75 else []), "refus")
    return dict(sha256=bank.digest(path), steps=len(day["steps"]), reason=reason)


def campaign(archive, directory, code):
    runs, days = {}, {}
    for kind, grid in (("normal", 75), ("half", 37.5), ("uniform", 75)):
        runs[kind], days[kind], p = audit(archive, directory, code, grid, kind == "uniform")
    for kind, grid in (("start", 75), ("start_half", 37.5)):
        runs[kind], days[kind], p = audit(archive, directory, code, grid, False, True)
    require(len({v["selection"] for k, v in runs.items() if k != "uniform"}) == 1,
            "sélection instable")
    time = comparison(days["normal"], days["half"], p)
    width = comparison(days["normal"], days["uniform"], p)
    blocked = {str(g): refusal(directory, code, g, days["normal"]) for g in (75, 37.5)}
    x, y = days["start"], days["start_half"]
    require([s for s in x["steps"] if s["t_s"] <= 300]
            == [s for s in y["steps"] if s["t_s"] <= 300], "départ commun différent")
    shared = comparison(x, y, p)
    shared["identical_through_s"] = 300
    return dict(runs=runs, time=time, width=width, common_start=shared, refused=blocked,
                original_passed=time["passed"] and width["passed"])


if __name__ == "__main__":
    result = {code: campaign(Path(sys.argv[1]), Path(sys.argv[2]), code)
              for code in ("1590", "2476")}
    print(json.dumps(result, indent=2, allow_nan=False))
