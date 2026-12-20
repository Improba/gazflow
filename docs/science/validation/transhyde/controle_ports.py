"""Vérification indépendante des stocks relatifs aux deux ports TransHyDE."""

import json
from hashlib import sha256
from math import ceil, fsum, isclose, isfinite
from pathlib import Path
from statistics import median

from lecture import lignes

HERE = Path(__file__).resolve().parent
CASES = (3, 2, 5)


def require(ok, message):
    if not ok:
        raise ValueError(message)


def decode(payload):
    def unique(pairs):
        result = dict(pairs)
        require(len(result) == len(pairs), "Clé JSON dupliquée")
        return result

    return json.loads(payload, object_pairs_hook=unique)


def read_workbook():
    endpoints, stocks = {}, {}
    fields = {
        "P": ("Node", "B", "barg"),
        "T": ("Node", "B", "Celsius"),
        "ANM3": ("Element", "C", "mil. Nm3"),
    }
    for case in CASES:
        data = {field: {} for field in fields}
        for number, row in lignes(2, case):
            field = row.get("D")
            if row.get("G") != "Simone" or field not in fields:
                continue
            kind, column, unit = fields[field]
            key = row.get(column)
            require(
                key
                and (row.get("A"), row.get("F")) == (kind, unit)
                and key not in data[field],
                f"Cellule ambiguë ou unité incorrecte cas {case}, ligne {number}",
            )
            value = float(row["E"])
            require(isfinite(value), f"Valeur non finie cas {case}, ligne {number}")
            data[field][key] = value
        require(
            len(data["P"]) == len(data["T"]) == 2130
            and data["P"].keys() == data["T"].keys()
            and len(data["ANM3"]) == 1691
            and min(data["ANM3"].values()) > 0,
            f"Couverture de la feuille {case} invalide",
        )
        endpoints[case] = {
            node: (1e5 * (value + 1.01325), data["T"][node] + 273.15)
            for node, value in data["P"].items()
        }
        stocks[case] = data["ANM3"]
    require(
        all(stock.keys() == stocks[3].keys() for stock in stocks.values()),
        "Appariement incomplet",
    )
    return endpoints, stocks


def expected_inputs(endpoints, pipes):
    for case in CASES:
        for identifier in sorted(pipes):
            inlet, outlet = identifier.split("^")
            p, t = zip(
                *(endpoints[case][node] for node in (inlet, outlet)), strict=True
            )
            require(min(*p, *t) > 0, f"État non physique cas {case}/{identifier}")
            yield {"id": f"{case}:{identifier}", "p": list(p), "t": list(t)}


def verify_runs(endpoints, pipes):
    source, first, second = (
        (HERE / name).read_bytes()
        for name in ("ports-in.jsonl", "ports1.jsonl", "ports2.jsonl")
    )
    require(first == second, "Les deux sorties Rust diffèrent")
    require(
        all(blob.endswith(b"\n") for blob in (source, first, second)), "Journal tronqué"
    )
    outputs = {}
    altered_by_temperature = []
    for raw, observed, expected in zip(
        source.splitlines(),
        first.splitlines(),
        expected_inputs(endpoints, pipes),
        strict=True,
    ):
        actual = decode(raw)
        require(
            actual == expected and set(actual) == {"id", "p", "t"},
            f"Entrée autre que l’identifiant et les deux états terminaux {expected['id']}",
        )
        record = decode(observed)
        identifier = record["id"]
        require(
            set(record) == {"id", "ports", "uniform"}
            and identifier == expected["id"]
            and identifier not in outputs,
            f"Sortie non appariée {identifier}",
        )
        result = record["ports"], record["uniform"]
        require(
            all(
                type(value) in (float, int) and isfinite(value) and value > 0
                for value in result
            ),
            f"Masse non physique {identifier}",
        )
        cold = actual["t"] == [283.15, 283.15]
        if cold:
            require(
                record["ports"] == record["uniform"],
                f"Les variantes divergent à 10 °C {identifier}",
            )
        elif record["ports"] != record["uniform"]:
            altered_by_temperature.append(identifier)
        outputs[identifier] = record
    require(len(outputs) == 5073, "Effectif incomplet dans les journaux")
    return (
        outputs,
        sha256(source).hexdigest(),
        sha256(first).hexdigest(),
        altered_by_temperature,
    )


