#!/usr/bin/env python3
"""Acquiert les mesures CH4/H2 C01 et compare trois implémentations sur les mêmes états."""

import argparse
from collections import Counter, defaultdict
from decimal import Decimal
from hashlib import sha256
import json
import math
from pathlib import Path
import re
from statistics import median
import subprocess


SOURCE_MANIFEST = (
    Path(__file__).resolve().parents[1]
    / "docs/science/validation/cases/h2-binary-thermophysics/sources.json"
)
DENSITY = "density_kg_m3"
SOUND = "speed_of_sound_m_s"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def checksum(raw):
    return sha256(raw).hexdigest()


def json_bytes(value):
    return json.dumps(value, ensure_ascii=False, allow_nan=False, sort_keys=True).encode()


def confirmed_input(path, url, expected):
    if path.is_file():
        raw = path.read_bytes()
    else:
        raw = subprocess.check_output([
            "curl", "--fail", "--location", "--silent", "--show-error", "--max-time", "60", url,
        ])
        require(checksum(raw) == expected, f"Empreinte téléchargée inattendue : {url}")
        path.write_bytes(raw)
    require(checksum(raw) == expected, f"Version inattendue : {path}")
    return raw


def extract_density(raw):
    thermo = json.loads(raw)
    compounds = {item["RegNum"]["nOrgNum"]: item["sCommonName"][0] for item in thermo["Compound"]}
    (series,) = thermo["PureOrMixtureData"]
    (prop,) = series["Property"]
    require(compounds == {1: "methane", 2: "hydrogen"}
            and prop["PropPhaseID"]["ePropPhase"] == "Gas"
            and prop["Property-MethodID"]["PropertyGroup"]["VolumetricProp"]["ePropName"] == "Mass density, kg/m3"
            and prop["CombinedUncertainty"]["nCombUncertLevOfConfid"] == 95, "Métadonnées de densité inattendues")
    columns = {item["nVarNumber"]: item["VariableID"] for item in series["Variable"]}
    require(
        (columns[1]["VariableType"]["eTemperature"], columns[2]["VariableType"]["ePressure"],
         columns[3]["VariableType"]["eComponentComposition"], columns[3]["RegNum"]["nOrgNum"])
        == ("Temperature, K", "Pressure, kPa", "Mole fraction", 1),
        "Unités ou composant des entrées ThermoML inattendus",
    )
    cases = []
    counts = Counter()
    for index, row in enumerate(series["NumValues"], 1):
        inputs = {item["nVarNumber"]: item["nVarValue"] for item in row["VariableValue"]}
        (observed,) = row["PropertyValue"]
        methane = Decimal(str(inputs[3]))
        counts[methane] += 1
        cases.append({
            "id": f"rho-{index:03d}",
            "property": DENSITY,
            "pressure_pa_abs": int(inputs[2]) * 1000,
            "temperature_k": inputs[1],
            "x_h2": float(1 - methane),
            "observed": observed["nPropValue"],
            "expanded_uncertainty": observed["CombinedUncertainty"]["nCombExpandUncertValue"],
        })
        require(inputs[2] == int(inputs[2]), f"Pression ThermoML non entière en kPa au point {index}")
    require(counts == {Decimal("0.94991"): 138, Decimal("0.90003"): 136, Decimal("0.49968"): 117},
            "Grille ThermoML incomplète")
    return cases


def extract_acoustics(path):
    text = subprocess.check_output(["pdftotext", "-layout", str(path), "-"], text=True)
    require("uncertainty of 220 parts in 106" in text, "Incertitude acoustique inattendue")
    composition = re.search(
        r"(?m)^\s*Hydrogen\s*\n\s*(\d+\.\d+)\s+(\d+\.\d+)\s+(\d+\.\d+)\s+"
        r"(\d+\.\d+)\s+(\d+\.\d+)\s+(\d+\.\d+)\s*$", text,
    )
    require(composition is not None, "Composition exacte du tableau 1 introuvable")
    fractions = [Decimal(value) / 100 for value in composition.groups()]
    selected = {
        5: ("0.49428", "4.98398", "8.99078"),
        6: ("0.47257", "4.97623", "9.00822"),
        7: ("0.43980", "5.12235", "9.17651"),
    }
    cases = []
    for table, pressures in selected.items():
        tab = re.split(rf"(?m)^\s*Table {table}\. Experimental speed of sound", text, maxsplit=1)[1]
        at_300 = tab.split("T = 300.00 K", 1)[1].split("T = 325", 1)[0]
        for index, pressure in enumerate(pressures, 1):
            # In tables 5 to 7 the 300 K points occupy the right-hand four columns.
            rows = [line.split() for line in at_300.splitlines()]
            matches = [tokens for tokens in rows if len(tokens) == 8 and tokens[4] == pressure]
            require(len(matches) == 1, f"Table {table}, p={pressure} MPa : ligne ambiguë")
            measured = Decimal(matches[0][5])
            cases.append({
                "id": f"w-t{table}-{index}",
                "property": SOUND,
                "pressure_pa_abs": int(Decimal(pressure) * 1_000_000),
                "temperature_k": 300.0,
                "x_h2": float(fractions[(table - 5) * 2]),
                "x_h2_expanded_uncertainty": float(fractions[(table - 5) * 2 + 1]),
                "observed": float(measured),
                "expanded_uncertainty": float(measured * Decimal("0.000220")),
            })
    return cases


