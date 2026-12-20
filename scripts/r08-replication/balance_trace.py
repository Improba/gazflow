#!/usr/bin/env python3
"""Décompose le bilan Euler de la réplication R08 à partir de la trace Rust."""

import argparse
from collections import Counter
from fractions import Fraction
from functools import reduce
import json
from operator import add
from pathlib import Path
from struct import pack, unpack


COPIES = 2112
TOLERANCES = {"initial": 1e-14, "default": 1e-15, "strict": 5e-16}
HOURS = 24


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sequential_sum(values):
    # Python 3.12 et suivants compensent sum() sur les flottants.
    return reduce(add, values, 0.0)


def offsets_in_ulp(values, reference):
    def bits(value):
        require(value > 0, "Débit orienté inattendu dans la rampe")
        return unpack(">Q", pack(">d", value))[0]

    reference_bits = bits(reference)
    return dict(sorted(Counter(bits(value) - reference_bits for value in values).items()))


def decompose(meta, pipes):
    require([pipe["copy"] for pipe in pipes] == list(range(COPIES)), "Conduites manquantes ou désordonnées")
    require(meta["seconds"] == 3600 and meta["cell_length_m"] == 1800, "Pas ou maillage inattendu")
    seconds = Fraction(meta["seconds"])
    half_volume = Fraction(meta["area_m2"]) * Fraction(meta["cell_length_m"]) / 2
    half_volume_float = 0.5 * meta["area_m2"] * meta["cell_length_m"]
    inlet, center, outlet = map(list, zip(*(pipe["flow"] for pipe in pipes)))
    entries, exits = map(list, zip(*(pipe["injection"] for pipe in pipes)))

    # Retrouver la réduction binaire64 du moteur et son ordre de parcours.
    nodal = {f"a{i}": value for i, value in enumerate(entries)}
    nodal.update({f"b{i}": value for i, value in enumerate(exits)})
    boundary_sequential = meta["seconds"] * sequential_sum(nodal[key] for key in sorted(nodal))

    cell_float = []
    cell_change = []
    cell_residual = []
    for pipe in pipes:
        before = pipe["density_before"]
        after = pipe["density_after"]
        density_change = [Fraction(x) - Fraction(y) for x, y in zip(after, before)]
        flow = list(map(Fraction, pipe["flow"]))
        for left, right in ((0, 1), (1, 2)):
            change = half_volume * (density_change[left] + density_change[right])
            cell_change.append(change)
            cell_residual.append(change - seconds * (flow[left] - flow[right]))
            left_delta, right_delta = (after[i] - before[i] for i in (left, right))
            cell_float.append(half_volume_float * (left_delta + right_delta))

    stock_sequential = sequential_sum(cell_float)
    stock_float = meta["change_kg"]
    boundary_float = meta["boundary_kg"]
    require(stock_float - boundary_float == meta["balance_kg"], "Bilan du moteur non reproduit")

    exact_stock = sum(cell_change)
    exact_entries = seconds * sum(map(Fraction, entries))
    exact_exits = seconds * sum(map(Fraction, exits))
    exact_boundary = exact_entries + exact_exits
    exact_ports = seconds * (sum(map(Fraction, inlet)) - sum(map(Fraction, outlet)))
    exact_residual = sum(cell_residual)
    residual_max = max(map(abs, cell_residual)) / seconds
    require(exact_stock - exact_ports == exact_residual, "Les flux intérieurs ne s'annulent pas")
    require(abs(float(residual_max) - meta["max_cell_kg_s"]) < 1e-16, "Maximal local non reproduit")

    reference_outlet = 5.0 + meta["hour"] / 4
    reference_inlet = reference_outlet - 1 / 32
    reference_center = reference_outlet - 1 / 64
    reference_entries = seconds * COPIES * Fraction(reference_inlet)
    reference_exits = -seconds * COPIES * Fraction(reference_outlet)
    reference_mass = reference_entries + reference_exits
    cell_terms = sum(map(Fraction, cell_float))
    exact_balance = exact_stock - exact_boundary
    stock_rounding = Fraction(stock_float) - exact_stock
    boundary_rounding = Fraction(boundary_float) - exact_boundary
    nodal_gap = exact_ports - exact_boundary
    subtract_rounding = Fraction(meta["balance_kg"]) - (Fraction(stock_float) - Fraction(boundary_float))
    require(exact_balance == exact_residual + nodal_gap, "Décomposition locale non fermée")
    require(
        Fraction(meta["balance_kg"]) == exact_balance + stock_rounding - boundary_rounding + subtract_rounding,
        "Décomposition des arrondis non fermée",
    )

    return {
        "offsets_ulp": {
            "entry": offsets_in_ulp(entries, reference_inlet),
            "exit_withdrawal": offsets_in_ulp([-value for value in exits], reference_outlet),
            "inlet_pipe": offsets_in_ulp(inlet, reference_inlet),
            "center_pipe": offsets_in_ulp(center, reference_center),
            "outlet_pipe": offsets_in_ulp(outlet, reference_outlet),
        },
        "mass_kg": {
            "entry_minus_reference": exact_entries - reference_entries,
            "exit_minus_reference": exact_exits - reference_exits,
            "ports_minus_reference": exact_ports - reference_mass,
            "stock_minus_reference": exact_stock - reference_mass,
            "signed_cell_residual_sum": exact_residual,
            "absolute_cell_residual_sum": sum(map(abs, cell_residual)),
            "ports_minus_nodes": nodal_gap,
            "exact_balance": exact_balance,
            "stock_cell_terms_rounding": cell_terms - exact_stock,
            "stock_reduction_rounding": Fraction(stock_float) - cell_terms,
            "boundary_rounding": boundary_rounding,
            "stock_engine_minus_sequential": Fraction(stock_float) - Fraction(stock_sequential),
            "boundary_engine_minus_sequential": Fraction(boundary_float) - Fraction(boundary_sequential),
            "last_subtraction_rounding": subtract_rounding,
            "engine_balance": Fraction(meta["balance_kg"]),
        },
        "max_cell_kg_s": residual_max,
        "engine_max_cell_kg_s": meta["max_cell_kg_s"],
    }


