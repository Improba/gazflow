#!/usr/bin/env python3
"""Vérifie le corpus A02 hors ligne ou rejoue la campagne sur une API jetable."""

import argparse
import csv
from dataclasses import dataclass
from hashlib import sha256
import json
import math
from pathlib import Path
import re
import sys
from urllib.error import HTTPError, URLError
from urllib.parse import urlsplit
from urllib.request import Request, urlopen
from xml.etree import ElementTree

CORPUS = Path(__file__).resolve().parents[1] / "docs/testing/corpus/synthetic/odre"
DAY = 86400
HOUR = 3600
HOURS = list(range(HOUR, DAY + 1, HOUR))
AVERAGE = 12
P_INLET = 5_000_000
TEMPERATURE = 288.15
GAS_CONSTANT = 518
PIPE = {"length": ("m", 20000), "diameter": ("m", 0.4), "roughness": ("m", 0.00001)}
SOURCE_UNITS = {
    "energie_horaire": "MWh PCS (0 °C)", "energie_journaliere": "MWh PCS (0 °C)",
    "temps_rebase": "s", "facteur": "1", "demande_fictive": "kg/s",
}
ORACLE_UNITS = {"pression": "Pa absolus", "debit": "kg/s", "temps": "s"}
API_UNITS = {"pressure": "Pa", "pressure_basis": "absolute", "mass_flow": "kg/s"}
PROFILE_COLUMNS = [
    "cas", "serie", "operateur", "date_source", "colonne_horaire", "t_s",
    "energie_horaire_mwh_pcs", "total_jour_publie_mwh_pcs", "facteur",
]
GRID = [(120, 1000), (60, 1000), (30, 1000), (60, 500), (60, 250)]


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sha(path):
    return sha256(path.read_bytes()).hexdigest()


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8"))


def finite_number(value):
    return type(value) in (float, int) and math.isfinite(value)


def analytical_pressure(flow):
    """Intégrale stationnaire de la conduite horizontale isotherme sans convection."""
    length, diameter, roughness = (v for _, v in PIPE.values())
    area = math.pi * diameter**2 / 4
    friction = (2 * math.log10(3.7 * diameter / roughness))**-2
    loss = friction * (length / diameter) * GAS_CONSTANT * TEMPERATURE * flow * abs(flow) / area**2
    return math.sqrt(P_INLET**2 - loss)


def validate_pipe(path):
    network = ElementTree.parse(path).getroot()
    pipe = network.find("./{*}connections/{*}pipe")
    require(pipe is not None and pipe.attrib == {"id": "tube", "from": "amont", "to": "aval"},
            "Topologie de la conduite fictive inattendue")
    for field, (unit, expected) in PIPE.items():
        element = pipe.find(f"{{*}}{field}")
        require(element is not None and element.attrib["unit"] == unit,
                f"Unité de conduite inattendue pour {field} ({unit} attendu)")
        require(float(element.attrib["value"]) == expected, f"Valeur de conduite altérée pour {field}")
    for node in ("source", "sink"):
        height = network.find(f"./{{*}}nodes/{{*}}{node}/{{*}}height")
        require(height is not None and height.attrib["unit"] == "m" and float(height.attrib["value"]) == 0,
                f"La conduite doit rester horizontale ({node})")


