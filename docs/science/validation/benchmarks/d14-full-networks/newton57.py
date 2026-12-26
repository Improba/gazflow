"""Relecture S3 des journées D14, sur la grille commune, sans interpolation."""

import argparse
from hashlib import sha256
import json
from math import isfinite
from pathlib import Path
import re

P, Q, M = "pressure_pa_abs", "mass_flow_kg_s", "linepack_kg"
ESTIMATORS = ("step_doubling", "embedded")
ARMS = ("base", "reference", "candidate", "refresh")
DAY = 86400
COMMON = range(300, DAY + 1, 300)
FIELDS = ("accepted_steps", "rejected_steps", "implicit_stages", "factorizations",
          "linepack_balance_error_kg", "max_local_balance_error_kg_s",
          "max_local_relative_imbalance", "terminal_state_hash")


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def number(x):
    return type(x) in (float, int) and isfinite(x)


def digest(x):
    return isinstance(x, str) and re.fullmatch("[a-f0-9]{64}", x)


def read_verified(path, expected):
    data = path.read_bytes()
    require(sha256(data).hexdigest() == expected, f"Empreinte incohérente de {path}")
    return json.loads(data)


def trajectory(dump, step):
    require(len(dump) == DAY // step, "Nombre de pas incomplet")
    signature = None
    result = {}
    for t, sample in zip(range(step, DAY + 1, step), dump, strict=True):
        require(sample["time_s"] == t, "Date absente, dédoublée ou décalée")
        p, q = sample[P], sample[Q]
        require(len(p) == 135 and len(q) == 170 and abs(p["source_1"] - 6e6) < 0.01,
                "Topologie ou pression d'entrée modifiée")
        if signature is None:
            signature = (p.keys(), q.keys())
        require(signature == (p.keys(), q.keys()) and all(number(x) and x > 0 for x in p.values())
                and all(map(number, q.values())) and number(sample[M]) and sample[M] > 0,
                "Objet absent ou valeur physique invalide")
        if t in COMMON:
            result[t] = sample
    return result


def read(root, name, arm, estimator, step):
    meta = json.loads((root / f"{name}-meta.json").read_bytes())
    record = read_verified(root / f"{name}.json", meta["record_sha256"])
    dump = read_verified(root / f"{name}-dump.json", meta["dump_sha256"])
    inputs, stats = inspect_run(record, meta, name, arm, estimator, step)
    return inputs, stats, trajectory(dump, step)


def inspect_run(record, meta, name, arm, estimator, step):
    record = record.copy()
    require(meta["newton"] == arm and meta["estimator"] == estimator and meta["max_seconds"] == step
            and meta["pipe_storage"] == "thermal_relaxation" and meta["profile"] == "release"
            and digest(meta["binary_sha256"]), f"{name} paramètres incohérents")
    duration = record.pop("duration_ms")
    require(all(number(x) and x > 0 for x in (duration, meta["peak_rss_kib"], meta["cpu_s"], meta["elapsed_s"]))
            and duration <= 1000 * meta["elapsed_s"], f"{name} ressources incohérentes")
    outcome = record.pop("outcome")
    detail = record.pop("detail")
    stations = record["station_commands"]
    require(record["dataset"] == "GasLib-135" and record["scenario"] == "published_flows"
            and record["study"] == "transient" and record["nomination"] == "nomination_1"
            and record["worker_budget"] == record["rayon_threads"] == 2 and record["budget_ms"] == 2000
            and outcome == ("within_budget" if duration < 2000 else "over_budget")
            and record["pressure_boundaries"] == {"source_1": 6e6} and record["mass_boundaries"] == 104
            and len(stations) == 29 and all(v["command"] == "forced_bypass" for v in stations.values())
            and detail["station_modes_at_end"] == dict.fromkeys(stations, "bypass")
            and detail["accepted_mode_changes"] == 0 and detail["simulated_seconds"] == DAY
            and detail["cells"] == 3533 and detail["physical_pipes"] == 141,
            f"{name} cas ou durée modifiés")
    timing = detail["timing"]
    phases = timing["calls_ns"]
    n = DAY // step
    stages = 6 * n if estimator == "step_doubling" else 2 * n + 4
    require(detail["accepted_steps"] == n and detail["rejected_steps"] == 0
            and detail["implicit_stages"] == stages == phases["newton_total"][0]
            and detail["factorizations"] == phases["factorization"][0]
            and all(type(x) is int and x > 0 for x in (
                phases["linear_solve"][0], phases["assembly"][0], timing["gerg_evaluations"],
                detail["factorizations"]))
            and all(number(x) and x >= 0 for pair in phases.values() for x in pair)
            and all(number(detail[key]) for key in FIELDS[:-1]), f"{name} compteurs incohérents")
    if arm != "base":
        require(phases["assembly"][0] == phases["assembly_jacobian"][0] + phases["assembly_residual"][0],
                f"{name} assemblages incohérents")
        require(("newton_predicted_trial" in phases) == (arm == "candidate")
                and ("newton_refresh" not in phases or arm == "refresh"), f"{name} expérience inattendue")
    require(set(record["input_hashes"]) == {f"GasLib-135.{ext}" for ext in ("net", "cs", "scn")}
            and all(map(digest, (*record["input_hashes"].values(), record["conditions_hash"],
                                 record["network_hash"], timing["samples_sha256"],
                                 detail["terminal_state_hash"]))), f"{name} empreinte absente")
    stats = {key: detail[key] for key in FIELDS}
    stats.update(meta, duration_ms=duration, samples_sha256=timing["samples_sha256"],
                 gerg_evaluations=timing["gerg_evaluations"], calls_ns=phases)
    return record, stats


def compare(left, right):
    """Maxima absolus et emplacement de la première occurrence. Aucune interpolation."""
    require(list(left) == list(right) == list(COMMON), "Grilles différentes ou incomplètes")
    peaks = {}
    for t in COMMON:
        a, b = left[t], right[t]
        for field in (P, Q, M):
            if field == M:
                delta, point = abs(a[field] - b[field]), None
            else:
                require(a[field].keys() == b[field].keys(), "Identifiants différents entre deux calculs")
                delta, point = max((abs(x - b[field][k]), k) for k, x in a[field].items())
            if field not in peaks or delta > peaks[field]["absolute"]:
                peaks[field] = dict(absolute=delta, time_s=t, point=point)
    return peaks


def reduction(a, b):
    """Les diagnostics et les échantillons complets priment sur les seuls maxima du dump."""
    identity = (*FIELDS, "samples_sha256", "dump_sha256", "gerg_evaluations")
    return dict(
        identical=all(a[k] == b[k] for k in identity),
        same_samples=a["samples_sha256"] == b["samples_sha256"],
        same_observables=a["dump_sha256"] == b["dump_sha256"],
        saved_assemblies=a["calls_ns"]["assembly"][0] - b["calls_ns"]["assembly"][0],
        saved_solves=a["calls_ns"]["linear_solve"][0] - b["calls_ns"]["linear_solve"][0],
        additional_factorizations=b["factorizations"] - a["factorizations"],
        simulation_change_percent=100 * (b["duration_ms"] / a["duration_ms"] - 1),
    )


def audit(root):
    runs, series, comparisons, binaries = {}, {}, {}, {}
    inputs = None
    variants = [(f"{a}-{e}", a, e, 300) for e in ESTIMATORS for a in ARMS]
    fine = "reference-75-step_doubling"
    variants.extend((f"reference-{step}-step_doubling", "reference", "step_doubling", step)
                    for step in (150, 75))
    for name, arm, estimator, step in variants:
        identity, stats, probes = read(root, name, arm, estimator, step)
        if inputs is None:
            inputs = identity
        require(inputs == identity, f"{name} entrées ou budget modifiés")
        build = "base" if arm == "base" else "corrected"
        require(binaries.setdefault(build, stats["binary_sha256"]) == stats["binary_sha256"],
                f"{name} binaire modifié")
        runs[name], series[name] = stats, probes
    require(binaries["base"] != binaries["corrected"], "Témoin et version corrigée confondus")
    for e in ESTIMATORS:
        ref = f"reference-{e}"
        for a in ("base", "candidate", "refresh"):
            other = f"{a}-{e}"
            comparisons[other] = dict(reduction(runs[ref], runs[other]),
                                      peaks=compare(series[ref], series[other]))
    sensitivity = {name: compare(data, series[fine]) for name, data in series.items() if name != fine}
    successive = compare(series["reference-step_doubling"], series["reference-150-step_doubling"])
    exact = all(comparisons[f"candidate-{e}"]["identical"] for e in ESTIMATORS)
    return dict(
        common_times=len(COMMON), common_step_s=300, fine=fine,
        inputs={k: inputs[k] for k in ("input_hashes", "network_hash", "conditions_hash")},
        runs=runs, versus_corrected=comparisons, versus_finer=sensitivity,
        doubling_300_vs_150=successive,
        between_estimators=compare(series["reference-step_doubling"], series["reference-embedded"]),
        prediction_preserves_outputs=exact, performance_qualified=False,
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    result = audit(parser.parse_args().folder)
    print(json.dumps(result, indent=2, allow_nan=False))
    raise SystemExit(0 if result["prediction_preserves_outputs"] else 1)