def read_traces(path):
    campaigns = {}
    exit_codes = {}
    steps = {}
    step = None
    pipes = []

    def finish_step():
        key = (step["relative_tolerance"], step["hourly"])
        hour = step["hour"]
        require((key, hour) not in steps, "Trace horaire en double")
        steps[key, hour] = decompose(step, pipes)

    with path.open() as trace:
        for line in trace:
            text = line.removeprefix("test ramp_at_scale ... ")
            if text.startswith("R08_BALANCE "):
                if step is not None:
                    finish_step()
                step = json.loads(text.removeprefix("R08_BALANCE "))
                pipes = []
            elif text.startswith("R08_PIPE "):
                require(step is not None, "Trace de conduite sans en-tête")
                pipes.append(json.loads(text.removeprefix("R08_PIPE ")))
            elif text.startswith("R08 {"):
                verdict = json.loads(text.removeprefix("R08 "))
                if step is None:
                    continue
                finish_step()
                key = (step["relative_tolerance"], step["hourly"])
                require(key not in campaigns, "Verdict en double")
                require(key == (verdict["relative_tolerance"], verdict["hourly"]), "Verdict mal associé")
                require(verdict["copies"] == COPIES and verdict["hours"] == HOURS, "Horizon ou format inattendu")
                campaigns[key] = verdict
                step = None
            elif text.startswith("R08_CASE_EXIT "):
                _, mode, setting, code = text.split()
                require(mode in ("true", "false"), "Politique de sortie inconnue")
                key = (TOLERANCES[setting], mode == "true")
                require(key not in exit_codes, "Code de sortie en double")
                exit_codes[key] = int(code)
    expected = {(precision, hourly) for precision in TOLERANCES.values() for hourly in (False, True)}
    require(step is None and set(campaigns) == set(exit_codes) == expected, "Les six cas de la journée sont requis")
    for key, verdict in campaigns.items():
        require(exit_codes[key] == (0 if verdict["pass"] else 101), "Le verdict diffère du code de sortie")
    require(
        set(steps) == {(key, hour) for key in expected for hour in range(1, HOURS + 1)},
        "24 pas consécutifs requis pour chaque calcul",
    )
    reports = {}
    for precision in TOLERANCES.values():
        final = (precision, False)
        hourly = (precision, True)
        for field in ("max_abs", "pass", "final_kg"):
            require(campaigns[final][field] == campaigns[hourly][field], "Verdicts différents entre modes de sortie")
        rows = [steps[hourly, hour] for hour in range(1, HOURS + 1)]
        require(rows == [steps[final, hour] for hour in range(1, HOURS + 1)], "Bilans horaires différents entre modes de sortie")
        reports[f"{precision:g}"] = summarize(rows, campaigns[hourly])
    return reports


def summarize(rows, verdict):
    cumulative = Fraction(0)
    external_step = Fraction(0)
    external_cumulative = Fraction(0)
    external_boundary = Fraction(0)
    external_cell = Fraction(0)
    worst_hour = None
    for hour, row in enumerate(rows, 1):
        mass = row["mass_kg"]
        error = mass["exact_balance"]
        cumulative += error
        if worst_hour is None or abs(error) > external_step:
            external_step = abs(error)
            worst_hour = hour
        external_cumulative = max(external_cumulative, abs(cumulative))
        external_boundary = max(external_boundary, abs(mass["entry_minus_reference"] + mass["exit_minus_reference"]))
        external_cell = max(external_cell, row["max_cell_kg_s"])
    require(
        max(abs(row["mass_kg"]["engine_balance"]) for row in rows) == verdict["max_abs"]["step_kg"],
        "Le maximum du moteur ne correspond pas à ses 24 bilans",
    )
    external_max_abs = {
        "step_kg": external_step,
        "cumulative_kg": external_cumulative,
        "boundary_kg": external_boundary,
        "cell_kg_s": external_cell,
    }
    external_limits = {
        "step_kg": Fraction("1e-8"),
        "cumulative_kg": Fraction("1e-7"),
        "boundary_kg": Fraction("1e-6"),
        "cell_kg_s": Fraction("1e-10"),
    }
    return {
        "hour_16": rows[15],
        "worst_hour_external": worst_hour,
        "external_max_abs": external_max_abs,
        "external_final_cumulative_kg": cumulative,
        "external_pass": all(external_max_abs[k] <= v for k, v in external_limits.items()),
        "engine_max_abs": verdict["max_abs"],
        "engine_pass": verdict["pass"],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path, help="Journal des six essais instrumentés")
    parser.add_argument("--require-accepted", action="store_true", help="Exiger les critères du moteur et du calcul externe")
    args = parser.parse_args()
    reports = read_traces(args.trace)
    print(json.dumps(reports, indent=2, allow_nan=False, default=float))
    if args.require_accepted:
        return int(not all(report["engine_pass"] and report["external_pass"] for report in reports.values()))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
