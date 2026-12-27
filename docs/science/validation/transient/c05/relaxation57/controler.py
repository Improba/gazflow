"""Relecture indépendante des journées pilotées de GasLib-4197, sans appel au moteur."""
import argparse
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
C05 = HERE.parent
spec = importlib.util.spec_from_file_location("composition56", C05 / "composition56/controler.py")
composition = importlib.util.module_from_spec(spec)
spec.loader.exec_module(composition)
prior = composition.pas55.prior
from read import bar, check, finite, verify_fields, value

CODES = ("2476", "1590")
LAWS = ("isothermal", "thermal_relaxation")
GRIDS = (300, 150, 75, 37.5)
HOURS = [3600 * i for i in range(1, 25)]
MANIFEST = json.loads((HERE / "entrees.json").read_text())
REFERENCE = json.loads((C05 / "composition56/resultats.json").read_text())


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def fingerprint(value):
    return sha256(json.dumps(value, sort_keys=True, allow_nan=False).encode()).hexdigest()


def common_trajectory(day):
    """Empreinte commune aux deux lanceurs, hors durée, mémoire et nouvelles colonnes."""
    added = {"min_pa", "max_pa", "max_parcels", "total_parcels"}
    base = {k: v for k, v in day.items() if k not in ("elapsed_s", "peak_rss_kib", "steps")}
    base["steps"] = [{k: v for k, v in step.items() if k not in added} for step in day["steps"]]
    return fingerprint(base)


def inputs(archive, seeds, code):
    """Figer la provenance avant calcul, y compris les commandes et l'amorce Newton."""
    ref = MANIFEST[code]
    for name, expected in MANIFEST["network_files"].items():
        check(digest(archive / name) == expected, name)
    check(digest(archive / ref["nomination"]["path"]) == ref["nomination"]["sha256"], "nomination")
    for path, key in [(seeds / f"i{code}.json", "commands"),
                      (seeds / f"i{code}-seed.json", "seed"),
                      (C05 / f"isolement55/{code}act.json", "actions")]:
        check(digest(path) == ref[key], f"{code} : empreinte de {key}")
    return json.loads((C05 / f"isolement55/{code}act.json").read_text())


def configuration(doc, code, law, grid):
    physics(doc, code, law, grid)
    check(doc["day"]["schedule_sha256"] == MANIFEST[code]["schedule"], "calendrier")


def physics(doc, code, law, grid):
    """Paramètres indépendants du programme de pression à vérifier séparément."""
    ref = MANIFEST[code]
    stamp, day = doc["stamp"], doc["day"]
    check(doc["adjustments"] == [] and doc["nomination"] == ref["nomination"], "cas modifié")
    check(stamp["boundaries_sha256"] == ref["boundaries"] and
          fingerprint(doc["conditions"]) == ref["conditions"], "service ou commande modifiés")
    check(stamp["eos_evaluation"] == "direct" and
          stamp["model_options"] == dict(MANIFEST["model"], pipe_storage=law), "modèle")
    solver = MANIFEST["solver"]
    expected = dict(solver, step_control=dict(solver["step_control"], max_seconds=grid))
    check(day["solver"] == expected, "solveur ou pas modifiés")
    check("shooting" not in day, "recalage interdit")


def monitor_flows(links, density):
    """Les cinq débitmètres enregistrés à chaque pas peuvent être contrôlés hors moteur."""
    result = {}
    check(finite(density) and density > 0, "densité de conversion")
    for number in (1, 80, 86, 91, 110):
        key = f"controlValve_{number}"
        field = f"q_{number}_kg_s" if number in (1, 110) else key
        result[field] = tuple(value(links[key], limit, "1000m_cube_per_hour") * density / 3.6
                              for limit in ("flowMin", "flowMax"))
    return result


