"""R04 sur les archives GasLib-40 de B14 v1, sans simulation réseau."""
import argparse
from collections import Counter
from io import BytesIO
import json
from math import fsum
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile, BadZipFile
from zlib import error as ZlibError

import f1_station40 as f1
from f1_station40 import decode, digest, need, number, read_file, TIMES
from reference40 import FILES, STATION, RT, LHV, poly, read_maps, station

NETWORK_JSON = "5658c9de14efae006ba81c15cd74ddfbdd444a9820d71034c2010243a9c94a1b"
ENGINE = {"revision": "ce23221a712ee2b83fd646bb00bbfc35fa62ac32", "profile": "release",
          "binary_sha256": "7239699002f47e85538c43e6318f8176aad0f148a27b34fcd9a5bb57dd484aa6",
          "cargo_lock_sha256": "80901777fb410b01d64f632477ee86c125e89922b4bf280b54451b4b04ba0c23",
          "features": ["nlp-ipopt"]}
RHO, FLOW, SPEED = .785, 1e-6, 11600 / 60
MACHINE, DRIVE = "compressor_4", "drive_4"
NAMES = {f"compressorStation_{i}" for i in range(1, 7)}
COVERAGE = {"complete": len(TIMES), "missing": 0, "partial": 0}


class Discrepancy(ValueError):
    """Écart sur le modèle, la commande ou la décision publiée."""


def check(ok, label):
    if not ok:
        raise Discrepancy(label)


def near(value, expected, label, tolerance=None):
    error = abs(number(value) - number(expected))
    limit = 1e-8 * max(1., abs(expected)) if tolerance is None else tolerance
    check(error <= limit, f"{label}, écart {error:g}, limite {limit:g}")
    return error


def quantity(parent, key, unit):
    item = parent.find("{*}" + key)
    need(item.get("unit") == unit, "Unité XML incorrecte pour " + key)
    return number(float(item.get("value")))


def coefficients(xml, prefix, length):
    return [float(xml.find(f"{{*}}{prefix}_coeff_{index}").get("value")) for index in range(1, length + 1)]


def active_map(equipment, group):
    compressor, = equipment["compressors"]
    drive, = equipment["drives"]
    xml = group.find(".//{*}turboCompressor")
    turbine = group.find(".//{*}gasTurbine")
    need(compressor["id"] == xml.get("id") == MACHINE and compressor["kind"] == "turbo"
         and compressor["drive_id"] == xml.get("drive") == drive["id"] == turbine.get("id") == DRIVE
         and drive["kind"] == "gas_turbine", "Couplage machine et turbine")
    for record, field, source, prefix, length in [
        (compressor, "head", xml, "n_isoline", 9), (compressor, "efficiency", xml, "eta_ad_isoline", 9),
        (compressor, "surge", xml, "surgeline", 3), (compressor, "choke", xml, "chokeline", 3),
        (drive, "energy_rate", turbine, "energy_rate_fun", 3), (drive, "max_power", turbine, "power_fun", 9),
    ]:
        need(record[field + "_coefficients"] == coefficients(source, prefix, length), "Coefficients " + prefix)
    speeds = {side: quantity(xml, "speed" + side.title(), "per_min") / 60 for side in ("min", "max")}
    config = group.find(".//{*}configuration")
    stage = config.find("{*}stage")
    unit = stage.find("{*}compressor")
    need(speeds == compressor["speed_bounds_per_s"] == {"min": 96., "max": SPEED}
         and config.get("confId") == "config_1" and config.get("nrOfSerialStages") == "1"
         and stage.get("nrOfParallelUnits") == stage.get("stageNr") == "1"
         and unit.get("id") == MACHINE and float(unit.get("nominalSpeed")) == 7000
         and equipment["configurations"] == [{"id": "config_1", "stages": [{"number": 1, "parallel_units": [
             {"compressor_id": MACHINE, "nominal_speed_per_s": 7000 / 60}]}]}], "Vitesses ou configuration")