def load_profiles(path, manifest):
    with path.open(encoding="utf-8", newline="") as stream:
        reader = csv.DictReader(stream)
        require(reader.fieldnames == PROFILE_COLUMNS, "Colonnes ou unités inattendues dans profils.csv")
        records = list(reader)
    profiles = {}
    totals = {}
    metadata = manifest["profils"]
    require(set(metadata) == {"hiver", "ete", "rampe"}, "Trois profils ODRÉ attendus")
    for tag, profile in metadata.items():
        source = manifest["sources"][profile["serie"]]
        rows = [row for row in records if row["cas"] == tag]
        require(len(rows) == 24, f"{tag}: 24 valeurs sources requises")
        energies = []
        factors = []
        published_totals = set()
        for hour, row in enumerate(rows):
            source_hour = (hour + source["heure_initiale"]) % 24
            suffix = "_00" if profile["serie"] == "distribution" else "_00_00"
            require(
                row["serie"] == profile["serie"] and row["date_source"] == profile["date_source"]
                and row["operateur"] == source["operateur"]
                and row["colonne_horaire"] == f"{source_hour:02}{suffix}" and int(row["t_s"]) == hour * HOUR,
                f"{tag}, heure {hour}: provenance ou horloge incohérente",
            )
            energies.append(float(row["energie_horaire_mwh_pcs"]))
            factors.append(float(row["facteur"]))
            published_totals.add(float(row["total_jour_publie_mwh_pcs"]))
        require(len(published_totals) == 1, f"{tag}: totaux journaliers incohérents")
        published = published_totals.pop()
        require(finite_number(published) and published > 0, f"{tag}: total publié invalide")
        require(all(finite_number(e) and e >= 0 for e in energies), f"{tag}: énergie invalide")
        total = math.fsum(energies)
        require(total > 0, f"{tag}: somme horaire nulle")
        for hour, (energy, factor) in enumerate(zip(energies, factors)):
            require(math.isclose(factor, 24 * energy / total, abs_tol=1e-14, rel_tol=0),
                    f"{tag}, heure {hour}: facteur de normalisation altéré")
        profiles[tag] = [-AVERAGE * factor for factor in factors]
        totals[tag] = {"somme_horaire_mwh_pcs": total, "total_publie_mwh_pcs": published,
                       "ecart_mwh_pcs": total - published}
    require(len(records) == 72, "72 valeurs ODRÉ attendues")
    return profiles, totals


def load_corpus():
    path = CORPUS / "manifest.json"
    manifest = read_json(path)
    require(manifest["version"] == 1, "Version de manifeste A02 inconnue")
    require(manifest["unites"] == SOURCE_UNITS, "Unités ODRÉ ou unités de conversion inattendues")
    require(manifest["fuseau_source"] == "Europe/Paris"
            and manifest["demande_moyenne_fictive_kg_s"] == AVERAGE, "Hypothèses de conversion inattendues")
    require(set(manifest["fichiers_sha256"]) == {"profils.csv", "conduite.net", "attendus.json"},
            "Inventaire des empreintes incomplet")
    for name, expected in manifest["fichiers_sha256"].items():
        require(sha(CORPUS / name) == expected, f"SHA-256 altéré pour {name}")
    validate_pipe(CORPUS / "conduite.net")
    profiles, totals = load_profiles(CORPUS / "profils.csv", manifest)
    oracle = read_json(CORPUS / "attendus.json")
    require(oracle["unites"] == ORACLE_UNITS, "Unités des attentes analytiques inattendues")
    regimes = oracle["conduites"]
    require([case["debit_kg_s"] for case in regimes] == [0, 6, 12, 18], "Quatre débits constants attendus")
    for case in regimes:
        require(case["pression_amont_pa"] == P_INLET and case["duree_s"] == 600
                and case["erreur_p_max_pa"] == 0.01 and case["erreur_debit_max_kg_s"] == 1e-6,
                "Conditions ou seuils analytiques altérés")
        require(abs(analytical_pressure(case["debit_kg_s"]) - case["pression_aval_pa"]) <= 1e-8,
                f"Pression analytique altérée à {case['debit_kg_s']} kg/s")
    for injections in profiles.values():
        day_profile(injections, "step")
        day_profile(injections, "linear")
    return manifest, profiles, totals, regimes


def day_profile(injections, interpolation):
    points = list(zip(range(0, DAY, HOUR), injections, strict=True))
    if interpolation == "linear":
        ramps = [points[0]]
        for (_, before), (time, after) in zip(points, points[1:]):
            ramps.extend([(time - 300, before), (time + 300, after)])
        points = ramps
    points.append((DAY, injections[-1]))
    mass = math.fsum(
        (end - start) * (a if interpolation == "step" else (a + b) / 2)
        for (start, a), (end, b) in zip(points, points[1:])
    )
    require(abs(mass + AVERAGE * DAY) <= 1e-6, "Masse prescrite non conservée sur la journée")
    # Le dernier palier est maintenu par l'API jusqu'à la fin, sans rupture à t = 24 h.
    return points[:-1] if interpolation == "step" else points


