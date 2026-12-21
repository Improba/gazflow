"""Confirmer le candidat à 900 s adaptatifs, avec les tolérances et l'amplitude inchangées."""

import argparse
from pathlib import Path
from time import perf_counter

from stock import DEFICIT_TOLERANCE, compare, dump, read, require, review, run, sha256


def main(cli, output, engine):
    start = perf_counter()
    report = read(output / "resultats.json")
    document = read(output / "retenu-in.json")
    reference = output / "fixe75-out.json"
    require(report["runs"]["adaptive"]["input_sha256"] == sha256(output / "retenu-in.json")
            and report["runs"]["fixed75"]["output_sha256"] == sha256(reference)
            and report["provenance"]["engine_sha256"] == sha256(engine), "Entrée de contrôle différente")
    step = document["request"]["solver_options"]["step_control"]
    require(step["adaptive"] and step["max_seconds"] == 1800, "Plafond adaptatif initial inattendu")
    step["max_seconds"] = 900
    response, meta = run(engine, output, "adaptatif900", document)
    observed = review(document, read(cli / "net135.json"), response)
    rows = response["result"]["accepted_steps"]
    fine = read(reference)["result"]["accepted_steps"]
    require(observed["initial_stock_kg"] == report["baseline"]["initial_stock_kg"], "Stock initial différent")
    b13 = compare(rows, fine, 1) if observed["complete"] else None
    summary = response["result"]["summary"]["accepted"]
    dump(output / "plafond900.json", dict(
        run={**observed, **meta}, b13=b13,
        restoration_met=observed["admissible"] and abs(observed["delta_stock_kg"]) <= DEFICIT_TOLERANCE,
        minimum_stock_gap_kg=observed["min_stock"]["value"] - report["runs"]["fixed75"]["min_stock"]["value"],
        pipes={field: summary[field] for field in ("pipe_pressure_pa_abs", "pipe_flow_kg_s")},
        elapsed_seconds=perf_counter() - start,
    ))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("engine", type=Path)
    args = parser.parse_args()
    main(args.cli, args.output, args.engine.resolve())
