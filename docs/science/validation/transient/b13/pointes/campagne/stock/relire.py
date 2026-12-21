"""Vérifier les empreintes, les entrées et les soldes à partir des trajectoires locales."""

import argparse
from math import fsum, isclose
from pathlib import Path
from time import perf_counter

from stock import (DAY, FIELDS, PLATEAU, TRIANGLE, difference, dump, equilibrium_probe, evaluate,
                   fixed, knots, mass_profiles, read, repeat, require, review, sha256, variant)


def quantities(start, end, profiles, result, initial, nodes, edges, source_ends):
    rows = result["accepted_steps"]
    before = next((r["linepack_kg"] for r in rows if r["time_s"] == start), initial)
    selected = [r for r in rows if start < r["time_s"] <= end]
    require(selected and selected[-1]["time_s"] == end, "Journée incomplète")
    injected = []
    delivered = []
    for profile in profiles.values():
        points = knots(profile)
        times = [start, *(t for t, _ in points if start < t < end), end]
        total = fsum((b - a) * (evaluate(points, a) + evaluate(points, b)) / 2
                     for a, b in zip(times, times[1:]))
        (injected if total >= 0 else delivered).append(abs(total))
    added, load = fsum(injected), fsum(delivered)
    residual = fsum(r["linepack_balance_error_kg"] for r in selected)
    delta = selected[-1]["linepack_kg"] - before
    collection = [(r["time_s"], station, report) for r in selected
                  for station, report in r["compressor_stations"].items()]
    require(all(report["fuel_kg_s"] == 0 for _, _, report in collection), "Combustible en dérivation")
    margin, node, time = min((min(r["pressure_pa_abs"][node] - bounds["min"],
                                 bounds["max"] - r["pressure_pa_abs"][node]), node, r["time_s"])
                             for r in selected for node, bounds in nodes.items())
    end_margin, edge, endpoint, time_flow = min(
        (min(value - bounds["min"], bounds["max"] - value), edge, endpoint, r["time_s"])
        for r in selected for edge, bounds in edges.items()
        for endpoint in ("inlet_mass_flow_kg_s", "outlet_mass_flow_kg_s")
        for value in (r[endpoint][edge],)
    )
    lowest_stock = min(selected, key=lambda row: row["linepack_kg"])
    source_1_flows = [fsum(sign * r[field][edge] for edge, field, sign in source_ends) for r in selected]
    return dict(delivered_kg=load, imposed_injection_kg=added,
                source_1_inferred_injection_kg=load + delta - residual - added,
                source_1_observed_flow_kg_s=dict(min=min(source_1_flows), max=max(source_1_flows),
                                                final=source_1_flows[-1]),
                stock_change_kg=delta, signed_balance_kg=residual, steps=len(selected),
                minimum_nodal_pressure=dict(margin_pa=margin, node=node, time_s=time),
                minimum_edge_end_flow=dict(margin_kg_s=end_margin, edge=edge, field=endpoint, time_s=time_flow),
                minimum_stock=dict(value_kg=lowest_stock["linepack_kg"], time_s=lowest_stock["time_s"]),
                station_samples_with_limit_violations=sum(bool(r["violated_limits"]) for _, _, r in collection),
                minimum_station_margin=min((m["value_si"] for _, _, r in collection for m in r["margins"]
                                            if m["unit"] == "kilogram_per_second"), default=None))


def pipe_coverage(result, pipes):
    """Les extrema du moteur couvrent aussi les points internes des conduites."""
    extrema = result["summary"]["accepted"]
    steps = result["accepted_step_count"]
    pressure = extrema["pipe_pressure_pa_abs"]
    flow = extrema["pipe_flow_kg_s"]
    require(pressure["coverage"]["complete"] == flow["coverage"]["complete"] == steps
            and len(pipes) == 141, "Couverture des conduites incomplète")
    pressure_margin = min(e["pressure_max_pa_abs"] for e in pipes) - pressure["max"]["value"]
    flow_margin = min(flow["min"]["value"] - max(e["mass_flow_bounds_kg_s"]["min"] for e in pipes),
                      min(e["mass_flow_bounds_kg_s"]["max"] for e in pipes) - flow["max"]["value"])
    return dict(pressure_margin_pa=pressure_margin, flow_margin_kg_s=flow_margin,
                pressure=pressure, flow=flow)


