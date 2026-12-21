"""Contrôler la conformité des entrées, des débits et des bilans du pilotage."""

import argparse
from math import isclose
from pathlib import Path
from time import perf_counter

from piloter import programme
from relire import quantities
from stock import DAY, FIELDS, difference, dump, mass_profiles, read, require, sha256


def main(cli, proofs, output):
    start = perf_counter()
    pilotage = read(output / "pilotage.json")
    reports = read(proofs / "resultats.json")
    selected = read(proofs / "retenu-in.json")
    selection = reports["selected"]
    sources, shape = (selection[k] for k in ("sources", "shape"))
    network = read(cli / "net135.json")["network"]
    nodes = {n["id"]: n["pressure_bounds_pa_abs"] for n in network["nodes"]}
    edges = {e["id"]: e["mass_flow_bounds_kg_s"] for e in network["edges"]}
    source_ends = [(e["id"], field, sign) for e in network["edges"]
                   for side, field, sign in (("from", "inlet_mass_flow_kg_s", 1),
                                              ("to", "outlet_mass_flow_kg_s", -1)) if e[side] == "source_1"]
    load = read(proofs / "controle.json")["budgets"]["temoin"][0]["delivered_kg"]
    equilibrium = read(proofs / "equilibre-out.json")["result"]["accepted_steps"][-1]
    checks = {}
    for case in pilotage["attempts"]:
        name = case["label"]
        inputs = output / f"{name}-in.json"
        raw = output / f"{name}-out.json"
        require((sha256(inputs), sha256(raw)) == (case["run"]["input_sha256"], case["run"]["output_sha256"]),
                f"Empreinte changée : {name}")
        document = read(inputs)
        require(document == programme(selected, case["amplitudes_kg_s"], sources, shape, case["ceiling_s"]),
                f"Entrée modifiée : {name}")
        result = read(raw)["result"]
        initial = case["run"]["initial_stock_kg"]
        daily = []
        prior = equilibrium
        ends = {r["time_s"]: r for r in result["accepted_steps"] if r["time_s"] % DAY == 0}
        for day in case["days"]:
            end = day["day"] * DAY
            measured = quantities(end - DAY, end, mass_profiles(document["request"]),
                                  result, initial, nodes, edges, source_ends)
            require(isclose(measured["delivered_kg"], load, abs_tol=1e-6, rel_tol=0), f"Service modifié : {name}")
            same = (measured["stock_change_kg"] == day["stock_vs_previous_kg"]
                    and measured["minimum_nodal_pressure"]["margin_pa"] == day["pressure_margin_pa"]
                    and measured["signed_balance_kg"] == day["balance_kg"])
            require(same, f"Résultat différent : {name}")
            require(not case["target_met"] or measured["minimum_edge_end_flow"]["margin_kg_s"] >= 0,
                    f"Débit hors bornes : {name}")
            measured["terminal_vs_previous"] = {key: difference(ends[end], prior, key) for key in FIELDS}
            measured["terminal_vs_equilibrium"] = {key: difference(ends[end], equilibrium, key) for key in FIELDS}
            prior = ends[end]
            daily.append(measured)
        checks[name] = daily
    dump(output / "controle-pilotage.json", dict(tours=checks, elapsed_seconds=perf_counter() - start))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("proofs", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    main(args.cli, args.proofs, args.output)
