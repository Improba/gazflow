"""Tri initial B14-135. Le verdict 24 h reste celui du banc commun."""

import argparse
import json
import math
from pathlib import Path
import re
import sys


def drive_proof(lines):
    proofs = [m.groups() for line in lines if (m := re.search(
        r"B14-ENERGY public=([a-f0-9]{64}) derived=([a-f0-9]{64})$", line))]
    if len(proofs) != 1 or proofs[0][0] == proofs[0][1]:
        raise ValueError("Empreintes du témoin public et du dérivé absentes ou confondues")
    return proofs[0]


def verify_drive(report):
    """Contre-calcul à partir de la machine, une seule unité dans config_1."""
    machine = report["machine"]
    flow, head = machine["mass_flow_kg_s"], machine["head_j_kg"]
    eta, shaft = machine["adiabatic_efficiency"], machine["shaft_power_w"]
    if (machine["machine_id"] != "compressor_2" or not 0 < eta <= 1
            or not math.isclose(flow, report["flow_kg_s"], abs_tol=1e-6, rel_tol=0.)
            or not math.isclose(flow * head / eta, shaft, abs_tol=1e-6, rel_tol=1e-9)
            or not math.isclose(3 * shaft / 50e6, report["fuel_kg_s"], abs_tol=1e-6, rel_tol=0.)):
        raise ValueError("Écart de débit, de puissance ou de combustible sur la copie dérivée")


def parse(lines, pressure=False, drive=False):
    if drive:
        pressure = True
        lines = list(lines)
        _, derived = drive_proof(lines)
    marker = "B14-PRESSURE " if pressure else "B14-SCREEN "
    if drive:
        marker = "B14-DRIVE "
    candidates = range(11, 23) if pressure else range(11)
    records = {}
    for line in lines:
        if marker not in line:
            continue
        row = json.loads(line.split(marker, 1)[1])
        if drive and row.get("network_sha256") != derived:
            raise ValueError("Empreinte de la copie dérivée incohérente")
        key = row["id"], row["variant"], row["mesh_m"], row["warm"]
        if (key in records or row["variant"] not in ("nominal", "outage")
                or type(row["id"]) is not int or row["id"] not in candidates
                or (not pressure and row["original"] is not (row["id"] == 10))
                or row["mesh_m"] not in (None, 2000) or type(row["warm"]) is not bool):
            raise ValueError(f"Essai dupliqué ou inconnu {key}")
        if drive and passed(row["report"]):
            verify_drive(row["report"])
        records[key] = row["report"]
    for variant in ("nominal", "outage"):
        for i in candidates:
            if (i, variant, None, False) not in records:
                raise ValueError(f"Tri incomplet {variant}, candidat {i}")
        if pressure:
            if (11, variant, 2000, False) not in records:
                raise ValueError(f"Témoin en pression absent {variant}")
            continue
        for warm in (False, True):
            if (10, variant, 2000, warm) not in records:
                raise ValueError(f"Témoin initial manquant {variant} warm={warm}")
    return records


def passed(report):
    if not report or report.get("ok") is not True:
        return False
    return ("error" not in report and "reason" not in report and report["mode"] == "compression"
            and report["failures"] == {} and report["limits"] == []
            and all(math.isfinite(x) and x > 0 for x in (
                report["fuel_kg_s"], report["flow_kg_s"], report["machine"]["shaft_power_w"]))
            and math.isfinite(report["pressure_margin"][1][0])
            and report["pressure_margin"][1][0] >= -1)


def select(records, pressure=False):
    # Choix déterministe sur les seules préparations, avant intégration.
    candidates = range(11, 23) if pressure else range(10)
    return next((i for i in candidates
                 if all(passed(records.get((i, variant, mesh, False)))
                        for variant in ("nominal", "outage") for mesh in (None, 2000))), None)


def main(path, pressure, drive=False):
    records = parse(path.read_text(encoding="utf-8").splitlines(), pressure, drive)
    for key, report in records.items():
        i, variant, mesh, warm = key
        detail = "accepté" if passed(report) else str(
            report.get("failures") or report.get("reason") or report.get("error"))
        print(i, variant, mesh or "une maille", "by-pass" if warm else "froid", detail)
    selected = select(records, pressure or drive)
    print("Candidat commun retenu", selected)
    return int(selected is None)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    series = parser.add_mutually_exclusive_group()
    series.add_argument("--pressure", action="store_true")
    series.add_argument("--drive", action="store_true")
    args = parser.parse_args()
    try:
        sys.exit(main(args.log, args.pressure, args.drive))
    except (ValueError, KeyError, TypeError, OSError, AttributeError, IndexError) as err:
        print(f"Journal invalide ({err})", file=sys.stderr)
        sys.exit(2)
