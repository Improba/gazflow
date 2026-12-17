"""Audit local de CS4 sur les trois exports F1 GasLib-40, avec les ZIP du même parcours."""
import argparse
from hashlib import sha256
from io import BytesIO
import json
from math import isfinite
from pathlib import Path
import re
from zipfile import BadZipFile, ZipFile
from zlib import error as ZlibError

from service40 import SINK_COUNT, TOLERANCE, verify_service
from reference40 import NETWORK, STATION, read_maps, station

TIMES = list(range(300, 86401, 300))
NAME = "GasLib-40"
ORIGINAL = "f15912a3e934b39454fb33df8ed84be3dd886866efdc91c87a4572e4c20ca512"
# Generated from the unmodified B14 40-node initial conditions and mass profiles.
PROFILES = {
    "nominal": "d782fab98e5ab2164ad41c0098706c812a4cf4ad2fde9804f0204a0b3d0bd389",
    "peak": "ef7f6c98527d905ee74217242986b4166cd08a6a829e8dea4e4d356727da9aec",
    "outage": "2f092151d3ae070c30256e6cc63208979297e1a35a1f1a8c273975f7ccc3ab16",
}
CLOSURE = {"eos": {"cp_j_kg_k": 2047.707157939165, "model": "ideal_gas",
                   "specific_gas_constant_j_kg_k": 472.5478056782688},
           "max_cell_length_m": 2000., "mole_fractions": {"CH4": 1.}, "temperature_k": 288.15}
SETPOINT = dict(quantity="speed_per_s", machine_id="compressor_4", value=7000/60)
SPEED_TOL = (11600/60)*1e-8  # speed equation scale times specified relative tolerance


class Incomplete(ValueError):
    """Missing or inconsistent evidence, no physical verdict."""


def need(ok, detail):
    if not ok:
        raise Incomplete(detail)


def digest(data):
    return sha256(data).hexdigest()


def valid_sha(s):
    return isinstance(s, str) and re.fullmatch("[0-9a-f]{64}", s)


def decode(raw):
    def unique(pairs):
        obj = dict(pairs)
        need(len(obj) == len(pairs), "Clé JSON dupliquée")
        return obj
    return json.loads(raw, object_pairs_hook=unique)


def number(value):
    need(type(value) in (float, int) and isfinite(value), "Valeur numérique absente ou non finie")
    return value


def profile_hash(req):
    # Normalize integral SI values serialized differently by JS and serde.
    data = [req["initial"]["conditions"], req["boundary_profiles"]["mass_injection_kg_s"]]
    normalized = json.loads(json.dumps(data), parse_int=float)
    return digest(json.dumps(normalized, sort_keys=True, separators=(",", ":"), allow_nan=False).encode())


def read_file(root, key, extension):
    need(valid_sha(key), "Empreinte invalide")
    path = root / (key+extension)
    need(path.is_file(), f"Fichier absent {path.name}")
    raw = path.read_bytes()
    need(digest(raw) == key, f"Empreinte différente pour {path.name}")
    return raw


def request_from_archive(data, variant, calibrated):
    pieces = {"network.json", "scenario.json", "engine.json", "calendar.json", "publication.json"}
    with ZipFile(BytesIO(data)) as z:
        need(len(z.namelist()) == 6 and set(z.namelist()) == pieces | {"manifest.json"},
             "Pièces ZIP manquantes ou dupliquées")
        need(sum(i.file_size for i in z.infolist()) <= 64*1024*1024, "Dossier hors limite API")
        raw = {name: z.read(name) for name in pieces}
        manifest = decode(z.read("manifest.json"))
        need(manifest["schema_version"] == "gazflow-study/v1" and
             manifest["sha256"] == {k: digest(v) for k, v in raw.items()}, "Manifeste incohérent")
    cal, pub = decode(raw["calendar.json"]), decode(raw["publication.json"])
    need(cal["status"] == "converged" and cal["accepted_times_s"] == TIMES
         and not cal.get("output_times_s") and pub["output_mode"] == "all_steps"
         and pub["status"] == "complete" and pub["times_s"] == TIMES, "Calendrier ZIP incompatible")
    req = decode(raw["scenario.json"])["request"]
    p = req["boundary_profiles"].get("pressure_pa_abs", {})
    constant = {"source_1": {"interpolation": "linear", "points": [
        {"time_s": t, "value": 6000000.} for t in range(0, 86401, 3600)]}}
    model, solver = req["model_options"], req["solver_options"]
    need(req["duration_s"] == 86400 and req["initial"]["method"] == "steady"
         and req["closure"] == CLOSURE and model["eos"] == "ideal_gas"
         and model["quality"] is False and model["thermal"] is False
         and solver["integrator"] == "tr_bdf2" and solver["relative_tolerance"] == 1e-8,
         "Modèle ou départ incompatible")
    need(not any(req.get(k) for k in ("events", "conditional_events", "injection_composition_knots",
                                      "injection_temperature_knots"))
         and p == (constant if calibrated else {}) and profile_hash(req) == PROFILES[variant],
         f"Commandes différentes pour {variant}")
    return req, digest(raw["network.json"]), decode(raw["network.json"])