@dataclass(frozen=True)
class Case:
    profile: str
    dt: float
    dx: int
    integrator: str = "implicit_euler"
    interpolation: str = "step"

    @property
    def name(self):
        return f"{self.profile}-{self.dt:g}s-{self.dx}m-{self.integrator}-{self.interpolation}"

    @property
    def paired(self):
        return (self.dt, self.dx) == (60, 1000)


def campaign_cases():
    return (
        [Case("hiver", dt, dx) for dt, dx in GRID]
        + [Case("ete", 60, 1000)]
        + [Case("rampe", dt, dx) for dt, dx in GRID + [(15, 1000), (7.5, 1000)]]
        + [Case("rampe", dt, 1000, "tr_bdf2") for dt in (60, 15, 7.5)]
        + [Case("rampe", dt, 1000, interpolation="linear") for dt in (60, 15, 7.5)]
    )


def study_request(network, case, points, duration, output_times):
    return {
        "network_id": network, "duration_s": duration, "delivery": "batch",
        "model_options": {"eos": "ideal_gas", "friction": "nikuradse",
                          "convective_term": False, "pipe_storage": "isothermal"},
        "solver_options": {
            "integrator": case.integrator, "step_control": {"adaptive": False, "max_seconds": case.dt},
        },
        "closure": {
            "temperature_k": TEMPERATURE, "mole_fractions": {"CH4": 1.0}, "max_cell_length_m": case.dx,
            "eos": {"model": "ideal_gas", "cp_j_kg_k": 2200, "specific_gas_constant_j_kg_k": GAS_CONSTANT},
        },
        "initial": {"method": "steady", "conditions": {
            "pressure_pa_abs": {"amont": P_INLET}, "mass_injection_kg_s": {"aval": points[0][1]},
        }},
        "boundary_profiles": {"mass_injection_kg_s": {"aval": {
            "interpolation": case.interpolation, "points": [
                {"time_s": time, "value": injection} for time, injection in points
            ],
        }}},
        "output_times_s": output_times, "output_mode": "all_steps",
    }


def post(api, route, payload, mime="application/json"):
    if isinstance(payload, dict):
        payload = json.dumps(payload, allow_nan=False).encode()
    request = Request(api + route, data=payload, headers={"Content-Type": mime})
    try:
        with urlopen(request, timeout=600) as response:
            return json.load(response)
    except HTTPError as exc:
        raise ValueError(f"{route}: HTTP {exc.code}, {exc.read(1024).decode(errors='replace')}") from exc


def upload_pipe(api):
    boundary = "gazflow-essai-odre-2026"
    parts = [("format", b"gaslib"), ("atmosphere_pa_abs", b"101325"),
             ("net", (CORPUS / "conduite.net").read_bytes())]
    body = b"".join(
        f'--{boundary}\r\nContent-Disposition: form-data; name="{name}"\r\n\r\n'.encode() + data + b"\r\n"
        for name, data in parts
    ) + f"--{boundary}--\r\n".encode()
    imported = post(api, "/networks/import", body, f"multipart/form-data; boundary={boundary}")
    return imported["document"]["network_id"]


def check_run(result, request):
    require(result["status"] == "converged",
            f"{result['status']} à {result.get('last_accepted_time_s')} s. {result.get('reason')}")
    require(all(result["units"].get(name) == unit for name, unit in API_UNITS.items()),
            "Unités de la réponse API inattendues (Pa absolus et kg/s requis)")
    require(result["output_mode"] == request["output_mode"], "Mode de sortie API inattendu")
    require(result["model_stamp"], "Estampille absente de la réponse API")
    # This checker is also used by the independent station demonstration.
    storage = request.get("model_options", {}).get("pipe_storage")
    if storage is not None:
        require(result["model_stamp"]["model_options"].get("pipe_storage") == storage,
                "The reported pipe storage law differs from the request")
    require(result["mesh"]["max_cell_length_m"] == request["closure"]["max_cell_length_m"],
            "Maille de calcul inattendue")
    steps = result["accepted_steps"]
    times = [step["time_s"] for step in steps]
    duration = request["duration_s"]
    require(times and times[-1] == duration and result["last_accepted_time_s"] == duration,
            "Série vide ou incomplète")
    require(all(finite_number(t) for t in times) and times[0] > 0
            and all(a < b for a, b in zip(times, times[1:])), "Instants de sortie invalides")
    count = result["accepted_step_count"]
    if request["output_mode"] == "all_steps":
        dt = request["solver_options"]["step_control"]["max_seconds"]
        require(count == len(steps), "Nombre de pas acceptés incohérent")
        require(all(b - a <= dt + 1e-8 for a, b in zip([0] + times, times)), "Pas maximal dépassé")
    else:
        require(count > len(steps) and times == request["output_times_s"], "Sorties réduites incomplètes")
    return steps


