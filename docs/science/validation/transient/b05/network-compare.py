"""Compare les trajectoires B05 sur les mêmes objets, unités et horodatages."""

import argparse
from hashlib import sha256
import json
import math
from pathlib import Path
import sys

import numpy as np


SIGNALS = {
    "pressure_pa_abs": ("pressure_pa_abs",),
    "mass_flow_kg_s": ("inlet_flow_kg_s", "outlet_flow_kg_s"),
    "linepack_kg": ("linepack_kg",),
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def read(path):
    raw = path.read_bytes()
    return json.loads(raw), sha256(raw).hexdigest()


def validate_case_data(case, run, engine, expected_grid, allow_prefix):
    contract = case["contract"]
    require(run["engine"] == engine and run["size"] == case["size"] and run["grid"] == expected_grid
            and run["variant"] == case["variant"], "Moteur, réseau, variante ou grille incompatibles")
    expected_status = "converged"
    if allow_prefix:
        expected_status = "interrupted" if engine == "gazflow-tr-bdf2" else "domain_exit"
    require(run["status"] == expected_status, f"Statut inattendu : {run['status']}")
    if engine == "gazflow-tr-bdf2":
        last = run["last_accepted_time_s"]
        require(math.isfinite(last) and 0 < last <= contract["duration_s"]
                and (allow_prefix or last == contract["duration_s"]), "Dernier instant accepté incohérent")
    if engine == "gazflow-tr-bdf2" and not allow_prefix:
        require(not run["step_reductions"] and run["accepted_steps"] == contract["duration_s"] // expected_grid["dt_s"],
                "Calendrier GazFlow modifié par des réductions de pas")
    times = list(range(0, contract["duration_s"] + 1, contract["sample_interval_s"]))
    readings = run["readings"]
    require(len(readings) >= 2 and (allow_prefix or len(readings) == len(times))
            and [row["time_s"] for row in readings] == times[:len(readings)],
            "Maillage de restitution incomplet ou différences d'horodatage")
    nodes = {node["id"] for node in case["network"]["nodes"]}
    edges = {pipe["id"] for pipe in case["network"]["edges"]}
    for row in readings:
        require(set(row["pressure_pa_abs"]) == nodes
                and all(set(row[field]) == edges for field in ("inlet_flow_kg_s", "outlet_flow_kg_s")),
                f"Objet ou orientation absente à {row['time_s']} s")
        require(all(math.isfinite(p) and p > 0 for p in row["pressure_pa_abs"].values())
                and math.isfinite(row["linepack_kg"]) and row["linepack_kg"] > 0
                and math.isfinite(row["cumulative_boundary_mass_kg"])
                and math.isfinite(row["max_mach_isothermal"]) and row["max_mach_isothermal"] >= 0,
                f"État non physique ou non fini à {row['time_s']} s")
        for node, pressure in case["pressure_pa_abs"].items():
            require(abs(row["pressure_pa_abs"][node] - pressure) <= 0.01,
                    f"Pression imposée modifiée en {node} à {row['time_s']} s")
    return readings


def columns(case, rows):
    fields = {
        group: {
            f"{signal}:{name}" if name else signal: np.array(
                [row[signal][name] if name else row[signal] for row in rows], dtype=float
            )
            for signal in names
            for name in (
                [""] if signal == "linepack_kg"
                else sorted(rows[0][signal].keys() - case["pressure_pa_abs"].keys())
                if signal == "pressure_pa_abs" else sorted(rows[0][signal].keys())
            )
        }
        for group, names in SIGNALS.items()
    }
    require(all(np.isfinite(series).all() for paths in fields.values() for series in paths.values()),
            "Série non finie")
    return fields


def compare_series(ref, values, min_amplitude, period_s, sample_interval_s, complete_day):
    residual = values - ref
    i_max = int(np.argmax(np.abs(residual)))
    result = {
        "signed_mean": float(np.mean(residual)),
        "rms_error": float(np.sqrt(np.mean(residual**2))),
        "max_absolute_error": float(abs(residual[i_max])),
        "max_absolute_error_time_s": i_max * sample_interval_s,
        "reference_fundamental_amplitude": None,
        "compared_fundamental_amplitude": None,
        "phase_error_rad": None,
        "positive_lag_s": None,
        "amplitude_error_fraction": None,
    }
    if not complete_day:
        return result
    n = len(ref) - 1
    # Omit the repeated daily endpoint when projecting on the fundamental.
    harmonic = np.exp(-2j * np.pi * np.arange(n) / n) * (2 / n)
    f_ref = np.dot(ref[:-1] - np.mean(ref[:-1]), harmonic)
    f_value = np.dot(values[:-1] - np.mean(values[:-1]), harmonic)
    amplitude = float(abs(f_ref))
    result["reference_fundamental_amplitude"] = amplitude
    result["compared_fundamental_amplitude"] = float(abs(f_value))
    if amplitude >= min_amplitude:
        phase_error = float(np.angle(f_value / f_ref))
        result.update(
            phase_error_rad=phase_error,
            positive_lag_s=float(-phase_error * period_s / (2 * np.pi)),
            amplitude_error_fraction=float(abs(f_value) / amplitude - 1),
        )
    return result


def published_limit_violations(case, rows):
    results = {}
    for name, bounds in case["source_node_limits_pa_abs"].items():
        target = case["aliases"][name]
        pressures = np.array([row["pressure_pa_abs"][target] for row in rows])
        for key, direction in (("min", -1), ("max", 1)):
            if key not in bounds:
                continue
            err = direction * (pressures - bounds[key])
            if max(err) > 0.01:
                i_first = int(np.flatnonzero(err > 0.01)[0])
                i_worst = int(np.argmax(err))
                results.setdefault(name, {})[key] = {
                    "limit_pa_abs": bounds[key],
                    "first_published_exceedance_s": rows[i_first]["time_s"],
                    "worst_excess_pa": float(err[i_worst]),
                    "worst_time_s": rows[i_worst]["time_s"],
                }
    return results


def compare_grid(case, ref, gazflow, grid, allow_prefix):
    contract = case["contract"]
    independent = validate_case_data(case, ref, "scipy-radau", grid, allow_prefix)
    gazflow_rows = validate_case_data(case, gazflow, "gazflow-tr-bdf2", grid, allow_prefix)
    require(ref["cells"] == gazflow["cells"], "Le maillage spatial commun n'a pas été reproduit")
    exit_ref = ref["mach_domain_exit_time_s"]
    exit_gf = gazflow["mach_domain_exit_bracket_s"]
    if allow_prefix:
        require(exit_ref is not None and 0 < exit_ref < contract["duration_s"]
                and exit_gf is not None and len(exit_gf) == 2
                and 0 < exit_gf[0] < exit_gf[1] <= gazflow["last_accepted_time_s"]
                and exit_gf[1] - exit_gf[0] <= grid["dt_s"],
                "Sortie de domaine non documentée dans les deux intégrations")
        interval = contract["sample_interval_s"]
        require(independent[-1]["time_s"] + interval >= exit_ref
                and gazflow_rows[-1]["time_s"] + interval >= exit_gf[0],
                "Trajectoire interrompue avant le préfixe annoncé")
    else:
        require(exit_ref is None and exit_gf is None, "Sortie de domaine avant le terme annoncé")
    latest = min(independent[-1]["time_s"], gazflow_rows[-1]["time_s"])
    cutoff = min(latest, exit_ref if exit_ref is not None else latest, exit_gf[0] if exit_gf else latest)
    independent = [row for row in independent if row["time_s"] <= cutoff]
    gazflow_rows = [row for row in gazflow_rows if row["time_s"] <= cutoff]
    complete_day = independent[-1]["time_s"] == contract["duration_s"]
    require(allow_prefix or complete_day, "Sortie du domaine Mach avant la fin de la journée")
    first = columns(case, independent)
    second = columns(case, gazflow_rows)
    limits = contract["limits"]
    errors = {}
    checks = {}
    summaries = {}
    for kind in SIGNALS:
        errors[kind] = {
            channel: compare_series(series, second[kind][channel], limits["min_reference_amplitude"][kind],
                                    contract["duration_s"], contract["sample_interval_s"], complete_day)
            for channel, series in first[kind].items()
        }
        channels = errors[kind]
        worst = max(channels, key=lambda query: channels[query]["max_absolute_error"])
        phase = [abs(e["phase_error_rad"]) for e in channels.values() if e["phase_error_rad"] is not None]
        amplitude = [abs(e["amplitude_error_fraction"]) for e in channels.values()
                     if e["amplitude_error_fraction"] is not None]
        checks[kind] = channels[worst]["max_absolute_error"] <= limits["max_error"][kind] and (
            not phase or max(phase) <= limits["max_phase_error_rad"]
        ) and (not amplitude or max(amplitude) <= limits["max_amplitude_error_fraction"])
        summaries[kind] = {
            "signals": len(channels),
            "worst_signal": worst,
            "max_absolute_error": channels[worst]["max_absolute_error"],
            "max_absolute_error_time_s": channels[worst]["max_absolute_error_time_s"],
            "qualified_harmonics": len(phase),
            "max_absolute_phase_error_rad": max(phase, default=None),
            "max_absolute_amplitude_error_fraction": max(amplitude, default=None),
        }
    max_defects = {}
    mach = {}
    for name, rows in (("reference", independent), ("gazflow", gazflow_rows)):
        initial = rows[0]["linepack_kg"]
        max_defects[name] = max(abs(row["linepack_kg"] - initial - row["cumulative_boundary_mass_kg"]) for row in rows)
        mach[name] = max(row["max_mach_isothermal"] for row in rows)
    checks["mass_conservation"] = max(max_defects.values()) <= limits["max_signed_stock_defect_kg"]
    checks["mach_domain"] = max(mach.values()) <= limits["max_mach_isothermal"]
    source_errors = {
        original: independent[0]["pressure_pa_abs"][logical] - pressure
        for original, pressure in case["source_pressure_pa_abs"].items()
        for logical in [case["aliases"][original]]
    }
    return {
        "cells": ref["cells"],
        "grid": grid,
        "covered_until_s": independent[-1]["time_s"],
        "common_samples": len(independent),
        "covers_complete_day": complete_day,
        "reference_status": ref["status"],
        "gazflow_status": gazflow["status"],
        "gazflow_error": gazflow["error"],
        "gazflow_last_accepted_s": gazflow["last_accepted_time_s"],
        "reference_mach_domain_exit_s": exit_ref,
        "gazflow_mach_domain_exit_bracket_s": exit_gf,
        "gazflow_max_mach_all_accepted": gazflow["max_mach_accepted"],
        "source_node_pressure_limit_violations": {
            "reference": published_limit_violations(case, independent),
            "gazflow": published_limit_violations(case, gazflow_rows),
        },
        "accepted_steps_gazflow": gazflow["accepted_steps"],
        "numeric_factorizations_gazflow": gazflow["numeric_factorizations"],
        "reference_diagnostics": {k: ref[k] for k in ("versions", "rhs_evaluations", "lu_factorizations", "wall_seconds")},
        "gazflow_wall_seconds": gazflow["wall_seconds"],
        "domain_checks": checks,
        "max_stock_defect_kg": max_defects,
        "max_mach_isothermal": mach,
        "source_initial_max_pressure_difference_pa": max(map(abs, source_errors.values())),
        "summaries": summaries,
        "per_channel": errors,
    }, first, second


def refinement(previous, next_values):
    return {
        kind: max(float(np.max(np.abs(previous[kind][name][:len(signal)] - signal[:len(previous[kind][name])])))
                  for name, signal in signals.items())
        for kind, signals in next_values.items()
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case", type=Path)
    parser.add_argument("results", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--allow-prefix", action="store_true", help="Comparer jusqu'à la sortie du domaine commun")
    args = parser.parse_args()
    case, fingerprint = read(args.case)
    frozen, _ = read(Path(__file__).with_name("network-contract.json"))
    require(case["contract"] == frozen, "Contrat ou seuils de diagnostic modifiés")
    require(not args.allow_prefix or (case["size"] == 40 and case["variant"] == "trr154_raw_boundaries"),
            "Comparaison par préfixe réservée au réseau 40 brut")
    checks = []
    compared = []
    previous = None
    for grid in case["contract"]["grids"]:
        size, name = case["size"], grid["name"]
        ref, ref_digest = read(args.results / f"ref-{size}-{name}.json")
        gazflow, gf_digest = read(args.results / f"gf-{size}-{name}.json")
        require(ref["case_sha256"] == gazflow["case_sha256"] == fingerprint,
                "Les deux trajectoires doivent provenir du même cas normalisé")
        row, ref_columns, gf_columns = compare_grid(case, ref, gazflow, grid, args.allow_prefix)
        row["trajectory_sha256"] = {"reference": ref_digest, "gazflow": gf_digest}
        if previous is not None:
            row["max_change_from_previous_grid"] = {
                "reference": refinement(previous[0], ref_columns),
                "gazflow": refinement(previous[1], gf_columns),
            }
        previous = ref_columns, gf_columns
        checks.extend(row["domain_checks"].values())
        compared.append(row)
        print(f"GasLib-{size} {name} : {row['domain_checks']}", flush=True)
    all_complete = all(row["covers_complete_day"] for row in compared)
    verdict = "truncated_domain" if not all_complete else (
        "within_declared_diagnostic_bounds" if all(checks) else "outside_declared_diagnostic_bounds"
    )
    report = {
        "schema_version": "gazflow-b05-passive-comparison/v1",
        "verdict": verdict,
        "size": case["size"],
        "variant": case["variant"],
        "pressure_screen": case.get("pressure_screen"),
        "case_sha256": fingerprint,
        "source_sha256": case["source_sha256"],
        "merged_compressors": case["merged_compressors"],
        "dropped_closed_valves": case["dropped_closed_valves"],
        "limits": case["contract"]["limits"],
        "comparison": compared,
    }
    args.output.write_text(json.dumps(report, indent=2, allow_nan=False) + "\n")
    return 2 if not all_complete else 0 if all(checks) else 1


if __name__ == "__main__":
    sys.exit(main())
