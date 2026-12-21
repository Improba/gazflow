"""Calibrer sept sommets distincts en cinq calculs au plus."""

import argparse
from math import fsum
from pathlib import Path
import sys
from time import perf_counter

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from relire import pipe_coverage
from stock import DAY, DEFICIT_TOLERANCE, FIELDS, HOURS, compare, dump, knots, mass_profiles, read, repeat, require, review, run, sha256

DAYS = 7
IMPULSE = 2


def programme(selected, amplitudes, nodes, shape, ceiling=1800):
    require(len(amplitudes) == DAYS and all(0 <= a <= 120 for a in amplitudes), "Programme hors plage")
    document = repeat(selected, DAYS)
    request = document["request"]
    step = request["solver_options"]["step_control"]
    require(step["adaptive"] and step["max_seconds"] == 1800, "Grille adaptative inattendue")
    step["max_seconds"] = ceiling
    profiles = mass_profiles(request)
    for node in nodes:
        profile = profiles[node]
        baseline = knots(profile)[0][1]
        profile["points"] = [dict(time_s=0, value=baseline)]
        profile["points"] += [dict(time_s=d * DAY + t, value=baseline + amplitude * weight)
                              for d, amplitude in enumerate(amplitudes) for t, weight in shape[1:]]
    return document


def solve(gains, residuals):
    require(len(gains) == len(residuals) == DAYS and gains[0] > 0, "Réponse impulsionnelle inattendue")
    adjustments = []
    for day, residual in enumerate(residuals):
        contribution = fsum(gains[day - previous] * amount for previous, amount in enumerate(adjustments))
        adjustments.append((-residual - contribution) / gains[0])
    return adjustments


def day_rows(result):
    return [r for r in result["accepted_steps"] if r["time_s"] % DAY == 0]


def daily_stock(result, initial):
    return [r["linepack_kg"] - initial for r in day_rows(result)]


def daily_diagnostics(result, network, initial):
    budgets = []
    previous_end = initial
    nodes = [(n["id"], n["pressure_bounds_pa_abs"]) for n in network["network"]["nodes"]]
    for end in day_rows(result):
        stop = end["time_s"]
        days = [r for r in result["accepted_steps"] if stop - DAY < r["time_s"] <= stop]
        minimum = min((min(p - bounds["min"], bounds["max"] - p), node, r["time_s"])
                      for r in days for node, bounds in nodes for p in (r["pressure_pa_abs"][node],))
        midnight = min((min(p - bounds["min"], bounds["max"] - p), node)
                       for node, bounds in nodes for p in (end["pressure_pa_abs"][node],))
        station_violations = sum(bool(v["violated_limits"]) for r in days
                                 for v in r["compressor_stations"].values())
        budgets.append(dict(day=int(stop // DAY), stock_vs_initial_kg=end["linepack_kg"] - initial,
                            stock_vs_previous_kg=end["linepack_kg"] - previous_end,
                            pressure_margin_pa=minimum[0], critical_node=minimum[1], critical_time_s=minimum[2],
                            midnight_margin_pa=midnight[0], midnight_critical_node=midnight[1],
                            steps=len(days), station_violations=station_violations,
                            balance_kg=fsum(r["linepack_balance_error_kg"] for r in days)))
        previous_end = end["linepack_kg"]
    return budgets


def main(cli, proofs, output, engine):
    start = perf_counter()
    report = read(proofs / "resultats.json")
    cycle = read(proofs / "cycle7.json")
    selected_file = proofs / "retenu-in.json"
    cycle_raw = proofs / "sept-jours-out.json"
    require(report["runs"]["adaptive"]["input_sha256"] == sha256(selected_file)
            and cycle["run"]["output_sha256"] == sha256(cycle_raw)
            and report["provenance"]["engine_sha256"] == sha256(engine), "Origine différente")
    network = read(cli / "net135.json")
    pipes = [edge for edge in network["network"]["edges"] if edge["kind"] == "pipe"]
    selected = read(selected_file)
    adjustment = report["selected"]
    amplitude = adjustment["amplitude_kg_s"]
    nodes, shape = adjustment["sources"], adjustment["shape"]
    fixed_programme = [amplitude] * DAYS
    reference = daily_stock(read(cycle_raw)["result"], cycle["run"]["initial_stock_kg"])
    initial = cycle["run"]["initial_stock_kg"]
    attempts = []

    def estimate(name, amplitudes, ceiling=1800):
        document = programme(selected, amplitudes, nodes, shape, ceiling)
        response, meta = run(engine, output, name, document)
        result = response["result"]
        stats = review(document, network, response)
        require(stats["initial_stock_kg"] == initial, "Stock initial différent")
        day = daily_diagnostics(result, network, initial)
        pipe = pipe_coverage(result, pipes) if stats["steps"] else None
        allowed = (stats["admissible"] and pipe["pressure_margin_pa"] >= 0 and pipe["flow_margin_kg_s"] >= 0
                   and all(d["station_violations"] == 0 for d in day))
        meets = allowed and all(abs(d["stock_vs_initial_kg"]) <= DEFICIT_TOLERANCE for d in day)
        record = dict(label=name, amplitudes_kg_s=amplitudes, ceiling_s=ceiling, run={**stats, **meta},
                      days=day, pipes=pipe, admissible=allowed, target_met=meets)
        attempts.append(record)
        print(name, record["admissible"], record["target_met"], [round(d["stock_vs_initial_kg"]) for d in day],
              stats["limits"]["minimum"], meta["cli_seconds"], flush=True)
        dump(output / f"{name}-releve.json", record)
        return result, record

    impulse = fixed_programme.copy()
    impulse[0] += IMPULSE
    impulse_result, pulse = estimate("impulsion", impulse)
    gains = [(b - a) / IMPULSE for a, b in zip(reference, daily_stock(impulse_result, initial), strict=True)]
    require(pulse["admissible"], "L'impulsion a franchi une borne")
    amplitudes = fixed_programme
    residuals = reference
    confirmed = None
    for number in range(1, 4):
        changes = solve(gains, residuals)
        amplitudes = [x + y for x, y in zip(amplitudes, changes, strict=True)]
        candidate, record = estimate(f"tir-{number}", amplitudes)
        if record["target_met"]:
            fine, fine_record = estimate("confirmation900", amplitudes, 900)
            confirmed = fine_record["target_met"]
            if candidate["status"] == fine["status"] == "converged":
                daily_gaps = []
                for day in range(DAYS):
                    def hours(result):
                        return [dict(row, time_s=row["time_s"] - day * DAY) for row in result["accepted_steps"]
                                if row["time_s"] - day * DAY in HOURS]
                    daily_gaps.append(compare(hours(candidate), hours(fine), 1)["gaps"])
                fine_record["hourly_gap_vs_1800"] = {key: max(gaps[key]["absolute"] for gaps in daily_gaps)
                                                    for key in FIELDS}
            break
        residuals = daily_stock(candidate, initial)
        if not record["admissible"]:
            break
    dump(output / "pilotage.json", dict(reference_daily_stock_kg=reference, impulse_kg_s=IMPULSE,
                                       gains_kg_per_kg_s=gains, attempts=attempts,
                                       confirmed_at_900_s=confirmed, elapsed_seconds=perf_counter() - start))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("proofs", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("engine", type=Path)
    args = parser.parse_args()
    main(args.cli, args.proofs, args.output, args.engine.resolve())