def inspect_steps(day, grid, bounds, flows, instrumented, *, parcel_capacity=1024):
    """Recalculer les bornes nodales aux heures rondes et cinq bornes de débit à chaque pas."""
    steps = day["steps"]
    check(steps and finite(day["initial_mass_kg"]) and day["initial_mass_kg"] > 0, "états vides")
    previous, hours, outside, intervals = 0, {}, 0, []
    outflows = 0
    check(flows and bounds and "refusal" not in day, "couverture ou refus")
    for step in steps:
        t = step["t_s"]
        check(finite(t) and 0 < t - previous <= grid + 1e-7 and t <= 86400, "pas hors grille")
        intervals.append(t - previous)
        previous = t
        check(all(type(step[k]) is int and step[k] >= 0
                  for k in ("high_nodes", "low_nodes", "high_pipes", "original_high_nodes")),
              "comptage des pressions")
        check(step["closest_pa"] and all(finite(m) and side in ("min", "max") and n in bounds
                                         for m, side, n in step["closest_pa"]), "marges absentes")
        check(all(finite(step[k]) for k in ("controlValve_80", "controlValve_86", "controlValve_91",
                                            "p_source_7_pa", "p_309_pa", "p_677_pa")), "instruments")
        for name, (lo, hi) in flows.items():
            check(finite(step[name]), "débit non fini")
            outflows += not lo - 1e-8 <= step[name] <= hi + 1e-8
        check(("max_parcels" in step) == instrumented, "série d'archives ou rejeu")
        if instrumented:
            check(all(type(step[k]) is int for k in ("max_parcels", "total_parcels"))
                  and 1 <= step["max_parcels"] <= parcel_capacity
                  and 3536 + step["max_parcels"] <= step["total_parcels"] <= 3537 * step["max_parcels"]
                  and finite(step["min_pa"]) and finite(step["max_pa"])
                  and 0 < step["min_pa"] <= step["max_pa"], "parcelles ou extrema")
        check(("p" in step) == (t % 3600 == 0), "date des pressions")
        if "p" in step:
            p = step["p"]
            verify_fields(p, bounds, positive=True)
            hours[t] = p
            outside += sum(not lo - 1 <= p[n] <= hi + 1 for n, (lo, hi) in bounds.items())
            if instrumented:
                check((min(p.values()), max(p.values())) == (step["min_pa"], step["max_pa"]),
                      "extrema incohérents")
    check(sorted(hours) == HOURS and previous == day["report"]["last_s"] == 86400, "journée tronquée")
    check(day["report"]["accepted"] == len(steps), "pas non contrôlés")
    check(all(finite(day[k]) and day[k] > 0 for k in ("elapsed_s", "peak_rss_kib")),
          "durée ou mémoire")
    return hours, dict(hourly_nodes_checked=sum(map(len, hours.values())),
                       flow_samples_checked=len(steps)*len(flows), samples_outside_flow=outflows,
                       hourly_outside=outside, smallest_step_s=min(intervals),
                       largest_unobserved_interval_s=max(intervals))


def plateaus(hours, node):
    """Plages de pression inchangée à la résolution de composition56, sans inférer un mode."""
    spans = []
    instants = sorted(hours)
    for a, b in zip(instants, instants[1:]):
        if abs(hours[a][node] - hours[b][node]) <= composition.FROZEN_PA:
            if spans and spans[-1][1] == a:
                spans[-1][1] = b
            else:
                spans.append([a, b])
    return spans


def analyze(doc, code, law, grid, bounds, flows, actions, instrumented, *, parcel_capacity=1024):
    configuration(doc, code, law, grid)
    return audit_day(doc["day"], code, law, grid, bounds, flows, actions, instrumented,
                     parcel_capacity=parcel_capacity)