def pressure(step):
    value = step["pressure_pa_abs"]["aval"]
    require(finite_number(value) and value > 0, "Pression aval non valide")
    return value


def check_regime(case, steps):
    require([step["time_s"] for step in steps] == list(range(60, case["duree_s"] + 1, 60)),
            "Dix pas analytiques imposés, de 60 s à 600 s, attendus")
    p_error = max(abs(pressure(step) - case["pression_aval_pa"]) for step in steps)
    flow_errors = {}
    for side in ("inlet", "outlet"):
        flows = [step[f"{side}_mass_flow_kg_s"]["tube"] for step in steps]
        require(all(finite_number(flow) for flow in flows), f"Débit {side} non fini")
        flow_errors[side] = max(abs(flow - case["debit_kg_s"]) for flow in flows)
    require(p_error <= case["erreur_p_max_pa"], f"Pression aval hors tolérance ({p_error:g} Pa)")
    require(max(flow_errors.values()) <= case["erreur_debit_max_kg_s"],
            f"Débit hors tolérance ({flow_errors})")
    return {"pression_aval_ecart_max_pa": p_error, "debit_ecart_max_kg_s": flow_errors,
            "times_s": [step["time_s"] for step in steps],
            "pressure_pa_abs": [pressure(step) for step in steps],
            "inlet_mass_flow_kg_s": [step["inlet_mass_flow_kg_s"]["tube"] for step in steps]}


def match_pair(full, reduced, hourly):
    for key in ("model_stamp", "accepted_step_count", "last_accepted_time_s"):
        require(full[key] == reduced[key], f"Les deux restitutions diffèrent pour {key}")
    require(hourly == reduced["accepted_steps"], "Les états aux heures communes diffèrent")
    summary = full.get("summary")
    require(summary and summary == reduced.get("summary"),
            "Les résumés intégraux sont absents ou diffèrent")
    require(summary["accepted_steps"] == len(full["accepted_steps"])
            and summary["last_accepted_time_s"] == full["last_accepted_time_s"],
            "Couverture incomplète du résumé intégral")
    pressures = [(p, step["time_s"]) for step in full["accepted_steps"]
                 for p in step["pressure_pa_abs"].values()]
    bounds = summary["accepted"]["node_pressure_pa_abs"]
    for field, op in (("min", min), ("max", max)):
        value, time_s = op(pressures, key=lambda x: x[0])
        require((bounds[field]["value"], bounds[field]["time_s"]) == (value, time_s),
                "Extremum du résumé différent de la trajectoire intégrale")


def report_steps(steps, hourly):
    pressures = list(map(pressure, steps))
    hourly_pressures = list(map(pressure, hourly))
    maximum = max(pressures)
    minimum = min(pressures)
    residuals = [step["linepack_balance_error_kg"] for step in steps]
    return {
        "maximum": {"pression_pa_abs": maximum, "temps_s": steps[pressures.index(maximum)]["time_s"]},
        "minimum": {"pression_pa_abs": minimum, "temps_s": steps[pressures.index(minimum)]["time_s"]},
        "maximum_horaire_pa_abs": max(hourly_pressures), "minimum_horaire_pa_abs": min(hourly_pressures),
        "defaut_stock_signe_kg": math.fsum(residuals),
        "defaut_stock_absolu_kg": math.fsum(map(abs, residuals)),
        "stock_final_kg": steps[-1]["linepack_kg"],
    }


def missed_peak(metrics):
    maximum = metrics["maximum"]
    gap = maximum["pression_pa_abs"] - metrics["maximum_horaire_pa_abs"]
    require(maximum["temps_s"] not in HOURS and gap > 0,
            "Centrales, Euler, paliers, 60 s et 1 000 m : aucun maximum interhoraire manqué")
    return gap


def run_info(result):
    return {key: result[key] for key in (
        "run_id", "status", "model_stamp", "accepted_step_count", "last_accepted_time_s",
    )}