def layout(network, folder):
    def source(ext):
        raw = (folder / f"GasLib-40.{ext}").read_bytes()
        need(digest(raw) == FILES[ext], "Empreinte XML " + ext)
        return ET.fromstring(raw)

    net = source("net")
    gas = net.find(".//*[@id='source_3']")
    need(quantity(gas, "normDensity", "kg_per_m_cube") == RHO and quantity(gas, "gasTemperature", "Celsius") == 0,
         "Conditions de référence de la source 3")
    need(Counter(e["kind"] for e in network["edges"]) == {"pipe": 39, "compressor_station": 6}, "Topologie")
    edges = {e["id"]: e for e in network["edges"] if e["kind"] == "compressor_station"}
    need(set(edges) == NAMES, "Six stations attendues")
    for name, edge in edges.items():
        xml = net.find(f".//*[@id='{name}']")
        limits, equipment = edge["limits"], edge["equipment"]
        need((edge["from"], edge["to"], edge["fuel_gas_node"]) ==
             (xml.get("from"), xml.get("to"), xml.get("fuelGasVertex"))
             and equipment["bypass_characteristic"] == "gas_lib_open_valve"
             and limits["internal_bypass_required"] is True and xml.get("internalBypassRequired") == "1",
             "Ports ou dérivation " + name)
        for side, port in (("In", "inlet"), ("Out", "outlet")):
            loss = limits[port + "_loss"]
            need(loss["drag_factor"] == float(xml.find("{*}dragFactor" + side).get("value")) == 0
                 and loss["diameter_m"] == quantity(xml, "diameter" + side, "mm") / 1000, "Perte " + name)
        for bound, port in (("Min", "In"), ("Max", "Out")):
            field = ("inlet" if port == "In" else "outlet") + "_" + bound.lower() + "_pressure_pa_abs"
            near(limits[field], quantity(xml, "pressure" + port + bound, "bar") * 1e5, field, 1e-8)
            near(edge["mass_flow_bounds_kg_s"][bound.lower()],
                 quantity(xml, "flow" + bound, "1000m_cube_per_hour") * RHO / 3.6, "Débit " + name, 1e-10)
    active_map(edges[STATION]["equipment"], source("cs").find(f".//*[@id='{STATION}']"))
    return edges


def operating_point(maps, pressure):
    _, fuel, delivered, _ = station(maps, pressure)
    q = delivered * RT / pressure
    head = 1000 * poly(maps.head, q)
    eta = poly(maps.eta, q)
    work = head / eta
    shaft = delivered * work
    chemical = 1000 * poly(maps.energy, shaft / 1000)
    return {"q": q, "head": head, "efficiency": eta, "work": work, "shaft": shaft,
            "chemical": chemical, "temperature": 288.15 + work / f1.CLOSURE["eos"]["cp_j_kg_k"],
            "fuel": fuel, "delivered": delivered, "reserve": maps.pmax * 1000 - shaft,
            "surge": 1000 * poly(maps.surge, q) - head, "choke": head - 1000 * poly(maps.choke, q)}


def verify_machine(s, point, maps):
    m, = s["machines"]
    drive, = s["drives"]
    expected = {"inlet_temperature_k": 288.15, "inlet_volume_flow_m3_s": point["q"],
                "head_j_kg": point["head"], "adiabatic_efficiency": point["efficiency"],
                "discharge_temperature_k": point["temperature"], "shaft_power_w": point["shaft"]}
    errors = {key: near(m[key], value, key) for key, value in expected.items()}
    for key, value in {"shaft_power_w": point["shaft"], "input_power_w": point["chemical"],
                       "maximum_shaft_power_w": maps.pmax * 1000, "net_calorific_value_j_kg": LHV * 1000}.items():
        errors["drive_" + key] = near(drive[key], value, key)
    near(s["discharge_temperature_k"], point["temperature"], "Température station")
    check(drive["electrical_input_w"] == 0 and m["stage"] == 1, "Mode énergétique")
    near(drive["fuel_kg_s"] * LHV * 1000, point["chemical"], "Consommation chimique")
    return errors


def verify_margins(s, expected):
    rows = {m["equation"]: m for m in s["margins"]}
    need(len(s["margins"]) == len(rows) and rows.keys() == expected.keys(), "Liste des marges")
    check(not s["violated_limits"] and s["active_limits"] == ([rows["setpoint"]] if "setpoint" in rows else []),
          "Décision sur les limites")
    for name, (value, unit, subject) in expected.items():
        row = rows[name]
        need(row["unit"] == unit and row["subject"] == subject and number(row["scale_si"]) > 0, "Axe " + name)
        tol = {"pascal": 1., "kilogram_per_second": FLOW, "revolution_per_second": f1.SPEED_TOL}.get(unit)
        near(row["value_si"], value, name, tol)
        check(name == "setpoint" or min(value, row["value_si"]) > 0, "Limite atteinte " + name)
    return rows


