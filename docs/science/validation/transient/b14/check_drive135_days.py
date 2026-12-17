"""Trois journées sur la copie synthétique du 135, sans verdict sur les cas publics."""
import argparse
import json
import math
from pathlib import Path
import re
import sys

from check_active_day import compare, finite, reasons
from check_screen135 import drive_proof, parse, select, verify_drive
from inputs135 import require, unique


PUBLIC = "8ad00a5844050f5a129b01439edeba835d613c2f136888bf4afab5a3fa87d4b5"
DERIVED = "d175a3627b57001d9939069f8e18b92194fbf4474a39fadf0d8b35b49e373353"
MARK = "B14-DERIVED135"
CS = "compressorStation_2"


def screening(path):
    lines = path.read_text(encoding="utf-8").splitlines()
    require(drive_proof(lines) == (PUBLIC, DERIVED), "Mauvaise paire de réseaux")
    records = parse(lines, drive=True)
    require(select(records, pressure=True) == 11, "Les quatre équilibres à froid du candidat 11 sont requis")
    return records


def identity(row):
    require(row["size"] == 135 and row["campaign"] == MARK
            and row["candidate_id"] == "synthetic-CS2-11" and row["active"] == [CS]
            and row["public_sha256"] == PUBLIC and row["network_sha256"] == DERIVED
            and row["drive_2_coefficients"] == [0, 3, 0] and row["mesh_m"] == 2000
            and re.fullmatch("[a-f0-9]{64}", row["plan_sha256"]), "Provenance du cas dérivé")
    if "error" in row:
        require(not row["ledger"], "Observations malgré un refus de préparation")
        return
    stamp = row["stamp"]
    require(stamp["network_sha256"] == DERIVED and stamp["boundaries_sha256"] == row["plan_sha256"],
            "Mauvaise empreinte du calcul")
    model, solver = stamp["model_options"], stamp["solver_options"]
    step = solver["step_control"]
    require(model["eos"] == "ideal_gas" and model["friction"] == "nikuradse"
            and not any(model[k] for k in ("thermal", "quality", "convective_term"))
            and solver["integrator"] == "tr_bdf2" and step["adaptive"] is False
            and step["max_seconds"] == 300 and solver["relative_tolerance"] == 1e-8
            and solver["continuity_tolerance"] == 1e-12, "Modèle ou résolution modifiés")