def audit_day(day, code, law, grid, bounds, flows, actions, instrumented, *, parcel_capacity):
    """Contrôles communs aux calendriers fixes et aux rejeux du pilote."""
    hours, row = inspect_steps(day, grid, bounds, flows, instrumented,
                               parcel_capacity=parcel_capacity)
    # Contrôles de secteurs54, dont la différence exacte stock - stock initial - intégrale nette.
    report = prior.summarize_day(day, actions)
    steps = day["steps"]
    check(all(s["original_high_nodes"] == s["high_nodes"] and
              isinstance(s["flow_violations_kg_s"], list) for s in steps), "bornes non contrôlées")
    violations = sum(len(s["flow_violations_kg_s"]) for s in steps)
    row.update({k: report[k] for k in (
        "elapsed_s", "observed_steps", "rejected", "reductions", "stages", "last_s",
        "initial_mass_kg", "stock_change_kg", "cumulative_boundary_kg", "maximum_step_balance_kg",
        "recomputed_max_balance_kg", "recomputed_final_balance_kg", "steps_outside_pressure",
        "worst_node_margin_pa", "recomputed_over_1e_7")})
    stock = [(s["linepack_kg"] - row["initial_mass_kg"], s["t_s"]) for s in steps]
    observed = steps if instrumented else [s for s in steps if "p" in s]
    row.update(peak_rss_kib=day["peak_rss_kib"], flow_violations=violations,
               min_stock_change_kg_at_s=min(stock), max_stock_change_kg_at_s=max(stock),
               pressure_sampling="steps" if instrumented else "hours",
               min_pa=min(s["min_pa"] if instrumented else min(s["p"].values()) for s in observed),
               max_pa=max(s["max_pa"] if instrumented else max(s["p"].values()) for s in observed),
               max_parcels_per_pipe=max(s["max_parcels"] for s in steps) if instrumented else None,
               peak_total_parcels=max(s["total_parcels"] for s in steps) if instrumented else None,
               reductions_at_s=day["report"]["reductions"],
               plateau_3133_observed_s=plateaus(hours, "innode_3133"),
               pressure_3133_pa=[p["innode_3133"] for p in hours.values()],
               hourly_stock_change_kg=[v for v, t in stock if t in hours])
    row["gates"] = dict(limits_and_mass=report["study_pass"] and not violations
                        and not row["samples_outside_flow"]
                        and not row["hourly_outside"] and not row["recomputed_over_1e_7"],
                        inventory_within_1kg=abs(row["stock_change_kg"]) < 1,
                        under_300_s=row["elapsed_s"] < 300)
    if law == "isothermal":
        published = REFERENCE[code]["grids_s"]["predicted"][str(grid)]
        row["initial_difference_from_composition56_kg"] = row["initial_mass_kg"] - published["initial_mass_kg"]
        same_seed = MANIFEST[code]["seed"] == MANIFEST[code]["composition56_seed"]
        if same_seed and row["initial_difference_from_composition56_kg"] == 0:
            row["minus_composition56"] = {k: row[k] - published[k] for k in
                                          ("stock_change_kg", "observed_steps")}
    return row, hours


def compare(a, b):
    """Conserver les nœuds figés pour la décision, isoler leur effet à titre de diagnostic."""
    x, y = a[1], b[1]
    frozen_x, frozen_y = map(composition.frozen, (x, y))
    excluded = {t: frozen_x[t] | frozen_y[t] for t in x}
    return dict(all_nodes=composition.gaps(x, y), moving_nodes=composition.gaps(x, y, excluded),
                final_stock_difference_kg=b[0]["stock_change_kg"] - a[0]["stock_change_kg"])


def trend(pairs):
    if len(pairs) < 2:
        return None
    peak = [p["all_nodes"]["max_pa"] for p in pairs]
    rms = [p["moving_nodes"]["rms_pa"] for p in pairs]
    return dict(all_nodes_max_decreases=composition.decreasing(peak),
                moving_rms_decreases=composition.decreasing(rms))