def verify_ports(step, edge, point):
    name = edge["id"]
    s = step["compressor_stations"][name]
    p = step["pressure_pa_abs"]
    inlet, outlet = number(p[edge["from"]]), number(p[edge["to"]])
    received, sent = number(s["m_in_kg_s"]), number(s["m_out_kg_s"])
    check(s["fuel_node_id"] is None and s["bypass_characteristic"] == "gas_lib_open_valve"
          and 0 <= number(s["max_normalized_residual"]) <= 1e-8, "Station ou résidu " + name)
    near(received - number(s["fuel_kg_s"]), sent, "Bilan " + name, FLOW)
    for port, rate in (("inlet", received), ("outlet", sent)):
        near(step[port + "_mass_flow_kg_s"][name], rate, "Débit " + name, FLOW)
        near(number(step[port + "_normal_flow_m3_s"][name]) * RHO, rate, "Débit normal " + name, FLOW)
    flow = "kilogram_per_second"
    bounds = edge["mass_flow_bounds_kg_s"]
    expected = {"minimum_inlet_flow": (received - bounds["min"], flow, None),
                "maximum_inlet_flow": (bounds["max"] - received, flow, None)}
    if name != STATION:
        check(s["mode"] == "bypass" and s["active_equation"] == "bypass_pressure"
              and s["machines"] == s["drives"] == [] and s["configuration_id"] is s["setpoint"] is None
              and s["fuel_kg_s"] == s["recycle_kg_s"] == 0, "Dérivation " + name)
        near(inlet, outlet, "Pression en dérivation " + name, 1.)
    else:
        check(s["mode"] == "compression" and s["active_equation"] == "setpoint", "Commande CS4")
        limits = edge["limits"]
        rpm = "revolution_per_second"
        head = "joule_per_kilogram"
        expected.update({
            "setpoint": (0., rpm, MACHINE),
            "minimum_inlet_pressure": (inlet - limits["inlet_min_pressure_pa_abs"], "pascal", None),
            "maximum_outlet_pressure": (limits["outlet_max_pressure_pa_abs"] - outlet, "pascal", None),
            "nonnegative_delivered_flow": (point["delivered"], flow, None),
            "nonnegative_machine_flow": (point["delivered"], flow, MACHINE),
            "nonnegative_head": (point["head"], head, MACHINE),
            "minimum_speed": ((7000 - 5760) / 60, rpm, MACHINE),
            "maximum_speed": ((11600 - 7000) / 60, rpm, MACHINE),
            "surge": (point["surge"], head, MACHINE),
            "choke": (point["choke"], head, MACHINE),
            "maximum_power": (point["reserve"], "watt", DRIVE),
        })
    return verify_margins(s, expected)


def verify_summary(rows, summary, count):
    by_key = {(m["equation"], m["subject"]): m for m in summary["margins"]}
    need(len(by_key) == len(summary["margins"]) == len(rows), "Synthèse incomplète")
    for (_, equation), (name, value, time, scale, unit, subject) in rows.items():
        row = by_key[equation, subject]
        check(row["configuration_id"] == ("config_1" if name == STATION else None)
              and row["unit"] == unit and row["min_si"] == value and row["time_s"] == time
              and row["scale_si"] == scale and row["observed_steps"] == count and row["violated_steps"] == 0
              and row["first_violation_s"] is None and row["active_steps"] == (count if equation == "setpoint" else 0),
              f"Synthèse {name} {equation}")


def conditions(req, result):
    model = req["model_options"]
    need(model["reference_conditions"] == {"pressure_pa": 101325., "temperature_k": 273.15}
         and model["convective_term"] is False and model["friction"] == "nikuradse"
         and result["units"] == {"mass_flow": "kg/s", "normal_volume_flow": "m3/s", "pressure": "Pa",
                                 "pressure_basis": "absolute", "temperature": "K"}, "Références ou unités")
    commands = {name: {"command": "forced_bypass"} for name in NAMES}
    commands[STATION] = {"ambient_temperature_k": 288.15, "command": "in_service",
                         "configuration_id": "config_1", "fuel_lhv_j_kg": 50000000., "setpoint": f1.SETPOINT}
    need(req["initial"]["conditions"]["stations"] == commands, "Commandes des six stations")
    eq = result["initial_equilibrium"]
    need(req["solver_options"]["continuity_tolerance"] == 1e-12 and eq["is_equilibrium"] is True,
         "Départ stationnaire")
    for key in ("scaled_residual", "max_relative_pressure_mismatch", "max_relative_density_mismatch",
                "relative_mass_imbalance"):
        check(0 <= number(eq[key]) <= (1e-12 if key == "relative_mass_imbalance" else 1e-8), key)