def main(cli, output):
    start = perf_counter()
    report = read(output / "resultats.json")
    provenance = report["provenance"]
    for name, key in (("r10-53.json", "base_file_sha256"), ("net135.json", "network_file_sha256"),
                      ("r10-53-out.json", "base_output_sha256"), ("fast", "engine_sha256")):
        require(sha256(cli / name) == provenance[key], name)
    base, network, base_result = (read(cli / name) for name in ("r10-53.json", "net135.json", "r10-53-out.json"))
    nodes = {n["id"]: n["pressure_bounds_pa_abs"] for n in network["network"]["nodes"]}
    edges = {e["id"]: e["mass_flow_bounds_kg_s"] for e in network["network"]["edges"]}
    pipes = [e for e in network["network"]["edges"] if e["kind"] == "pipe"]
    source_ends = [(e["id"], field, sign) for e in network["network"]["edges"]
                   for side, field, sign in (("from", "inlet_mass_flow_kg_s", 1),
                                              ("to", "outlet_mass_flow_kg_s", -1))
                   if e[side] == "source_1"]
    selection = report["selected"]
    candidate = variant(base, selection["amplitude_kg_s"], selection["sources"], selection["shape"])
    entries = [(r["name"], variant(base, r["amplitude_kg_s"], r["nodes"],
                                   PLATEAU if r["family"] == "plateau" else TRIANGLE), r)
               for r in report["trials"]]
    entries.extend((name, request, report["runs"][label]) for name, request, label in (
        ("retenu", candidate, "adaptive"), ("fixe150", fixed(candidate, 150), "fixed150"),
        ("fixe75", fixed(candidate, 75), "fixed75"), ("deux-jours", repeat(candidate), "replay"),
        ("equilibre", equilibrium_probe(base), "probe")))
    initial = report["baseline"]["initial_stock_kg"]
    base_budget = quantities(0, DAY, mass_profiles(base["request"]), base_result["result"],
                             initial, nodes, edges, source_ends)
    budgets = {"temoin": [base_budget]}
    pipe_margins = {"temoin": pipe_coverage(base_result["result"], pipes)}
    terminal = {}
    probe_stability = {}
    calibrated_result = None
    for name, expected, record in entries:
        input_path, output_path = (output / f"{name}-{kind}.json" for kind in ("in", "out"))
        require(sha256(input_path) == record["input_sha256"] and sha256(output_path) == record["output_sha256"], name)
        document, response = read(input_path), read(output_path)
        require(document == expected, f"Entrée différente : {name}")
        if name in (report["trials"][-1]["name"], "retenu"):
            response["result"].pop("run_id")
            if name == "retenu":
                require(response == calibrated_result, "Trajectoire adaptative différente au second passage")
            else:
                calibrated_result = response
        summary = review(document, network, response)
        require(all(summary[key] == record[key] for key in summary), f"Relevé différent : {name}")
        if record["steps"]:
            pipe_margins[name] = pipe_coverage(response["result"], pipes)
        request = document["request"]
        duration = request["duration_s"]
        rows = response["result"]["accepted_steps"]
        terminal[name] = {r["time_s"]: r for r in rows if r["time_s"] in (DAY, 2 * DAY, duration)}
        if name == "equilibre":
            probe_stability = {key: max(difference(r, rows[-1], key)["absolute"] for r in rows)
                               for key in FIELDS}
        if duration % DAY or not record["complete"]:
            continue
        profiles = mass_profiles(request)
        daily = [quantities(t, t + DAY, profiles, response["result"], initial, nodes, edges, source_ends)
                 for t in range(0, duration, DAY)]
        require(all(isclose(day["delivered_kg"], base_budget["delivered_kg"], abs_tol=1e-6, rel_tol=0)
                    for day in daily), f"Masse livrée différente : {name}")
        require(isclose(fsum(day["signed_balance_kg"] for day in daily), record["final_balance_kg"],
                        abs_tol=1e-9, rel_tol=0), f"Bilan journalier différent : {name}")
        budgets[name] = daily
    equilibrium = terminal["equilibre"][3600]
    endpoints = terminal["deux-jours"]
    differences = {}
    for label, left, right in (
        ("24h_vs_equilibre", endpoints.get(DAY), equilibrium),
        ("48h_vs_equilibre", endpoints.get(2 * DAY), equilibrium),
        ("48h_vs_24h", endpoints.get(2 * DAY), endpoints.get(DAY)),
    ):
        if left is not None and right is not None:
            differences[label] = {key: difference(left, right, key) for key in FIELDS}
    dump(output / "controle.json", dict(budgets=budgets, pipe_margins=pipe_margins, probe_stability=probe_stability,
                                       terminal_differences=differences, audit_seconds=perf_counter() - start))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    main(args.cli, args.output)
