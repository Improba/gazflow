#!/usr/bin/env python3
"""Fige la démo NoVa GasLib-11 et vérifie trois dossiers d'étude transitoire v2."""

import argparse
from collections import Counter
from datetime import datetime
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import runpy
import sys
from urllib.error import HTTPError, URLError
from urllib.parse import quote, urlsplit
from urllib.request import Request, urlopen
from xml.etree import ElementTree
from zipfile import BadZipFile, ZipFile

ROOT = Path(__file__).resolve().parents[1]
NETWORK = "GasLib-11"
DEMOS = {
    "jour": ("nomination_jour", "forced_bypass", "forced_bypass"),
    "pointe": ("nomination_pointe", "default", "in_service"),
}
STATIONS = {"CS01_entry03_N01", "CS02_N04_N05"}
FLOW_TOLERANCE = 1e-6
DENSITY = 0.785
ATMOSPHERE_PA = 101_325
STUDY_MEMBERS = {
    "manifest.json", "network.json", "scenario.json", "engine.json", "calendar.json", "publication.json",
}
TYPE_JSON = "application/json"
TYPE_ZIP = "application/zip"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def encode(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=False, allow_nan=False, separators=(",", ":")).encode("utf-8")


def digest(value):
    return sha256(value).hexdigest()


def read_json(path):
    return json.loads(path.read_bytes())


def write_json(path, value):
    path.write_text(
        json.dumps(value, indent=2, sort_keys=True, ensure_ascii=False, allow_nan=False) + "\n",
        encoding="utf-8",
    )


def api_url(url):
    parsed = urlsplit(url)
    require(parsed.scheme in {"http", "https"} and parsed.netloc and not parsed.query and not parsed.fragment,
            f"URL API invalide : {url}")
    url = url.rstrip("/")
    return url if url.endswith("/api/v2") else url + "/api/v2"


def request(api, route, *, body=None, mime=TYPE_JSON, accept=TYPE_JSON, expected=200):
    if isinstance(body, dict):
        body = encode(body)
    req = Request(api + route, data=body, headers={"Content-Type": mime, "Accept": accept})
    try:
        with urlopen(req, timeout=600) as response:
            status, headers, payload = response.status, response.headers, response.read()
    except HTTPError as exc:
        status, headers, payload = exc.code, exc.headers, exc.read()
    require(status == expected, f"{route} : HTTP {status}, attendu {expected}. {payload[:800]!r}")
    require(headers.get_content_type() == accept,
            f"{route} : type reçu {headers.get_content_type()}, attendu {accept}")
    return headers, json.loads(payload) if accept == TYPE_JSON else payload


def get_json(api, route):
    return request(api, route)[1]


def post_json(api, route, body):
    return request(api, route, body=body)[1]


def fixture(repo, label):
    path = repo / "front/src/fixtures/gaslib11" / f"nomination-{label}.scn"
    xml = path.read_bytes()
    scenario = ElementTree.fromstring(xml).find("{*}scenario")
    require(scenario is not None and scenario.get("id") == DEMOS[label][0],
            f"Identifiant XML inattendu pour {label}")
    nodes = {}
    for node in scenario.findall("{*}node"):
        flows = {f.get("bound"): float(f.get("value")) for f in node.findall("{*}flow")
                 if f.get("unit") == "1000m_cube_per_hour"}
        require(set(flows) == {"lower", "upper"} and flows["lower"] == flows["upper"],
                f"Débit fixe en milliers de m³/h absent pour {node.get('id')}")
        require(node.get("type") in {"entry", "exit"}, f"Type de frontière inconnu : {node.attrib}")
        sign = 1 if node.get("type") == "entry" else -1
        pressure_min = next((p for p in node.findall("{*}pressure") if p.get("bound") == "lower"), None)
        require(pressure_min is None or pressure_min.get("unit") == "barg",
                f"Base de pression XML inattendue pour {node.get('id')}")
        nodes[node.get("id")] = {
            "injection_kg_s": sign * flows["lower"] * 1000 * DENSITY / 3600,
            "pressure_min_pa_abs": (
                None if pressure_min is None else float(pressure_min.get("value")) * 1e5 + ATMOSPHERE_PA
            ),
        }
    require(len(nodes) == 6, f"Six frontières sont attendues pour {label}")
    return path.relative_to(repo).as_posix(), digest(xml), nodes