def summarize(stocks, endpoints, outputs, case, variant):
    base, observed = stocks[3], stocks[case]
    total, base_total = fsum(observed.values()), fsum(base.values())
    rows = []
    for pipe, target in observed.items():
        ratio = outputs[f"{case}:{pipe}"][variant] / outputs[f"3:{pipe}"][variant]
        estimate = base[pipe] * ratio
        rows.append(
            {
                "name": pipe,
                "delta_nm3": 1e6 * (estimate - target),
                "error_pct": 100 * (estimate - target) / target,
            }
        )
    absolute = sorted(abs(r["error_pct"]) for r in rows)
    net = fsum(r["delta_nm3"] for r in rows)
    estimate = total + net / 1e6
    hot = [
        row
        for row in rows
        if any(
            abs(endpoints[case][node][1] - 283.15) > 0.001
            for node in row["name"].split("^")
        )
    ]
    return {
        "case": case,
        "law": variant,
        "n": len(rows),
        "observed_million_nm3": total,
        "estimated_million_nm3": estimate,
        "weighted_abs_pct": fsum(abs(r["delta_nm3"]) for r in rows) * 1e-4 / total,
        "signed_pct": net * 1e-4 / total,
        "median_pct": median(absolute),
        "p95_pct": absolute[ceil(0.95 * len(rows)) - 1],
        "max_abs_pct": absolute[-1],
        "worst": sorted(rows, key=lambda row: abs(row["error_pct"]), reverse=True)[:5],
        "max_nm3": max(rows, key=lambda row: abs(row["delta_nm3"])),
        "hot": hot,
        "observed_ratio_to_case_3": total / base_total,
        "estimated_ratio_to_case_3": estimate / base_total,
    }


def agree(actual, expected):
    if type(expected) is float:
        return isclose(actual, expected, rel_tol=1e-8, abs_tol=2e-9)
    if isinstance(expected, list):
        return len(actual) == len(expected) and all(
            agree(a, b) for a, b in zip(actual, expected, strict=True)
        )
    if isinstance(expected, dict):
        return all(
            key in actual and agree(actual[key], value)
            for key, value in expected.items()
        )
    return actual == expected


def main():
    endpoints, stocks = read_workbook()
    # La sélection des conduites vient du cas 3. Les valeurs ANM3 des cas 2 et 5
    # ne sont utilisées qu’après vérification du lot moteur, comme références de comparaison.
    outputs, input_hash, output_hash, hot = verify_runs(endpoints, stocks[3].keys())
    official = {
        (row["case"], row["law"]): row
        for row in decode((HERE / "comparaison-ports.json").read_bytes())
    }
    calculated = [
        summarize(stocks, endpoints, outputs, case, law)
        for case in (2, 5)
        for law in ("uniform", "ports")
    ]
    require(len(official) == len(calculated), "Comparaisons publiées incomplètes")
    for row in calculated:
        for key, expected in official[row["case"], row["law"]].items():
            require(
                agree(row[key], expected),
                f"Divergence cas {row['case']}/{row['law']}/{key}",
            )
    report = {
        "inputs": len(outputs),
        "input_keys": ["id", "p", "t"],
        "engine_inputs_verified_from_workbook": True,
        "case_2_5_stock_absent_from_engine_inputs": True,
        "two_outputs_byte_equal": True,
        "inputs_sha256": input_hash,
        "outputs_sha256": output_hash,
        "changed_output_at_non_uniform_temperature": hot,
        "comparisons_verified": len(calculated),
        "comparisons": calculated,
    }
    print(json.dumps(report, indent=2, allow_nan=False, ensure_ascii=False))


if __name__ == "__main__":
    main()
