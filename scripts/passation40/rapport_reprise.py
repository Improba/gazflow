#!/usr/bin/env python3
"""Confronter le comparatif téléchargé et les trois rejeux à la remise GasLib-40."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import sys
from zipfile import BadZipFile

from alterer import read_archive
from verifier import (NODE, RUN, VARIANTS, comparison, output_times, reference, replay_differences,
                      require, result, sealed_file)


def bound_file(path, expected):
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == expected, f"Empreinte invalide pour {path.name}")
    return raw


def check_side(side, run):
    summary = run["summary"]
    coverage = summary["accepted"]["node_pressure_pa_abs"]["coverage"]
    complete = coverage["complete"]
    require(coverage == {"complete": len(run["accepted_steps"]), "partial": 0, "missing": 0},
            "Couverture de pression incomplète sur ce témoin")
    expected = {key: run[key] for key in ("run_id", "model_stamp", "calendar_origin", "status",
                                          "last_accepted_time_s", "summary")}
    expected.update({"network_sha256": run["model_stamp"]["network_sha256"],
                     "requested_end_s": summary["requested_end_s"], "published_step_count": len(run["accepted_steps"]),
                     "nodal_pressure_coverage": f"Complète · {complete}/{complete}"})
    expected.update({key: run.get(key) for key in ("events", "conditional_monitoring", "initial_equilibrium")})
    require(all(key in side and side[key] == value for key, value in expected.items())
            and side.get("reason") == run.get("reason"), "Face du rapport différente du rejeu archivé")


def check_comparative(report, left, right):
    check_side(report["reference"], left)
    check_side(report["variant"], right)
    differences = report["input_differences"]
    require(differences is None or isinstance(differences, list) and all(isinstance(s, str) for s in differences),
            "Description des différences d’entrée incohérente")
    expected = comparison(left, right)
    worst = expected["comparaison_temps_s"]
    require(worst is not None, "Aucun instant de pression commun")
    p, q = (next(step["pressure_pa_abs"][NODE] for step in run["accepted_steps"] if step["time_s"] == worst)
            for run in (left, right))
    require(report["pressure_comparison"] == {"node_id": NODE, "common_instant_count": expected["comparaison_points"],
            "maximum_difference": {"time_s": worst, "reference_pa_abs": p, "variant_pa_abs": q,
                                   "variant_minus_reference_pa": q - p, "absolute_difference_pa": abs(q - p)}},
            "Nœud, écart signé ou calendrier du rapport différent des rejeux")
    return report["pressure_comparison"]


def check_upgrade(original, replay, binary, target_revision):
    """Allow only an explicitly identified change of executable and its revision."""
    require(re.fullmatch(r"[a-f0-9]{64}", binary), "SHA-256 cible invalide")
    require(target_revision is None or re.fullmatch(r"[a-f0-9]{40}", target_revision),
            "Révision cible invalide")
    for name in ("network.json", "scenario.json", "calendar.json", "publication.json"):
        require(original[name] == replay[name], f"Migration non comparable pour {name}")
    old = json.loads(original["engine.json"])
    new = json.loads(replay["engine.json"])
    require(new == dict(old, binary_sha256=binary, revision=target_revision),
            "Moteur cible différent du moteur annoncé")


def added_limits(origin, run, network):
    """Reconstruct the only permitted extension of the legacy 40-node summary."""
    require("node_pressure_limits" not in origin["summary"], "La source contient déjà les limites")
    nodes = {n["id"]: n["pressure_bounds_pa_abs"] for n in network["nodes"]}
    require(len(nodes) == 40 and len(run["accepted_steps"]) == 288, "Périmètre du 40 inattendu")
    worst = None
    for step in run["accepted_steps"]:
        values = step["pressure_pa_abs"]
        require(values.keys() == nodes.keys(), "Pressions incomplètes")
        for node, pressure in values.items():
            for side, sign in (("min", 1), ("max", -1)):
                limit = nodes[node][side]
                margin = (pressure - limit) * sign
                require(0 <= margin < float("inf"), "Dépassement ou pression invalide")
                if worst is None or margin < worst["margin_pa"]:
                    worst = dict(bound=side, boundary_pa_abs=limit, margin_pa=margin, node=node,
                                 pressure_pa_abs=pressure, time_s=step["time_s"])
    limits = dict(node_count=40, bounded_nodes=40, minimum=worst,
                  coverage=dict(complete=288, missing=0, partial=0), violated_steps=0)
    # Optional nulls may be omitted by the archive serializer.
    actual = run["summary"]["node_pressure_limits"]
    if "first_violation" in actual:
        limits["first_violation"] = None
    require(actual == limits, "Bilan de pression différent de la relecture des 288 pas")
    return dict(origin, summary=dict(origin["summary"], node_pressure_limits=limits))


def verify(consignes, report_path, control_path, archives, cold, revision, *, binary=None, target_revision=None):
    require(binary is not None or target_revision is None, "Empreinte du moteur cible requise")
    origins, network, pack, previous_ids, same_grid = reference(consignes, report_path, control_path, archives, revision)
    require(same_grid, "Calendriers nominal et pointe différents sur ce témoin")
    proof = json.loads((cold / "reprise.json").read_bytes())
    require((proof["schema_version"], proof["network_sha256"], proof["profile_sha256"])
            == ("gazflow-passation40-cold/v1", network, pack)
            and proof["initial_run_ids"] == [] and proof["studies"].keys() == set(VARIANTS.values()),
            "Catalogue initial ou provenance de reprise incohérents")
    control = json.loads(control_path.read_bytes())["studies"]
    replays = {}
    ids = set()
    for key, name in VARIANTS.items():
        evidence = proof["studies"][name]
        source_zip = control[key]["zip_sha256"]
        require(evidence["source_zip_sha256"] == source_zip, f"{name} : mauvais ZIP transmis")
        original = read_archive(sealed_file(archives, source_zip, ".zip"))
        replay = read_archive(bound_file(cold / (name + ".zip"), evidence["replay_zip_sha256"]))
        if binary is not None:
            check_upgrade(original, replay, binary, target_revision)
        else:
            require(replay == original, f"{name} : réseau, demande, moteur, calendrier ou publication différents dans le ZIP")
        scenario = json.loads(replay["scenario.json"])
        calendar = json.loads(replay["calendar.json"])
        publication = json.loads(replay["publication.json"])
        run = result(bound_file(cold / (name + ".json"), evidence["replay_export_sha256"]), replay=True)
        run_id = run["run_id"]
        require(run_id == evidence["run_id"] and re.fullmatch(RUN, run_id) and run_id not in ids | previous_ids,
                f"{name} : identifiant de rejeu incohérent ou réutilisé")
        ids.add(run_id)
        origin = origins[name]
        if binary is not None:
            origin = added_limits(origin, run, json.loads(replay["network.json"]))
        differences = replay_differences(origin, run)
        require(not differences, f"{name} : champs rejoués différents ({', '.join(differences)})")
        require(run.get("calendar_origin") == {key: scenario[key] for key in ("start_utc", "source")}
                and run["accepted_step_count"] == len(calendar["accepted_times_s"])
                and output_times(run) == publication["times_s"], f"{name} : origine datée ou calendrier incompatibles")
        replays[name] = run
    require(isinstance(proof["final_run_ids"], list) and sorted(proof["final_run_ids"]) == sorted(ids)
            and proof["reopened_run_id"] == replays["indisponibilite"]["run_id"],
            "Catalogue final ou résultat rouvert incohérents")
    comparative = bound_file(cold / "comparatif.json", proof["comparison_sha256"])
    pressure = check_comparative(json.loads(comparative), replays["nominal"], replays["pointe"])
    return {**({"migration": {"binary_sha256": binary, "revision": target_revision}} if binary else {}),
            "scope": "rapport comparatif exporté sur le service de reprise GasLib-40",
            "network_sha256": network, "profile_sha256": pack, "revision": revision,
            "comparison_sha256": proof["comparison_sha256"], "pressure_comparison": pressure,
            "studies": {name: {"source": origins[name]["run_id"], "replay": run["run_id"],
                               "published_steps": len(run["accepted_steps"]), "status": run["status"],
                               "last_accepted_time_s": run["last_accepted_time_s"],
                               "linepack_kg": run["accepted_steps"][-1]["linepack_kg"]}
                        for name, run in replays.items()}}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ("consignes", "rapport", "controle", "archives", "rejeux"):
        parser.add_argument(f"--{flag}", type=Path, required=True)
    parser.add_argument("--revision", help="SHA Git complet du moteur, à omettre uniquement sur le pilote sans SHA")
    parser.add_argument("--moteur-cible-sha256", help="Migration du 40 avec ajout des marges de pression")
    parser.add_argument("--revision-cible", help="SHA Git du moteur cible si embarqué dans le binaire")
    args = parser.parse_args(argv)
    try:
        require(args.revision is None or re.fullmatch(r"[a-f0-9]{40}", args.revision), "Révision de livraison invalide")
        finding = verify(args.consignes, args.rapport, args.controle, args.archives, args.rejeux, args.revision,
                         binary=args.moteur_cible_sha256, target_revision=args.revision_cible)
    except (OSError, ValueError, KeyError, TypeError, AttributeError, BadZipFile) as exc:
        parser.exit(2, f"Preuve de reprise refusée ({exc})\n")
    print(json.dumps(finding, ensure_ascii=False, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