def controls_from_front(stations):
    # front/src/utils/demoNominations.ts et StudiesV2Page.vue
    alternatives = {
        station: [
            {"id": "default", "switches": {}},
            {"id": "forced_bypass", "switches": {
                station: {"equipment": "station", "settings": {"command": {"command": "forced_bypass"}}},
            }},
        ]
        for station in sorted(stations)
    }
    return {
        "seed": 421, "max_starts": 2, "max_configurations": max(4, 2 ** len(stations)),
        "mass_tolerance_kg_s": FLOW_TOLERANCE, "fuel": "fixed", "alternatives": alternatives,
    }


def station_ids(document):
    return {element["id"] for element in document["network"]["edges"] if element["kind"] == "compressor_station"}


def capture_nova(api, repo, output):
    document = get_json(api, f"/networks/{NETWORK}")
    stations = station_ids(document)
    require(stations == STATIONS, f"Stations de la démo différentes de celles attendues : {sorted(stations)}")
    output.mkdir(parents=True, exist_ok=True)
    for label, (nomination, expected_choice, expected_command) in DEMOS.items():
        path, fixture_sha, nodes = fixture(repo, label)
        payload = {
            "network_id": NETWORK, "preset": "g20_nominal",
            "nomination": {"nomination_id": nomination, "outlet_flow_multiplier": 1.0},
            "search": controls_from_front(stations),
        }
        nova = post_json(api, "/nova/validate", payload)
        outcome = nova["outcome"]
        require(outcome["verdict"] == "feasible",
                f"{label} : la démo NoVa n'a pas fourni un point vérifié ({outcome['verdict']})")
        require(nova["search"]["verified_choices"] == dict.fromkeys(stations, expected_choice),
                f"{label} : choix NoVa différents de ceux de la démonstration de référence")
        require(nova["search"]["attempts"][-1]["verified"] is True, f"{label} : dernier essai non vérifié")
        require(outcome["pressure_anchor"] == "entry01" and not outcome["out_of_service"],
                f"{label} : référence ou topologie du rejeu NoVa inattendue")
        margins = outcome["margins"]
        require(margins and all(m["margin"] >= -m["tolerance_si"] for m in margins),
                f"{label} : bornes NoVa non tenues")
        require(outcome["fuel"]["allowance"] == "fixed", f"{label} : option combustible différente du front")
        expected_fuel = 0 if label == "jour" else 2_000 * DENSITY / 3600
        fuel = outcome["fuel"]["station_fuel_kg_s"]
        require(abs(fuel - expected_fuel) <= FLOW_TOLERANCE, f"{label} : combustible inattendu {fuel} kg/s")
        require(set(outcome["boundaries"]) == set(nodes), f"{label} : frontières XML et NoVa différentes")
        for node, source in nodes.items():
            boundary = outcome["boundaries"][node]
            expected_flow = source["injection_kg_s"]
            require(abs(boundary["nominated_mass_injection_kg_s"] - expected_flow) <= FLOW_TOLERANCE
                    and abs(boundary["delivered_mass_injection_kg_s"] - expected_flow) <= FLOW_TOLERANCE,
                    f"{label}/{node} : débit différent de la nomination du front")
            minimum = source["pressure_min_pa_abs"]
            if minimum is not None:
                nominated_pressure = nova["nomination"]["boundaries"][node]["pressure_pa_abs"]
                require(nominated_pressure["min"] == minimum,
                        f"{label}/{node} : borne basse de pression du XML absente du témoin NoVa")
        controls = outcome["replay_controls"]
        require(set(controls["stations"]) == stations
                and all(command["command"] == expected_command for command in controls["stations"].values()),
                f"{label} : commandes de station non conformes à la démo")
        require(controls["pressure_pa_abs"] == outcome["replay_references"]
                and not (set(controls["pressure_pa_abs"]) & set(controls["mass_injection_kg_s"])),
                f"{label} : contrôles de pression du rejeu incohérents")
        replay_id = outcome["replay_run_id"]
        envelope = get_json(api, f"/runs/{quote(replay_id, safe='')}/export")
        steady = envelope["result"]
        stamp = steady["model_stamp"]
        require(envelope["kind"] == "steady" and steady["status"] == "converged"
                and stamp["eos_evaluation"] == "direct" and stamp["model_options"]["eos"] == "gerg2008"
                and stamp["network_sha256"] == document["network_sha256"],
                f"{label} : témoin stationnaire GERG direct invalide")
        require(steady["values"]["pressure_pa_abs"]["exit01"] == outcome["boundaries"]["exit01"]["pressure_pa_abs"],
                f"{label} : pression aval différente du témoin NoVa")
        witness = {
            "schema": "gazflow-a10-fixed-controls/v1", "demo": label,
            "nomination": {"id": nomination, "path": path, "sha256": fixture_sha},
            "network_sha256": document["network_sha256"],
            "controls": controls, "controls_sha256": digest(encode(controls)),
            "steady_model_stamp": stamp,
            "steady_closure": steady["values"]["closure"],
            "nova_run_id": nova["run_id"], "steady_run_id": replay_id,
            "pressure_exit01_pa_abs": steady["values"]["pressure_pa_abs"]["exit01"],
            "fuel_kg_s": fuel, "qualified_margins": margins,
        }
        write_json(output / f"gaslib11-{label}-commandes.json", witness)
        print(f"NoVa {label} : vérifiée, commandes SHA-256 {witness['controls_sha256']}", flush=True)