def sink_rate(t, variant):
    def knot(h):
        wave = math.sin(math.tau * h / 24)
        return 1 + .01 * wave + (.02 * max(wave, 0) if variant == "peak" else 0)

    h = int(t // 3600)
    w = t / 3600 - h
    return .4 * 40000 * .785 / 3600 * ((1 - w) * knot(h) + w * knot(h + 1))


def near(actual, expected, tolerance=1e-6):
    return finite(actual) and abs(actual - expected) <= tolerance


def check_point(p, variant, stock0):
    t = p["time_s"]
    require(all(finite(p[k]) for k in ("stock_kg", "boundary_kg", "residual_kg"))
            and p["stock_kg"] > 0
            and near(p["stock_kg"] - stock0 - p["boundary_kg"], p["residual_kg"],
                     1e-7 + 1e-10 * stock0), f"Stock ou flux intégré à {t} s")
    s1, s2, s3, s4, s5, s6 = p["sources_kg_s"]
    target2 = 0 if variant == "outage" else 49.6
    require(all(near(x, y) for x, y in zip([s1, s2, s3, s5, s6], [28.6, target2, 28., 129.2-target2, 119.6]))
            and finite(s4) and near(p["source_4_pa"], 5e6, 1.), f"Alimentation à {t} s")
    lo, hi = p["sink_range_kg_s"]
    require(p["sink_count"] == 99 and lo <= hi and all(
        near(rate, sink_rate(t, variant), 1e-12) for rate in (lo, hi, p["sink71_kg_s"])
    ), f"Retraits à {t} s")
    verify_drive(p)
    d, m, fuel = p["drive"], p["machine"], p["fuel_kg_s"]
    shaft = m["shaft_power_w"]
    require(p["mode"] == "compression" and p["flow_kg_s"] > 0 and shaft > 0 and fuel > 0
            and d["drive_id"] == "drive_2" and d["net_calorific_value_j_kg"] == 50e6
            and p["fuel_node"] is None and near(d["fuel_kg_s"], fuel)
            and math.isclose(d["shaft_power_w"], shaft, abs_tol=1e-6, rel_tol=1e-9)
            and math.isclose(d["input_power_w"], 3 * shaft, abs_tol=1e-6, rel_tol=1e-9),
            f"Loi synthétique à {t} s")
    if p["equation"] == "setpoint":
        require(near(m["outlet_pressure_pa_abs"], 6.1e6, 1.), f"Refoulement à {t} s")
    # pipe_125 points away from sink_71. Its two port flows can differ in transient mode.
    require(near(-p["pipe125_in_kg_s"], p["sink71_kg_s"] + p["flow_kg_s"] + fuel),
            f"Bilan au nœud sink_71 à {t} s")
    if t == 0:
        require(near(s4, 40 + fuel) and p["boundary_kg"] == p["residual_kg"] == 0,
                "Alimentation ou bilan à l’origine")


def check_ledger(row, screen):
    b, points = row["balance"], row["ledger"]
    require(len(points) == b["accepted_steps"] + 1 and points[0]["time_s"] == 0,
            "État initial ou pas absent")
    initial = points[0]
    require(initial["stock_kg"] == row["initial_kg"] and
            near(initial["flow_kg_s"], screen["flow_kg_s"]) and
            near(initial["fuel_kg_s"], screen["fuel_kg_s"]), "Équilibre initial différent du tri")
    previous = None
    for p in points:
        t = p["time_s"]
        require(finite(t) and t <= 86400 and (previous is None or 0 < t - previous <= 300 + 1e-9),
                "Chronologie des pas")
        check_point(p, row["variant"], initial["stock_kg"])
        previous = t
    if len(points) > 1:
        last = points[-1]
        require(last["time_s"] == b["last_accepted_time_s"] and last["boundary_kg"] == row["boundary_kg"]
                and last["residual_kg"] == row["residual_kg"]
                and near(last["stock_kg"], row["final_kg"], 1e-10 * last["stock_kg"]),
                "Dernier état non concordant")
        for key, op in (("min", min), ("max", max)):
            expected = op(p["stock_kg"] for p in points[1:])
            require(near(b["accepted"]["linepack_kg"][key]["value"], expected, 1e-10 * expected),
                    "Extrema de stock non concordants")


def read(path, variants):
    rows = []
    with path.open(encoding="utf-8") as log:
        for line in log:
            if re.search(r"\bB14(?:-BIS|-DRIVE)? \{", line):
                raise ValueError("Campagnes mélangées")
            if MARK + " " in line:
                rows.append(json.loads(line.split(MARK + " ", 1)[1], object_pairs_hook=unique))
    require(tuple(row["variant"] for row in rows) == variants, "Périmètre incomplet ou dupliqué")
    for row in rows:
        identity(row)
    return rows


def main(args):
    screen = screening(args.screen)
    variants = [("nominal",)]
    pairs = [args.nominal]
    if args.others:
        pairs.append(args.others)
        variants.append(("peak", "outage"))
    seen = set()
    refused = False
    for (first, replay), names in zip(pairs, variants):
        require(not first.samefile(replay), "Deux journaux distincts requis")
        rows = read(first, names)
        compare(rows, read(replay, names))
        for row in rows:
            require(row["plan_sha256"] not in seen, "Calendrier dupliqué")
            seen.add(row["plan_sha256"])
            variant = row["variant"]
            issues = reasons(row)
            if "error" not in row:
                group = "outage" if variant == "outage" else "nominal"
                check_ledger(row, screen[11, group, 2000, False])
            print(MARK, DERIVED, variant, "refus" if issues else "admis sur la copie", *issues)
            if len(row["ledger"]) > 1:
                pts = row["ledger"]
                print("Fin en s", pts[-1]["time_s"], "stock initial et dernier en kg",
                      row["initial_kg"], row["final_kg"], "flux intégré en kg", row["boundary_kg"],
                      "résidu en kg", row["residual_kg"], "marge en Pa", row["pressure_min_pa"])
                for key in ("flow_kg_s", "fuel_kg_s"):
                    print(key, min(p[key] for p in pts), max(p[key] for p in pts))
            refused |= bool(issues)
        if refused and names == ("nominal",):
            return 1
    return int(refused)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screen", required=True, type=Path)
    parser.add_argument("--nominal", nargs=2, required=True, type=Path)
    parser.add_argument("--others", nargs=2, type=Path)
    try:
        sys.exit(main(parser.parse_args()))
    except (ValueError, KeyError, TypeError, IndexError, OSError, AttributeError) as error:
        print(MARK, "preuve incohérente", error, file=sys.stderr)
        sys.exit(2)
