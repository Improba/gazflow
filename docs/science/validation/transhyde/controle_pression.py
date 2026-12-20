"""Vérifie l'essai de pression sans lire les scripts d'estimation TransHyDE."""

import json
from collections import Counter
from decimal import Decimal
from hashlib import sha256
from math import ceil, fsum, isclose, isfinite
from pathlib import Path
from statistics import median
from struct import pack, unpack

from lecture import lignes

HERE = Path(__file__).resolve().parent
FIELDS = {
    "P": ("Node", "B", "barg"),
    "M": ("Element", "C", "MW"),
    "ANM3": ("Element", "C", "mil. Nm3"),
}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def number(value):
    return type(value) in (float, int) and isfinite(value)


def decode(payload):
    def unique(pairs):
        rows = dict(pairs)
        require(len(rows) == len(pairs), "Clé JSON dupliquée")
        return rows

    return json.loads(payload, object_pairs_hook=unique)


def sheets():
    for workbook in (1, 2):
        labels = dict(lignes(workbook, 0))
        for case in (2, 3):
            header = labels[case + 13]
            require(
                (header["B"], header["D"], header["G"], header["H"])
                == (f"Case_{case}", "2045", "GERG-2008", "Nikuradze"),
                "Cas ou loi de frottement inattendue",
            )
    result = {}
    for case in (2, 3):
        table = {field: {} for field in FIELDS}
        pressure_decimals = {}
        for number_in_sheet, row in lignes(2, case):
            field = row.get("D")
            if row.get("G") != "Simone" or field not in FIELDS:
                continue
            kind, column, unit = FIELDS[field]
            key = row.get(column)
            require(
                key
                and (row.get("A"), row.get("F")) == (kind, unit)
                and key not in table[field],
                f"Entrée ambiguë cas {case}, ligne {number_in_sheet}",
            )
            value = float(row["E"])
            require(
                number(value), f"Nombre invalide cas {case}, ligne {number_in_sheet}"
            )
            table[field][key] = value
            if field == "P":
                pressure_decimals[key] = Decimal(row["E"])
        require(
            len(table["P"]) == 2130 and len(table["ANM3"]) == 1691,
            f"Couverture de la feuille {case} invalide",
        )
        result[case] = (table, pressure_decimals)
    require(
        result[2][0]["ANM3"].keys() == result[3][0]["ANM3"].keys(),
        "Listes de tronçons divergentes",
    )
    return result


def inputs(sourced):
    baseline, gauges = sourced[3]
    target = sourced[2][0]
    rejected = Counter()
    accepted = {}
    rounding_disagreements = []
    for line in sorted(baseline["ANM3"]):
        first, second = line.split("^")
        p = 1e5 * (baseline["P"][first] + 1.01325)
        q = 1e5 * (baseline["P"][second] + 1.01325)
        x = 1e5 * (target["P"][first] + 1.01325)
        fa, fb = baseline["M"][line], target["M"][line]
        if abs(fa) < 1:
            rejected["débit faible"] += 1
            continue
        dp = p - q
        if (abs(dp) < 100) != (abs(gauges[first] - gauges[second]) < Decimal("0.001")):
            rounding_disagreements.append(line)
        if abs(dp) < 100:
            rejected["chute faible"] += 1
            continue
        if (dp > 0) != (fa > 0):
            rejected["sens incompatible"] += 1
            continue
        accepted[line] = {"id": line, "p": p, "q": q, "x": x, "fa": fa, "fb": fb}
    return accepted, rejected, rounding_disagreements


def check_runs(accepted):
    input_data, run1, run2 = (
        (HERE / name).read_bytes()
        for name in ("pression-in.jsonl", "pression1.jsonl", "pression2.jsonl")
    )
    require(run1 == run2, "Les deux sorties Rust diffèrent")
    require(input_data.endswith(b"\n") and run1.endswith(b"\n"), "Journal tronqué")
    outputs = {}
    calibration_replays = []
    reversals = []
    wrong_prediction_direction = []
    for raw, calculated, expected in zip(
        input_data.splitlines(), run1.splitlines(), accepted.values(), strict=True
    ):
        actual = decode(raw)
        require(
            set(actual) == {"id", "p", "q", "x", "fa", "fb"} and actual == expected,
            f"Entrée étrangère ou pression non conforme {expected['id']}",
        )
        result = decode(calculated)
        name = expected["id"]
        require(
            set(result) == {"id", "pred", "replay"}
            and result["id"] == name
            and name not in outputs,
            f"Sortie non appariée {name}",
        )
        predicted, replay = (result[field] for field in ("pred", "replay"))
        if predicted is not None:
            require(
                number(predicted)
                and 1e5 <= predicted <= 15e6
                and number(replay)
                and abs(replay - expected["q"]) < 0.01,
                f"Prédiction ou rejeu invalide {name}",
            )
            calibration_replays.append(abs(replay - expected["q"]))
            predicted_drop = expected["x"] - predicted
            fb = expected["fb"]
            if abs(predicted_drop) > 1e-5 and (
                fb == 0 or (predicted_drop > 0) != (fb > 0)
            ):
                wrong_prediction_direction.append(name)
            if expected["fa"] * fb < 0:
                reversals.append(name)
        outputs[name] = predicted
    return (
        outputs,
        {
            "input_sha256": sha256(input_data).hexdigest(),
            "output_sha256": sha256(run1).hexdigest(),
            "two_outputs_byte_equal": True,
            "calibration_replay_max_pa": max(calibration_replays, default=None),
            "reversed_ids": reversals,
            "direction_inconsistencies": wrong_prediction_direction,
        },
    )