def fixed_request(witness, repo, label, document):
    _, current_fixture_sha, _ = fixture(repo, label)
    require(witness["schema"] == "gazflow-a10-fixed-controls/v1" and witness["demo"] == label,
            f"{label} : témoin de commandes incompatible")
    require(witness["nomination"]["sha256"] == current_fixture_sha, f"{label} : XML du front modifié")
    require(witness["network_sha256"] == document["network_sha256"], f"{label} : révision de réseau différente")
    controls = witness["controls"]
    require(witness["controls_sha256"] == digest(encode(controls)), f"{label} : commandes altérées")
    require(all(command["command"] == DEMOS[label][2] for command in controls["stations"].values())
            and set(controls["stations"]) == STATIONS, f"{label} : modes figés inattendus")
    stamp = witness["steady_model_stamp"]
    closure = witness["steady_closure"]
    require(closure["composition"] == [1.0] + [0.0] * 20,
            f"{label} : composition du rejeu stationnaire différente du G20")
    solver = stamp["solver_options"]
    # One cell per original pipe, as in the original steady calculation. For the 55 km
    # GasLib-11 pipes, the 300 s imposed step leaves room above the inverse-CFL floor.
    mesh = max(edge["length_m"] for edge in document["network"]["edges"] if edge["kind"] == "pipe")
    return {
        "network_id": NETWORK, "duration_s": 1800, "delivery": "batch",
        "model_options": stamp["model_options"],
        "solver_options": {
            **solver, "integrator": "implicit_euler",
            "step_control": {**solver["step_control"], "adaptive": False, "max_seconds": 300},
        },
        "closure": {
            "temperature_k": closure["temperature_k"], "mole_fractions": {"CH4": 1.0},
            "eos": closure["eos"], "max_cell_length_m": mesh,
        },
        "initial": {"method": "steady", "conditions": controls},
        "boundary_profiles": {}, "output_times_s": [], "output_mode": "all_steps",
    }


