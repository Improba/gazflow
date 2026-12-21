#!/usr/bin/env python3
"""Localiser le défaut de masse sur un journal du banc déjà contrôlé."""
import argparse
from decimal import Decimal as D, localcontext
from hashlib import sha256
import json
from math import fsum
from pathlib import Path
import xml.etree.ElementTree as ET

from decision582 import c12, require

PI = D("3.1415926535897932384626433832795028841971693993751058209749445923078164")


def difference(first, last, volumes):
    """Use exact binary64 endpoint values. Subtract densities before multiplying by volumes."""
    require(first.keys() == last.keys() == volumes.keys(), "conduites manquantes")
    return sum(volumes[k] * sum(D(b["density_kg_m3"]) - D(a["density_kg_m3"])
                                for a, b in zip(first[k], last[k], strict=True)) / 2
               for k in first)


def oracle(path, volumes, report, step):
    digest = sha256()
    flux = ports = reported_net = D(0)
    errors = []
    with path.open("rb") as stream:
        header = stream.readline()
        digest.update(header)
        first = json.loads(header)["pipes"]
        for n in range(1, report["steps"] + 1):
            raw = stream.readline()
            digest.update(raw)
            sample = json.loads(raw)
            require(sample["event"] == "sample" and sample["time_s"] == n * step, "grille")
            errors.append(sample["step_error_kg"])
            flux += sum(D(q) for q in sample["injections"].values() if q) - D(sample["station"]["fuel_kg_s"])
            ports += sum(D(a["mass_flow_kg_s"]) - D(b["mass_flow_kg_s"]) for a, b in sample["pipes"].values())
            reported_net += D(sample["net_kg"])
        digest.update(stream.read())
    require(digest.hexdigest() == report["journal_sha256"] and n * step == 86400, "journal ou durée")
    change = difference(first, sample["pipes"], volumes)
    cells = change - step * ports
    nodes = step * (ports - flux)
    signed = change - step * flux
    return dict(journal_sha256=digest.hexdigest(), solver_kg=report["solver_balance_kg"],
                sum_step_errors_kg=fsum(errors), inventory_change_kg=float(change),
                net_kg=float(step * flux), reported_minus_external_net_kg=float(reported_net - step * flux),
                cell_defect_kg=float(cells), node_defect_kg=float(nodes),
                independent_defect_kg=float(signed), limit_kg=c12.L["absolute_cumulative_solver_balance_kg"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("report", "data", "hold", "candidate"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    report = json.loads(args.report.read_bytes())
    require(report["schema"] == "gazflow-decision582/v1", "rapport")
    # Verify original XML digests before reading literal geometry.
    c12.base.read_xml(args.data)
    xml = ET.parse(args.data / "GasLib-582-v2-20211129.net")
    with localcontext() as ctx:
        ctx.prec = 75
        volumes = {}
        for edge in xml.findall(".//{*}pipe"):
            diameter = D(edge.find("{*}diameter").get("value"))
            length = D(edge.find("{*}length").get("value"))
            volumes[edge.get("id")] = PI * (diameter / 2000) ** 2 * length * 1000
        require(len(volumes) == 278, "géométrie")
        result = {k: oracle(path, volumes, report["runs"][k], report["step_s"])
                  for k, path in (("hold", args.hold), (report["variant"], args.candidate))}
    print(json.dumps(result, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