def day(req, result, edges, maps):
    conditions(req, result)
    summary = result["summary"]
    need(set(summary["stations"]) == NAMES and summary["initial_time_s"] == 0
         and summary["last_accepted_time_s"] == summary["requested_end_s"] == 86400
         and summary["accepted_steps"] == len(TIMES), "Couverture des stations")
    for name in NAMES:
        expected = "compression" if name == STATION else "bypass"
        check(summary["stations"][name]["modes"] == {expected: len(TIMES)}, "Modes " + name)
    worst, minima, samples = {}, {name: {} for name in NAMES}, []
    signed = absolute = 0.
    for t, step in zip(TIMES, result["accepted_steps"], strict=True):
        need(t == step["time_s"] and set(step["compressor_stations"]) == NAMES, f"Stations à {t} s")
        residual = number(step["linepack_balance_error_kg"])
        signed += residual
        absolute += abs(residual)
        try:
            point = operating_point(maps, step["pressure_pa_abs"]["source_3"])
            s = step["compressor_stations"][STATION]
            for key, error in verify_machine(s, point, maps).items():
                worst[key] = max(error, worst.get(key, 0.))
            samples.append(point)
            for name, edge in edges.items():
                for eq, row in verify_ports(step, edge, point).items():
                    key = name, eq
                    if key not in minima[name] or row["value_si"] < minima[name][key][1]:
                        minima[name][key] = (name, row["value_si"], t, row["scale_si"], row["unit"], row["subject"])
        except Discrepancy as exc:
            raise Discrepancy(f"{t} s, {exc}") from exc
    for name, rows in minima.items():
        verify_summary(rows, summary["stations"][name], len(TIMES))
    check(summary["residual"] == {"signed_kg": signed, "absolute_kg": absolute, "coverage": COVERAGE}
          and abs(signed) <= 1e-7, "Bilan massique réseau")
    return {"steps": len(TIMES), "stations": len(NAMES), "margins_per_step": sum(map(len, minima.values())),
            "max_abs_errors": worst, "signed_kg": signed, "absolute_kg": absolute,
            "shaft_right_endpoint_j": 300 * fsum(p["shaft"] for p in samples),
            "work_j_kg": [op(p["work"] for p in samples) for op in (min, max)],
            "minimum": {k: min(p[k] for p in samples) for k in ("surge", "choke", "reserve", "delivered")}}


def verify(root, dat):
    report_raw = (root / "v1-report.json").read_bytes()
    report = decode(report_raw)
    need(report["file_sha256"] == digest((root / "v1.b14").read_bytes()) == f1.ORIGINAL, "B14 v1 requis")
    exports = root / "v1"
    maps = read_maps(dat)
    baseline = f1.audit(report, (root / "v1-ui.log").read_bytes(), exports, maps)
    check(baseline["status"] == "passed", "Station 4 ou service F1")
    rows = {r["variant"]: r for r in report["studies"] if r["network"] == f1.NAME}
    cases = {}
    for variant, control in baseline["studies"].items():
        row = rows[variant]
        need(row["browser"]["schema_version"] == "gazflow-active-day/v1" and row["browser"]["terminal_matches"]
             and row["browser"]["issues"] == row["reference_issues"] == [], "Étude v1 refusée")
        archive = read_file(exports, control["zip_sha256"], ".zip")
        req, fingerprint, network = f1.request_from_archive(archive, variant, False)
        with ZipFile(BytesIO(archive)) as z:
            need(fingerprint == NETWORK_JSON and decode(z.read("engine.json")) == ENGINE, "Moteur ou réseau du ZIP")
        result = decode(read_file(exports, control["export_sha256"], ".json"))["result"]
        try:
            cases[variant] = day(req, result, layout(network, dat), maps)
        except Discrepancy as exc:
            raise Discrepancy(f"{variant}, {exc}") from exc
    return {"status": "passed", "engine": ENGINE, "xml_sha256": FILES, "network_json_sha256": NETWORK_JSON,
            "report_sha256": digest(report_raw), "control": baseline, "cases": cases}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("transport", type=Path)
    parser.add_argument("dat", type=Path)
    args = parser.parse_args()
    try:
        result = verify(args.transport, args.dat)
    except Discrepancy as exc:
        result = {"status": "failed", "reason": str(exc)}
    except (ValueError, KeyError, TypeError, IndexError, AttributeError, OSError, ArithmeticError, ET.ParseError,
            RuntimeError, BadZipFile, ZlibError, EOFError) as exc:
        result = {"status": "incomplete", "reason": str(exc)}
    print(json.dumps(result, indent=2, allow_nan=False, ensure_ascii=False))
    return {"passed": 0, "failed": 1, "incomplete": 2}[result["status"]]


if __name__ == "__main__":
    raise SystemExit(main())