def check_summary(result, duration):
    summary = result["summary"]
    count = result["accepted_step_count"]
    require(count > 0 and summary["accepted_steps"] == count and summary["initial_time_s"] == 0
            and summary["last_accepted_time_s"] == result["last_accepted_time_s"] == duration
            and summary["requested_end_s"] == duration,
            f"{result['run_id']} : bilan, progression ou horizon incohérent")
    expected = {"complete": count, "partial": 0, "missing": 0}
    for key in ["node_pressure_pa_abs", "element_inlet_flow_kg_s", "pipe_outlet_flow_kg_s", "linepack_kg"]:
        require(summary["accepted"][key]["coverage"] == expected, f"{key} : couverture du bilan incomplète")
    require(summary["residual"]["coverage"] == expected, "Couverture des résidus incomplète")
    steps = result["accepted_steps"]
    if any(step.get("compressor_stations") for step in steps):
        require(len(steps) == count and set(summary.get("stations", {})) == STATIONS,
                "GasLib-11 attend les rapports des deux stations à chaque pas")
        outlet_values, normalized = [], []
        coverage = Counter()
        for step in steps:
            reports = step["compressor_stations"]
            have = sum(bool(report["margins"]) for report in reports.values())
            coverage["missing" if not have else "complete" if have == len(STATIONS) else "partial"] += 1
            outlet_values.extend(report["m_out_kg_s"] for report in reports.values())
            normalized.extend(m["value_si"] / m["scale_si"] for report in reports.values() for m in report["margins"])
        require(summary["station_outlet_flow_kg_s"]["coverage"] == expected
                and summary["station_margin"]["coverage"] == {k: coverage[k] for k in expected},
                "Couverture des stations incohérente")
        for key, values in (("station_outlet_flow_kg_s", outlet_values), ("station_margin", normalized)):
            for name, bound in (("min", min), ("max", max)):
                point = summary[key][name]
                require(point["value"] == bound(values) if values else point is None, f"Extremum {key} {name} erroné")
        for station, record in summary["stations"].items():
            reports = [step["compressor_stations"][station] for step in steps]
            require(record["modes"] == Counter(r["mode"] for r in reports), f"Modes de {station} incohérents")
            for key, raw in (("outlet_kg_s", "m_out_kg_s"), ("fuel_kg_s", "fuel_kg_s")):
                values = [r[raw] for r in reports]
                require(record[key]["coverage"] == expected and record[key]["min"]["value"] == min(values)
                        and record[key]["max"]["value"] == max(values), f"Bilan {key} de {station} incohérent")
            def identity(config, margin):
                return config, margin["equation"], margin["subject"], margin["unit"]
            minima = {}
            for step, report in zip(steps, reports):
                for margin in report["margins"]:
                    key = identity(report["configuration_id"], margin)
                    point = (margin["value_si"], step["time_s"])
                    minima[key] = min(minima.get(key, point), point)
            actual = {identity(m["configuration_id"], m): (m["min_si"], m["time_s"]) for m in record["margins"]}
            require(actual == minima, f"Minima de {station} incohérents")
    else:
        require(not summary.get("stations"), "Stations inattendues sur la conduite ODRÉ")
        for key in ["station_outlet_flow_kg_s", "station_margin"]:
            require(summary[key] == {
                "min": None, "max": None, "coverage": {"complete": 0, "partial": 0, "missing": count},
            }, f"{key} : disponibilité incohérente du bilan intégral des pas")
    return summary


def gaslib_case(source, repo, witnesses, label, document, odre):
    witness = read_json(witnesses / f"gaslib11-{label}-commandes.json")
    payload = fixed_request(witness, repo, label, document)
    result = post_json(source, "/simulate/transient", payload)
    steps = odre["check_run"](result, payload)
    modes = {"bypass", "bypass_closed", "bypass_coincident"} if label == "jour" else {"compression", "recycling"}
    for step in steps:
        stations = step.get("compressor_stations", {})
        require(set(stations) == STATIONS,
                f"{label} à {step['time_s']} s : rapports de station incomplets")
        for station, state in stations.items():
            require(state["mode"] in modes and not state["violated_limits"],
                    f"{label} à {step['time_s']} s : {station} en {state['mode']} ou limites violées")
            if label == "pointe":
                require(state["m_out_kg_s"] > 0 and state["margins"],
                        f"{station} : aucune marge de machine publiée ou débit nul en pointe")
    last = steps[-1]
    _, _, nominated_boundaries = fixture(repo, label)
    outlet_minimum_margins = {
        node: min(step["pressure_pa_abs"][node] for step in steps) - limits["pressure_min_pa_abs"]
        for node, limits in nominated_boundaries.items() if limits["pressure_min_pa_abs"] is not None
    }
    require(len(outlet_minimum_margins) == 3 and min(outlet_minimum_margins.values()) >= 0,
            f"{label} : marge de soutirage manquante ou négative")
    command_sha = digest(encode(payload["initial"]["conditions"]))
    return result, {
        "commandes_sha256": command_sha,
        "nomination_source": witness["nomination"],
        "temoin_nova_run_id": witness["nova_run_id"],
        "pression_nova_exit01_pa_abs": witness["pressure_exit01_pa_abs"],
        "pression_regime_transitoire_exit01_pa_abs": last["pressure_pa_abs"]["exit01"],
        "ecart_au_temoin_stationnaire_pa": last["pressure_pa_abs"]["exit01"] - witness["pressure_exit01_pa_abs"],
        "marge_minimale_aux_bornes_basses_nominees_pa": outlet_minimum_margins,
        "stations_dernier_pas": {
            station: {key: state[key] for key in ("mode", "active_equation", "active_limits", "margins")}
            for station, state in last["compressor_stations"].items()
        },
    }