def check_inputs(points, manifest):
    expected = Counter({
        DENSITY: manifest["density"]["expected_points"], SOUND: manifest["acoustics"]["expected_points"],
    })
    require(Counter(row["property"] for row in points) == expected, "Corpus incomplet")
    require(len({row["id"] for row in points}) == len(points), "Identifiant de mesure en double")
    for row in points:
        require(0 < row["x_h2"] < 1 and all(
            math.isfinite(row[key]) and row[key] > 0
            for key in ("temperature_k", "pressure_pa_abs", "observed", "expanded_uncertainty")
        ), f"Entrées invalides : {row['id']}")


def prepare(manifest, cache, output):
    cache.mkdir(parents=True, exist_ok=True)
    output.mkdir(parents=True, exist_ok=True)
    density, acoustics = manifest["density"], manifest["acoustics"]
    density_points = extract_density(confirmed_input(cache / "density.json", density["url"], density["sha256"]))
    pdf = cache / "acoustics.pdf"
    confirmed_input(pdf, acoustics["url"], acoustics["sha256"])
    acoustic_points = extract_acoustics(pdf)
    points = density_points + acoustic_points
    check_inputs(points, manifest)
    nist = manifest["nist"]
    base = f"https://raw.githubusercontent.com/usnistgov/AGA8/{nist['revision']}/AGA8CODE/C"
    for filename, digest in nist["files"].items():
        confirmed_input(cache / filename, f"{base}/{filename}", digest)
    density_payload = b"\n".join(map(json_bytes, density_points)) + b"\n"
    acoustic_payload = b"\n".join(map(json_bytes, acoustic_points)) + b"\n"
    require(checksum(density_payload) == density["normalized_sha256"]
            and checksum(acoustic_payload) == acoustics["normalized_sha256"],
            "L'extraction n'a pas reproduit les deux séries normalisées")
    normalized = density_payload + acoustic_payload
    require(checksum(normalized) == manifest["normalized_points_sha256"],
            "L'extraction n'a pas reproduit les 400 états normalisés")
    (output / "points.jsonl").write_bytes(normalized)
    with (output / "nist.in").open("w", encoding="ascii") as stream:
        for point in points:
            x_h2 = point["x_h2"]
            state = [point["pressure_pa_abs"], point["temperature_k"], 1 - x_h2, *([0] * 13), x_h2, *([0] * 6)]
            stream.write(" ".join(map(str, state)) + "\n")


def read_points(path):
    return [json.loads(line) for line in path.read_bytes().splitlines()]


def read_nist_output(path):
    values = [[float(column) for column in line.split()] for line in path.read_text().splitlines()]
    require(all(len(row) == 10 for row in values), "Sonde C++ NIST à dix colonnes attendue")
    return [{DENSITY: row[1], SOUND: row[5]} for row in values]


def alternative_values(points, specification):
    import CoolProp.CoolProp as cp

    require(cp.get_global_param_string("version") == specification["version"]
            and cp.get_global_param_string("gitrevision") == specification["revision"],
            "Version de CoolProp différente de la version figée")
    function = cp.get_mixture_binary_pair_data("1333-74-0", "74-82-8", "function")
    require(function == specification["departure_function"], "Fonction binaire Beckmüller indisponible")
    state = cp.AbstractState(specification["backend"], "Methane&Hydrogen")
    state.specify_phase(cp.iphase_gas)
    for point in points:
        fraction = point["x_h2"]
        state.set_mole_fractions([1 - fraction, fraction])
        state.update(cp.PT_INPUTS, point["pressure_pa_abs"], point["temperature_k"])
        require(math.isclose(state.p(), point["pressure_pa_abs"], rel_tol=1e-8),
                f"{point['id']} : la racine HEOS ne reproduit pas la pression")
        yield state.rhomass() if point["property"] == DENSITY else state.speed_sound()


def domain_groups(row):
    x = "H2_5" if row["x_h2"] < 0.075 else "H2_10" if row["x_h2"] < 0.3 else "H2_50"
    p = row["pressure_pa_abs"]
    pressure = "p_0_5_MPa" if p <= 5e6 else "p_5_12_MPa" if p <= 12e6 else "p_gt_12_MPa"
    temperature = "T_le_260_K" if row["temperature_k"] <= 260 else "T_gt_260_K"
    return (
        ("overall",), ("composition", x), ("pressure", pressure), ("temperature", temperature),
        ("joint", x, pressure, temperature),
    )


