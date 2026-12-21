"""Mesurer la dérive sur sept jours continus, avec la modulation publiée."""

import argparse
from pathlib import Path
from time import perf_counter

from relire import pipe_coverage, quantities
from stock import DAY, FIELDS, HOURS, compare, difference, dump, mass_profiles, read, repeat, require, review, run, sha256


def main(cli, output, engine):
    start = perf_counter()
    report = read(output / "resultats.json")
    selected = output / "retenu-in.json"
    previous = output / "deux-jours-out.json"
    require(report["runs"]["adaptive"]["input_sha256"] == sha256(selected)
            and report["runs"]["replay"]["output_sha256"] == sha256(previous)
            and report["provenance"]["engine_sha256"] == sha256(engine), "Entrée de contrôle différente")
    document = repeat(read(selected), days=7)
    response, meta = run(engine, output, "sept-jours", document)
    network = read(cli / "net135.json")
    observed = review(document, network, response)
    physical = network["network"]
    nodes = {n["id"]: n["pressure_bounds_pa_abs"] for n in physical["nodes"]}
    edges = {e["id"]: e["mass_flow_bounds_kg_s"] for e in physical["edges"]}
    pipes = [e for e in physical["edges"] if e["kind"] == "pipe"]
    source_ends = [(e["id"], field, sign) for e in physical["edges"]
                   for side, field, sign in (("from", "inlet_mass_flow_kg_s", 1),
                                              ("to", "outlet_mass_flow_kg_s", -1)) if e[side] == "source_1"]
    result = response["result"]
    rows = result["accepted_steps"]
    earlier = read(previous)["result"]["accepted_steps"]
    same_two_day_prefix = [r for r in rows if r["time_s"] <= 2 * DAY] == earlier
    initial = observed["initial_stock_kg"]
    equilibrium = read(output / "equilibre-out.json")["result"]["accepted_steps"][-1]
    profiles = mass_profiles(document["request"])
    previous_day = None
    last = equilibrium
    daily = []
    for day in range(int(observed["last_s"] // DAY)):
        start_day = day * DAY
        end_day = start_day + DAY
        index = {r["time_s"]: r for r in rows if start_day < r["time_s"] <= end_day}
        end = index[end_day]
        pressure = end["pressure_pa_abs"]
        margin, node = min((min(pressure[node] - limits["min"], limits["max"] - pressure[node]), node)
                           for node, limits in nodes.items())
        stats = quantities(start_day, end_day, profiles, result, initial, nodes, edges, source_ends)
        stats.update(day=day + 1, end_pressure_margin=dict(margin_pa=margin, node=node),
                     cumulative_stock_change_kg=end["linepack_kg"] - initial,
                     terminal_vs_previous={key: difference(end, last, key) for key in FIELDS},
                     terminal_vs_equilibrium={key: difference(end, equilibrium, key) for key in FIELDS})
        hourly = [dict(index[start_day + t], time_s=t) for t in HOURS]
        if previous_day is not None:
            stats["maximum_hourly_drift_gaps"] = compare(hourly, previous_day, 1)["gaps"]
        daily.append(stats)
        previous_day = hourly
        last = end
    dump(output / "cycle7.json", dict(run={**observed, **meta}, days=daily,
                                     same_two_day_prefix=same_two_day_prefix,
                                     pipes=pipe_coverage(result, pipes), elapsed_seconds=perf_counter() - start))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("engine", type=Path)
    args = parser.parse_args()
    main(args.cli, args.output, args.engine.resolve())