def odre_case(source, odre):
    manifest, profiles, _, _ = odre["load_corpus"]()
    case = odre["Case"]("rampe", 60, 1000)
    network_id = odre["upload_pipe"](source)
    duration, hours = odre["DAY"], odre["HOURS"]
    points = odre["day_profile"](profiles[case.profile], case.interpolation)
    payload = odre["study_request"](network_id, case, points, duration, hours)
    full = post_json(source, "/simulate/transient", payload)
    steps = odre["check_run"](full, payload)
    full_summary = check_summary(full, duration)
    hourly = [step for step in steps if step["time_s"] in hours]
    metrics = odre["report_steps"](steps, hourly)
    require(metrics["maximum"]["temps_s"] == 7260, "Centrales ODRÉ : le maximum aval connu n'est plus à 7 260 s")
    gap = odre["missed_peak"](metrics)
    chosen = {**payload, "output_mode": "requested"}
    reduced = post_json(source, "/simulate/transient", chosen)
    odre["check_run"](reduced, chosen)
    check_summary(reduced, duration)
    odre["match_pair"](full, reduced, hourly)
    require(full_summary == reduced["summary"], "Centrales ODRÉ : bilan complet absent ou différent")
    return reduced, {
        "cas": case.name,
        "profil_fictif_sha256": manifest["fichiers_sha256"]["profils.csv"],
        "maximum_aval": metrics["maximum"],
        "maximum_aval_publie_pa_abs": metrics["maximum_horaire_pa_abs"],
        "ecart_pic_manque_pa": gap,
        "pas_acceptes": full["accepted_step_count"],
        "sorties_horaires": len(hourly),
    }


def archive_parts(blob):
    with ZipFile(BytesIO(blob)) as archive:
        members = archive.infolist()
        require(len(members) == len(STUDY_MEMBERS)
                and {member.filename for member in members} == STUDY_MEMBERS,
                "Fichiers du dossier ZIP gazflow-study/v1 inattendus")
        require(sum(member.file_size for member in members) <= 64 * 1024 * 1024,
                "Taille du dossier décompressé supérieure à 64 Mio")
        pieces = {member.filename: archive.read(member) for member in members}
    manifest = json.loads(pieces["manifest.json"])
    require(manifest["schema_version"] == "gazflow-study/v1", "Version de dossier inattendue")
    require(manifest["sha256"] == {
        name: digest(body) for name, body in pieces.items() if name != "manifest.json"
    }, "Empreinte de composant du dossier incorrecte")
    return pieces


def export_study(api, run_id):
    return request(api, f"/runs/{quote(run_id, safe='')}/study", accept=TYPE_ZIP)[1]


def with_attribution(blob, label):
    """Keep all six original members intact. The ZIP comment travels with the download."""
    if label.startswith("gaslib11-"):
        credit = (
            "GasLib-11 (https://gaslib.zib.de/), https://creativecommons.org/licenses/by/3.0/. "
            "© 2013 FAU Erlangen-Nuremberg, HU Berlin, LU Hannover, TU Darmstadt, "
            "University Duisburg-Essen, WIAS Berlin, Zuse Institute Berlin. "
            "Schmidt et al., Data 2(4), 40 (2017), https://doi.org/10.3390/data2040040. "
            "Réseau traduit en JSON SI. Nomination de démonstration et commandes GazFlow."
        )
    else:
        credit = (
            "ODRÉ, NaTran (GRTgaz), https://odre.opendatasoft.com/explore/dataset/conso-horaire-cccg-nat/. "
            "Licence Ouverte 2.0, https://www.data.gouv.fr/pages/legal/licences/etalab-2-0. "
            "Profil du 14 mars 2025, extrait le 16 décembre 2026 et normalisé. "
            "Conduite fictive à 12 kg/s de demande moyenne. Pressions calculées."
        )
    annotated = BytesIO(blob)
    with ZipFile(annotated, mode="a") as archive:
        archive.comment = credit.encode("utf-8")
    return annotated.getvalue()