def metrics(rows, model):
    errors = [row["models"][model]["residual_relative_pct"] for row in rows]
    absolute = sorted(map(abs, errors))
    si_errors = [row["models"][model]["residual_si"] for row in rows]
    abs_si = sorted(map(abs, si_errors))
    uncertainties = [row["expanded_uncertainty"] for row in rows]
    p95_index = math.ceil(0.95 * len(errors)) - 1
    return {
        "n": len(errors),
        "signed_mean_si": math.fsum(si_errors) / len(errors),
        "p95_absolute_si": abs_si[p95_index],
        "max_absolute_si": abs_si[-1],
        "signed_mean_relative_pct": math.fsum(errors) / len(errors),
        "median_absolute_relative_pct": median(absolute),
        "p95_absolute_relative_pct": absolute[p95_index],
        "max_absolute_relative_pct": absolute[-1],
        "expanded_measurement_uncertainty_min_si": min(uncertainties),
        "expanded_measurement_uncertainty_max_si": max(uncertainties),
        "above_expanded_measurement_uncertainty": sum(
            row["models"][model]["above_expanded_measurement_uncertainty"] for row in rows
        ),
    }


def compare(manifest, directory, output):
    points_file = directory / "points.jsonl"
    require(checksum(points_file.read_bytes()) == manifest["normalized_points_sha256"],
            "Empreinte des entrées normalisées différente du corpus C01")
    points = read_points(points_file)
    check_inputs(points, manifest)
    rust = read_points(directory / "rust.jsonl")
    nist = read_nist_output(directory / "nist.out")
    require(len(rust) == len(nist) == len(points), "Résultats absents ou incomplets")
    alternative = alternative_values(points, manifest["alternative"])
    groups = defaultdict(list)
    rows = []
    largest_delta = {DENSITY: 0.0, SOUND: 0.0}
    for point, direct, nist_point, heos in zip(points, rust, nist, alternative, strict=True):
        kind = point["property"]
        require(direct["id"] == point["id"], "Ordre ou identifiants GERG incompatibles")
        require(abs(direct[kind] - nist_point[kind]) <= 1e-6 * nist_point[kind],
                f"{point['id']} : désaccord d'implémentation au seuil historique de 1e-6 relatif")
        largest_delta[kind] = max(largest_delta[kind], abs(direct[kind] - nist_point[kind]))
        models = {}
        for model, value in (("gazflow_gerg2008", direct[kind]), ("nist_gerg2008", nist_point[kind]),
                             ("coolprop_heos_beckmueller2021", heos)):
            require(math.isfinite(value) and value > 0, f"{point['id']} : résultat invalide de {model}")
            residual = value - point["observed"]
            models[model] = {
                "calculated": value,
                "residual_si": residual,
                "residual_relative_pct": 100 * residual / point["observed"],
                "above_expanded_measurement_uncertainty": abs(residual) > point["expanded_uncertainty"],
            }
        row = {**point, "models": models}
        for group in domain_groups(point):
            groups[(kind, *group)].append(row)
        rows.append(row)
    summaries = [
        {"property": key[0], "domain": list(key[1:]),
         "models": {model: metrics(group, model) for model in group[0]["models"]}}
        for key, group in sorted(groups.items())
    ]
    ideal = json.loads((directory / "ideal-throttle.json").read_bytes())
    require(ideal["model"] == "ideal_constant_cp" and ideal["enthalpy_difference_j_kg"] == 0
            and ideal["joule_thomson_k_pa"] == 0
            and ideal["inlet_pa_abs"] == 10e6 and ideal["outlet_pa_abs"] == 1e6
            and ideal["temperature_k"] == 300 and ideal["x_h2"] == 0.10
            and math.isclose(ideal["density_ratio"], 0.1, rel_tol=0.0, abs_tol=1e-14),
            "Le cas limite de détente idéale est incomplet ou incorrect")
    report = {
        "schema_version": "gazflow-h2-binary-report/v1",
        "sources_manifest_sha256": checksum(SOURCE_MANIFEST.read_bytes()),
        "points_sha256": checksum(points_file.read_bytes()),
        "rust_nist_max_absolute_difference_si": largest_delta,
        "ideal_throttle": ideal,
        "groups": summaries,
        "points": rows,
    }
    output.write_text(json.dumps(report, indent=2, ensure_ascii=False, allow_nan=False) + "\n")
    for item in summaries:
        if item["domain"] == ["overall"]:
            print(item["property"], json.dumps(item["models"], ensure_ascii=False))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    acquisition = commands.add_parser("prepare")
    acquisition.add_argument("--cache", type=Path, required=True, help="Fichiers originaux épinglés")
    acquisition.add_argument("--output", type=Path, required=True, help="Répertoire des entrées normalisées")
    analysis = commands.add_parser("compare")
    analysis.add_argument("--input", type=Path, required=True, help="Entrées et sorties des sondes")
    analysis.add_argument("--output", type=Path, required=True, help="Rapport JSON par cas et domaine")
    args = parser.parse_args()
    manifest = json.loads(SOURCE_MANIFEST.read_bytes())
    require(manifest["schema_version"] == "gazflow-h2-binary-sources/v1", "Manifeste C01 incompatible")
    if args.action == "prepare":
        prepare(manifest, args.cache, args.output)
    else:
        compare(manifest, args.input, args.output)


if __name__ == "__main__":
    main()