def run_campaign(api, revision, profiles, regimes):
    network = upload_pipe(api)
    runs = {"revision_gazflow_declaree": revision, "regimes": [], "profils": {}}
    for regime in regimes:
        flow, duration = regime["debit_kg_s"], regime["duree_s"]
        print(f"Régime constant de {flow:g} kg/s", flush=True)
        request = study_request(network, Case("constant", 60, 1000), [(0, -flow)], duration, [])
        result = post(api, "/simulate/transient", request)
        metrics = check_regime(regime, check_run(result, request))
        runs["regimes"].append({"debit_kg_s": flow, **run_info(result), **metrics})
    for case in campaign_cases():
        print(case.name, flush=True)
        points = day_profile(profiles[case.profile], case.interpolation)
        request = study_request(network, case, points, DAY, HOURS)
        full = post(api, "/simulate/transient", request)
        steps = check_run(full, request)
        hourly = [step for step in steps if step["time_s"] in HOURS]
        require([step["time_s"] for step in hourly] == HOURS, "Couverture horaire incomplète")
        initial_error = abs(pressure(steps[0]) - analytical_pressure(-points[0][1]))
        require(initial_error < 0.01, f"Premier état accepté incohérent avec l'équilibre ({initial_error:g} Pa)")
        metrics = report_steps(steps, hourly)
        row = {**run_info(full), **metrics, "premier_pas_ecart_stationnaire_pa": initial_error,
               "reductions_du_pas": len(full.get("step_reductions", [])), "etats_horaires": hourly}
        if case.paired:
            reduced_request = {**request, "output_mode": "requested"}
            reduced = post(api, "/simulate/transient", reduced_request)
            check_run(reduced, reduced_request)
            match_pair(full, reduced, hourly)
            row["paire"] = {**run_info(reduced), "egalite_horaire": True,
                            "resume_integral_verifie": "summary" in full}
        if case == Case("rampe", 60, 1000):
            row["ecart_pic_manque_pa"] = missed_peak(metrics)
        runs["profils"][case.name] = row
    runs["trajectoires_completes"] = len(runs["profils"])
    runs["paires_reduites"] = sum("paire" in result for result in runs["profils"].values())
    require((runs["trajectoires_completes"], runs["paires_reduites"]) == (19, 5),
            "Campagne ODRÉ incomplète")
    return runs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--api", help="Active la campagne complète sur l'API v2 jetable locale")
    parser.add_argument("--engine-revision", help="SHA Git complet du serveur de test")
    parser.add_argument("--output", type=Path, help="Fichier JSON de preuve de la campagne complète")
    args = parser.parse_args()
    if args.api:
        endpoint = urlsplit(args.api)
        if (endpoint.scheme != "http" or endpoint.hostname not in {"127.0.0.1", "localhost"}
                or endpoint.username is not None or endpoint.password is not None
                or endpoint.path.rstrip("/") != "/api/v2" or endpoint.query or endpoint.fragment):
            parser.error("--api doit viser http://127.0.0.1:<port>/api/v2 sur une base jetable")
        if not (args.output and re.fullmatch(r"[a-f0-9]{40}", args.engine_revision or "")):
            parser.error("--api requiert --output et --engine-revision (SHA Git complet)")
        if args.output.resolve().is_relative_to(CORPUS.resolve()):
            parser.error("Écrire le rapport en dehors du corpus figé")
    elif args.output or args.engine_revision:
        parser.error("--output et --engine-revision accompagnent --api")
    try:
        manifest, profiles, totals, regimes = load_corpus()
        print("Contrôle hors ligne réussi : 72 valeurs ODRÉ, 4 attentes analytiques, 19 + 5 cas préparés.")
        if args.api:
            report = run_campaign(args.api.rstrip("/"), args.engine_revision, profiles, regimes)
            report["corpus_sha256"] = sha(CORPUS / "manifest.json")
            report["fichiers_sha256"] = manifest["fichiers_sha256"]
            report["energie_source"] = totals
            args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2, allow_nan=False) + "\n",
                                   encoding="utf-8")
            print("Campagne réussie : 4 régimes, 19 trajectoires et 5 paires à sorties réduites.")
    except (OSError, URLError, ValueError, TypeError, KeyError) as exc:
        print(f"A02 : {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