def altered_archive(blob):
    pieces = archive_parts(blob)
    pieces["scenario.json"] += b"\n"
    output = BytesIO()
    with ZipFile(output, mode="w") as archive:
        for name, body in pieces.items():
            archive.writestr(name, body)
    return output.getvalue()


def comparable(result):
    return {key: value for key, value in result.items() if key != "run_id"}


def check_replay_result(result, replay, archived, label):
    """Les trois cas A10 sont des requêtes à temps relatif, datées lors de la publication."""
    require("calendar_origin" not in result and "calendar_origin" not in archived["request"],
            f"{label} : origine inattendue dans une étude à temps relatif")
    start = archived.get("start_utc")
    require(isinstance(start, str) and len(start) == 20 and start.isascii(),
            f"{label} : origine UTC absente ou mal formée")
    try:
        instant = datetime.strptime(start, "%Y-%m-%dT%H:%M:%SZ")
    except ValueError as exc:
        raise ValueError(f"{label} : origine UTC invalide") from exc
    require(instant.isoformat(timespec="seconds") + "Z" == start,
            f"{label} : origine UTC non canonique")
    origin = {
        "start_utc": start,
        "source": "Requête transitoire v2 à temps relatif. Origine UTC fixée à la publication.",
    }
    require(archived.get("source") == origin["source"] and replay.get("calendar_origin") == origin,
            f"{label} : date ou provenance du rejeu différente du dossier")
    before, after = comparable(result) | {"calendar_origin": origin}, comparable(replay)
    missing = object()
    differing_fields = sorted(
        key for key in before.keys() | after.keys() if before.get(key, missing) != after.get(key, missing)
    )
    require(not differing_fields, f"{label} : résultats différents sur {', '.join(differing_fields)}")


def replay_case(source, destination, result, evidence, output, label, check_tampering=False):
    run_id = result["run_id"]
    original = export_study(source, run_id)
    pieces = archive_parts(original)
    blob = with_attribution(original, label)
    require(archive_parts(blob) == pieces, "L’attribution doit laisser les six pièces inchangées")
    calendar = json.loads(pieces["calendar.json"])
    publication = json.loads(pieces["publication.json"])
    archived = json.loads(pieces["scenario.json"])
    scenario = archived["request"]
    duration = scenario["duration_s"]
    check_summary(result, duration)
    require(result["status"] == calendar["status"] == "converged" and publication["status"] == "complete",
            f"{label} : état d'intégration ou de publication incomplet")
    require(len(calendar["accepted_times_s"]) == result["accepted_step_count"]
            and calendar["accepted_times_s"][-1] == duration
            and publication["times_s"] == [step["time_s"] for step in result["accepted_steps"]],
            f"{label} : calendrier du ZIP incohérent avec le résultat publié")
    if "commandes_sha256" in evidence:
        require(digest(encode(scenario["initial"]["conditions"])) == evidence["commandes_sha256"],
                f"{label} : commandes figées différentes dans le dossier publié")

    if check_tampering:
        before = get_json(destination, "/runs")
        _, rejected = request(destination, "/studies/replay", body=altered_archive(blob),
                              mime=TYPE_ZIP, expected=400)
        require(rejected["field"] == "scenario.json" and "SHA-256" in rejected["reason"],
                f"{label} : le rejet du dossier altéré ne porte pas sur son empreinte")
        require(get_json(destination, "/runs") == before, f"{label} : dossier invalide publié")

    headers, replay = request(destination, "/studies/replay", body=blob, mime=TYPE_ZIP)
    require(replay["run_id"] != run_id, f"{label} : identifiant d'exécution réutilisé")
    require(headers.get("Location") == f"/api/v2/runs/{replay['run_id']}/export",
            f"{label} : Location du rejeu inattendu")
    check_replay_result(result, replay, archived, label)
    exported = get_json(destination, f"/runs/{quote(replay['run_id'], safe='')}/export")
    require(exported["kind"] == "transient" and exported["result"] == replay
            and exported["network_id"].startswith("replay-network-"),
            f"{label} : réseau local ou archivage du résultat de rejeu incohérent")
    replay_pieces = archive_parts(export_study(destination, replay["run_id"]))
    for name in ("network.json", "scenario.json", "calendar.json", "publication.json"):
        require(pieces[name] == replay_pieces[name], f"{label} : dossier réimprimé différent pour {name}")
    engine = json.loads(pieces["engine.json"])
    require(engine == json.loads(replay_pieces["engine.json"]),
            f"{label} : provenance moteur différente entre les deux serveurs")
    path = output / f"{label}.zip"
    path.write_bytes(blob)
    return {
        **evidence, "verdict": "rejoue_a_froid", "archive": path.name, "archive_sha256": digest(blob),
        "source_run_id": run_id, "destination_run_id": replay["run_id"],
        "destination_network_id": exported["network_id"],
        "pas_acceptes": result["accepted_step_count"], "couverture_jusqua_s": duration,
        "moteur": engine, "bilan": result["summary"],
    }