def evidence(report, raw):
    pack = report["file_sha256"]
    need(report["schema_version"] == "gazflow-f1-report/v1" and valid_sha(pack)
         and report["log_sha256"]["browser"] == digest(raw), "Rapport ou journal F1 incompatible")
    days, exports = {}, {}
    complete = False
    for line in raw.decode("utf-8").splitlines():
        if line.startswith("F1-COMPLETE "):
            need(not complete and line == "F1-COMPLETE "+pack, "Fin de recette incohérente")
            complete = True
        elif line.startswith("F1-EXPORT "):
            event = decode(line[len("F1-EXPORT "):])
            v = event["variant"]
            need(not complete and event["network"] == NAME and v in PROFILES and v not in exports,
                 "Export hors parcours ou dupliqué")
            exports[v] = event
        elif line.startswith("{") and "gazflow-active-day/" in line:
            day = decode(line)
            need(not complete and day["file_sha256"] == pack and day["schema_version"] in
                 ("gazflow-active-day/v1", "gazflow-active-day/v2"), "Journée hors parcours")
            if "studies_ms" not in day:
                key = day["network"], day["variant"]
                need(key not in days, "Journée dupliquée")
                days[key] = day
    keys = {(f"GasLib-{n}", v) for n in (11, 40, 135) for v in PROFILES}
    rows = {(s["network"], s["variant"]): s for s in report["studies"]}
    need(complete and set(exports) == set(PROFILES) and len(report["studies"]) == 9
         and set(rows) == set(days) == keys, "Neuf études et trois exports attendus")
    need(len({d["schema_version"] for d in days.values()}) == 1, "Mélange de versions B14")
    for field in ("run", "zip_sha256"):
        need(len({d[field] for d in days.values()}) == 9, f"Identifiant dupliqué ({field})")
    for key, row in rows.items():
        d = days[key]
        need(row["browser"] == d and isinstance(d["run"], str) and d["run"].strip()
             and valid_sha(d["zip_sha256"]), f"Étude incohérente {key}")
        if key[0] == NAME:
            event = exports[key[1]]
            if d["schema_version"].endswith("/v1"):
                need(pack == ORIGINAL, "Fichier B14 initial différent")
            else:
                candidate = "40-outage-16" if key[1] == "outage" else "40-service-16"
                need(d["candidate_id"] == candidate, "Réglage différent pour GasLib-40")
            need(d["network_sha256"] == NETWORK and d["status"] == "converged"
                 and d["steps"] == len(TIMES) and d["time_s"] == TIMES[-1] and d["equilibrium"] is True
                 and event["run"] == d["run"] and event["zip_sha256"] == d["zip_sha256"]
                 and row["differences"] == [], f"Rapprochement F1 impossible {key}")
    return days, exports


def check_step(step, t, maps):
    try:
        need(number(step["time_s"]) == t, f"Instant attendu {t} s")
        p = step["pressure_pa_abs"]
        inlet = number(p["source_3"])
        s = step["compressor_stations"][STATION]
        need(s["mode"] in ("compression", "stopped", "bypass", "bypass_closed", "bypass_coincident",
                           "recycling", "outside_envelope"), f"Mode inconnu à {t} s")
        if s["mode"] != "compression":
            return {}, ["mode"]
        need(len(s["machines"]) == len(s["drives"]) == 1, f"Équipement absent à {t} s")
        m, drive = s["machines"][0], s["drives"][0]
        need(m["machine_id"] == "compressor_4" and drive["drive_id"] == "drive_4"
             and s["configuration_id"] == "config_1" and s["setpoint"] == SETPOINT
             and s["fuel_node_id"] is None, f"Identifiants ou commande incompatibles à {t} s")
        issues = [key for key, value in (("active_equation", "setpoint"), ("violated_limits", []))
                  if s[key] != value]
        try:
            outlet, fuel, delivered, reserve = station(maps, inlet)
        except ValueError as exc:
            return {}, issues + [str(exc)]
        metrics = {"reserve_kw": reserve}

        def compare(key, measured, expected, tolerance=1e-6):
            error = abs(number(measured)-expected)
            metrics[key] = error
            if error > tolerance:
                issues.append(key)

        compare("suction_pa", m["inlet_pressure_pa_abs"], inlet, 1)
        compare("discharge_pa", p["innode_4"], outlet, 1)
        compare("machine_discharge_pa", m["outlet_pressure_pa_abs"], outlet, 1)
        compare("speed_per_s", m["speed_per_s"], SETPOINT["value"], SPEED_TOL)
        compare("inlet_kg_s", step["inlet_mass_flow_kg_s"][STATION], maps.supply)
        compare("outlet_kg_s", step["outlet_mass_flow_kg_s"][STATION], delivered)
        compare("station_inlet_kg_s", s["m_in_kg_s"], maps.supply)
        compare("station_outlet_kg_s", s["m_out_kg_s"], delivered)
        compare("machine_kg_s", m["mass_flow_kg_s"], delivered)
        compare("fuel_kg_s", s["fuel_kg_s"], fuel)
        compare("drive_fuel_kg_s", drive["fuel_kg_s"], fuel)
        compare("recycle_kg_s", s["recycle_kg_s"], 0.)
        return metrics, issues
    except (TypeError, KeyError, IndexError) as exc:
        raise Incomplete(f"Pas incomplet à {t} s ({exc})") from exc