def error_stats(errors):
    ordered = sorted(errors, key=lambda row: row[1])
    values = [pair[1] for pair in ordered]
    return {
        "n": len(values),
        "median_pa": median(values),
        "p95_pa": values[ceil(0.95 * len(values)) - 1],
        "mae_pa": fsum(values) / len(values),
        "worst": list(ordered[-1]),
    }


def groups(cases):
    def measure(arms):
        return {
            "gazflow": error_stats([(row["id"], row["error_pa"]) for row in arms]),
            "same_drop": error_stats(
                [(row["id"], row["baseline_error_pa"]) for row in arms]
            ),
            "reversed_flow": sum(row["reversed"] for row in arms),
        }

    return measure(cases), measure([row for row in cases if row["changed"]])


def quantization(gauge):
    code = unpack(">I", pack(">f", gauge))[0]
    stored = unpack(">f", pack(">I", code))[0]
    upper_neighbor = unpack(">f", pack(">I", code + 1))[0]
    return stored == gauge, 1e5 * abs(upper_neighbor - stored)


def score(accepted, outputs, source):
    target = source[2][0]["P"]
    rows = []
    failed = []
    equal_ends = []
    reversed_drops = []
    for name, predicted in outputs.items():
        request = accepted[name]
        if predicted is None:
            failed.append(name)
            continue
        _, second = name.split("^")
        gauge = target[second]
        exact_binary32, ulp_pa = quantization(gauge)
        # La valeur cible n'est extraite qu'ici, après validation des entrées du moteur.
        pressure = 1e5 * (gauge + 1.01325)
        if request["x"] == pressure:
            equal_ends.append(name)
        fa, fb = request["fa"], request["fb"]
        if fa * fb < 0:
            reversed_drops.append(abs(request["x"] - predicted))
        rows.append(
            {
                "id": name,
                "error_pa": abs(predicted - pressure),
                "baseline_error_pa": abs(
                    request["x"] - (request["p"] - request["q"]) - pressure
                ),
                "changed": abs(fb - fa) >= abs(fa) / 10,
                "reversed": fa * fb < 0,
                "signed_flow_mw": [fa, fb],
                "target_binary32_exact": exact_binary32,
                "target_ulp_pa": ulp_pa,
                "predicted_pa": predicted,
                "observed_pa": pressure,
            }
        )
    whole, changed = groups(rows)
    resolution = {
        "target_pressures_exact_binary32": sum(
            row["target_binary32_exact"] for row in rows
        ),
        "target_pressure_ulp_min_pa": min(row["target_ulp_pa"] for row in rows),
        "target_pressure_ulp_median_pa": median(row["target_ulp_pa"] for row in rows),
        "target_pressure_ulp_max_pa": max(row["target_ulp_pa"] for row in rows),
        "errors_at_or_below_one_ulp": sum(
            row["error_pa"] <= row["target_ulp_pa"] for row in rows
        ),
        "errors_at_or_below_half_ulp": sum(
            row["error_pa"] <= row["target_ulp_pa"] / 2 for row in rows
        ),
        "errors_over_100_pa": sum(row["error_pa"] > 100 for row in rows),
        "second_pressure_coincidentally_equals_first": equal_ends,
        "reversed_flow_min_absolute_predicted_drop_pa": min(
            reversed_drops, default=None
        ),
        "reversed_flow_error_stats": error_stats(
            [(row["id"], row["error_pa"]) for row in rows if row["reversed"]]
        ),
    }
    return (
        {"failed": failed, "all": whole, "changed": changed},
        resolution,
        sorted(rows, key=lambda r: r["error_pa"], reverse=True)[:5],
    )


def agree(a, b):
    if isinstance(b, dict):
        return a.keys() == b.keys() and all(
            agree(a[key], value) for key, value in b.items()
        )
    if isinstance(b, list):
        return len(a) == len(b) and all(agree(x, y) for x, y in zip(a, b, strict=True))
    if type(b) is float:
        return isclose(a, b, rel_tol=1e-10, abs_tol=2e-8)
    return a == b


def main():
    source = sheets()
    accepted, omitted, rounding = inputs(source)
    outputs, identity = check_runs(accepted)
    result, resolution, largest = score(accepted, outputs, source)
    result.update(total=len(source[3][0]["ANM3"]), omitted=dict(omitted))
    official = decode((HERE / "comparaison-pression.json").read_bytes())
    require(agree(result, official), "Les statistiques publiées divergent")
    require(
        not identity["direction_inconsistencies"],
        "Direction des pressions prédites incompatible avec le débit",
    )
    require(
        result["all"]["reversed_flow"] == len(identity["reversed_ids"]),
        "Changements de sens incompatibles",
    )
    identity["decimal_cutoff_disagreements"] = rounding
    identity["case_2_second_port_excluded_from_all_inputs"] = True
    summary = {
        "comparaison": result,
        "identity": identity,
        "rounding": resolution,
        "largest_residuals": largest,
    }
    print(json.dumps(summary, indent=2, allow_nan=False, ensure_ascii=False))


if __name__ == "__main__":
    main()