def verify(source, destination, repo, witnesses, output, labels):
    require(source != destination, "Deux serveurs distincts sont requis")
    require(get_json(destination, "/networks")["networks"] == [] and get_json(destination, "/runs") == [],
            "Le catalogue et la base de destination doivent être vierges au début de la recette")
    odre = runpy.run_path(str(repo / "scripts/validate-odre.py"))
    document = get_json(source, f"/networks/{NETWORK}") if any(label in DEMOS for label in labels) else None
    output.mkdir(parents=True, exist_ok=True)
    records = {}
    checked_tampering = False
    for label in labels:
        name = f"gaslib11-{label}" if label in DEMOS else "odre-centrales"
        print(f"A10 : {name}", flush=True)
        try:
            if label in DEMOS:
                result, evidence = gaslib_case(source, repo, witnesses, label, document, odre)
            else:
                result, evidence = odre_case(source, odre)
            records[name] = replay_case(source, destination, result, evidence, output, name,
                                        check_tampering=not checked_tampering)
            checked_tampering = True
        except (ValueError, KeyError, TypeError, OSError, URLError, BadZipFile) as exc:
            records[name] = {"verdict": "echec", "raison": str(exc)}
            print(f"{name} : {exc}", file=sys.stderr)
    report = {
        "etudes": records, "rejet_dossier_altere": checked_tampering,
        "gaslib39": "Diagnostic A04 séparé, voir docs/testing/corpus/README.md",
    }
    write_json(output / "recette-a10.json", report)
    require(all(case["verdict"] == "rejoue_a_froid" for case in records.values()),
            f"Au moins une étude a échoué. Voir {output / 'recette-a10.json'}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, default=ROOT, help="Racine du dépôt GazFlow avec le corpus A02")
    commands = parser.add_subparsers(dest="action", required=True)
    capture = commands.add_parser("capture-nova", help="Tester la démo NoVa originale et écrire ses commandes vérifiées")
    capture.add_argument("--source", required=True)
    capture.add_argument("--output", required=True, type=Path)
    cold = commands.add_parser("verify", help="Fabriquer et vérifier les dossiers sur un serveur vierge")
    cold.add_argument("--source", required=True)
    cold.add_argument("--destination", required=True)
    cold.add_argument("--commands", type=Path, help="Témoins de commandes capturés (défaut : témoins documentés)")
    cold.add_argument("--output", required=True, type=Path)
    cold.add_argument("--case", action="append", choices=[*DEMOS, "odre"],
                      help="Limiter la recette à ce cas, option répétable")
    args = parser.parse_args()
    try:
        repo = args.repo.resolve()
        source = api_url(args.source)
        if args.action == "capture-nova":
            capture_nova(source, repo, args.output)
        else:
            witnesses = args.commands or repo / "docs/science/validation/demo/commandes"
            labels = list(dict.fromkeys(args.case or [*DEMOS, "odre"]))
            verify(source, api_url(args.destination), repo, witnesses, args.output, labels)
    except (ValueError, KeyError, TypeError, OSError, URLError, BadZipFile) as exc:
        parser.exit(1, f"A10 : {exc}\n")


if __name__ == "__main__":
    main()