def audit(report, log, root, maps):
    days, exports = evidence(report, log)
    stamps, networks, results = set(), set(), {}
    for v in PROFILES:
        day, event = days[NAME, v], exports[v]
        req, network_hash, network = request_from_archive(read_file(root, event["zip_sha256"], ".zip"), v,
                                                day["schema_version"].endswith("/v2"))
        networks.add(network_hash)
        payload = decode(read_file(root, event["export_sha256"], ".json"))
        r = payload["result"]
        need(payload["kind"] == "transient" and payload["network_id"] == NAME
             and payload["schema_version"] == "gazflow-export/v2" and r["run_id"] == event["run"],
             f"Export incohérent pour {v}")
        stamp = r["model_stamp"]
        boundary = stamp["boundaries_sha256"]
        need(stamp["network_sha256"] == NETWORK and stamp["eos_evaluation"] == "direct"
             and all(stamp[k] == req[k] for k in ("solver_options", "model_options"))
             and valid_sha(boundary) and boundary not in stamps and len(networks) == 1,
             f"Empreintes ou options incohérentes pour {v}")
        stamps.add(boundary)
        steps = r["accepted_steps"]
        need(r["output_mode"] == "all_steps" and r["status"] == "converged"
             and r["initial_equilibrium"]["is_equilibrium"] is True
             and len(steps) == r["accepted_step_count"] == len(TIMES)
             and r["last_accepted_time_s"] == TIMES[-1]
             and number(steps[-1]["linepack_kg"]) == number(day["linepack_kg"]),
             f"Journée incomplète ou stock incohérent pour {v}")
        study = dict(network_sha256=NETWORK, conditions=req["initial"]["conditions"],
                     boundary_profiles=req["boundary_profiles"])
        try:
            service = verify_service(payload, network, study, day, TIMES)
        except (ValueError, KeyError, TypeError, IndexError) as exc:
            raise Incomplete(f"Données de service incomplètes pour {v} ({exc})") from exc
        need(service["covered"] == SINK_COUNT * len(TIMES)
             and service["complete_instants"] == len(TIMES) and service["worst"] is not None,
             f"Couverture des soutirages incomplète pour {v}")
        error, node, when = service["worst"]
        service["worst"] = dict(absolute_kg_s=error, node=node, time_s=when)
        service["passed"] = error <= TOLERANCE
        worst, failures = {}, []
        for t, step in zip(TIMES, steps, strict=True):
            metrics, issues = check_step(step, t, maps)
            if issues:
                failures.append(dict(time_s=t, issues=issues))
            for key, value in metrics.items():
                if key not in worst or (value < worst[key]["value"] if key == "reserve_kw"
                                        else value > worst[key]["value"]):
                    worst[key] = dict(time_s=t, value=value)
        results[v] = dict(**event, service=service, boundaries_sha256=boundary, checked_steps=len(steps),
                          failed_steps=len(failures), first_failure=next(iter(failures), None),
                          minimum_reserve_kw=worst.pop("reserve_kw", None), maximum_abs_errors=worst)
    failed = any(r["failed_steps"] or not r["service"]["passed"] for r in results.values())
    return dict(status="failed" if failed else "passed",
                scope="Station 4 à aspiration fournie et soutirages instantanés, sans validation externe de la dynamique",
                checked_steps=sum(r["checked_steps"] for r in results.values()), studies=results,
                network_sha256=NETWORK, browser_sha256=digest(log), file_sha256=report["file_sha256"],
                f1_all_checks_passed=report["all_checks_passed"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("report", "journal", "exports", "dat"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    try:
        report = args.report.read_bytes()
        result = audit(decode(report), args.journal.read_bytes(), args.exports, read_maps(args.dat))
        result["report_sha256"] = digest(report)
    except (ValueError, KeyError, TypeError, AttributeError, OSError, BadZipFile, RuntimeError,
            ArithmeticError, IndexError, ZlibError, EOFError) as exc:
        result = dict(status="incomplete", reason=str(exc))
    print(json.dumps(result, indent=2, allow_nan=False, ensure_ascii=False))
    return {"passed": 0, "failed": 1, "incomplete": 2}[result["status"]]


if __name__ == "__main__":
    raise SystemExit(main())