def campaign(archive, seeds, folder, codes, grids, historical):
    network = prior.load(archive)
    bounds = {n: (bar(e, "pressureMin"), bar(e, "pressureMax")) for n, e in network[0].items()}
    check(len(bounds) == 4197, "couverture nodale")
    results = {}
    archive25 = {} if historical else json.loads((HERE / "archive25.json").read_text())["cases"]
    ok = True
    for code in codes:
        actions = inputs(archive, seeds, code)
        rows, series, sensitivities, refinements = {}, {}, {}, {}
        initial = None
        for grid in grids:
            for law in LAWS:
                key = f"j{code}-{grid}-{law}.json"
                path = folder / key
                if not path.exists():
                    rows[key] = {"status": "missing"}
                    ok = False
                    continue
                raw = path.read_bytes()
                doc = json.loads(raw)
                trace_sha = sha256(raw).hexdigest()
                day = doc.get("day", {})
                if "report" not in day:
                    rows[key] = dict(status="incomplete", sha256=trace_sha,
                                     refusal=day.get("refusal", day.get("initializer_refusal",
                                                     doc.get("refusal"))),
                                     last_s=(day.get("steps") or [{"t_s": 0}])[-1]["t_s"])
                    ok = False
                    continue
                flows = monitor_flows(network[1], doc["bounds_density_kg_m3"])
                row, hours = analyze(doc, code, law, grid, bounds, flows, actions, not historical)
                stationary = prior.stationary(archive, network, code, doc)
                check(stationary["technical_pass"] and stationary["limits_checked"] == 23284,
                      "départ stationnaire")
                start = fingerprint([doc[k] for k in ("conditions", "result", "bounds_density_kg_m3",
                                                       "temperature_k", "nominated_reference_kg_s")]
                                    + [day["initial_mass_kg"]])
                if initial is None:
                    initial = start
                check(start == initial, "état initial différent")
                row["common_trajectory_sha256"] = common_trajectory(day)
                if code in archive25 and key in archive25[code]["days"]:
                    old = archive25[code]
                    row["same_start_as_archive25"] = start == old["initial_sha256"]
                    if row["same_start_as_archive25"]:
                        old_hash = old["days"][key]["common_trajectory_sha256"]
                        row["same_common_trajectory_as_archive25"] = old_hash == row["common_trajectory_sha256"]
                row.update(status="complete", sha256=trace_sha,
                           stationary_checks=stationary["limits_checked"],
                           cdf_departures_groups=stationary["cdf_affected_groups"])
                series[law, grid] = row, hours
                rows[key] = row
                ok &= row["gates"]["limits_and_mass"]
                if grid == 300:
                    ok &= all(row["gates"].values())
            if all((law, grid) in series for law in LAWS):
                sensitivities[str(grid)] = compare(*(series[law, grid] for law in LAWS))
        for law in LAWS:
            pairs = {f"{a}-{b}": compare(series[law, a], series[law, b])
                     for a, b in zip(grids, grids[1:]) if (law, a) in series and (law, b) in series}
            decision = trend(list(pairs.values())) if len(pairs) == len(grids)-1 else None
            refinements[law] = dict(pairs=pairs, trend=decision)
            ok &= bool(decision and all(decision.values()))
        results[code] = dict(initial_sha256=initial, days=rows,
                             relaxation_minus_isothermal=sensitivities, refinement=refinements)
    return dict(source="archive_2026_12_25" if historical else "replay",
                grids_s=grids, requested_codes=codes,
                inputs_sha256=digest(HERE / "entrees.json"), cases=results, gates_pass=ok)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("seeds", type=Path)
    parser.add_argument("days", type=Path)
    parser.add_argument("--archive-25", action="store_true", help="traces du 25 sans parcelles")
    parser.add_argument("--code", choices=CODES)
    parser.add_argument("--grids", type=int, choices=range(1, 5), default=4)
    args = parser.parse_args()
    result = campaign(args.archive, args.seeds, args.days, [args.code] if args.code else CODES,
                      GRIDS[:args.grids], args.archive_25)
    print(json.dumps(result, indent=2, allow_nan=False, ensure_ascii=False))
    return 0 if result["gates_pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
