"""Check local links, tables and figures in the versioned scientific documentation offline."""

import argparse
import hashlib
import json
from math import isfinite
from statistics import median
import re
import subprocess
import sys
from difflib import unified_diff
from functools import lru_cache
from pathlib import Path
from urllib.parse import unquote, urlsplit

from science_figures import weekly_chart, check_figures, coupled_chart, duration_chart, refinement_chart, sonic_chart, stock_chart, triangle_chart, vessel_chart

ROOT = Path(__file__).resolve().parents[1]
SCIENCE = ROOT / "docs/science"
VALIDATION = SCIENCE / "validation"
HYDROGEN = VALIDATION / "transhyde"
VESSEL = VALIDATION / "transient/e06/cuve"
NITROGEN = VALIDATION / "transient/e06/detente"
TRIANGLE = VALIDATION / "transient/osiadacz_triangle"


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def number(value, digits, sign=False):
    return (
        format(value, ("+" if sign else "") + f".{digits}f")
        .replace("-", "−")
    )


def pressure_table():
    report = read(HYDROGEN / "comparaison-pression.json")
    omitted = sum(report["omitted"].values())
    if (
        report["all"]["gazflow"]["n"] + omitted + len(report["failed"])
        != report["total"]
    ):
        raise ValueError("Inconsistent pipe count in the pressure report")
    lines = [
        "| Calculation | Pipes | Median (Pa) | 95th percentile (Pa) | Maximum (Pa) |",
        "|---|---:|---:|---:|---:|",
    ]
    for subset, label in [
        ("all", "All included pipes"),
        ("changed", "Flow change ≥ 10%"),
    ]:
        for model, title in [("gazflow", "GazFlow"), ("same_drop", "Unchanged pressure drop")]:
            row = report[subset][model]
            errors = (row["median_pa"], row["p95_pa"], row["worst"][1])
            lines.append(
                f"| {label}, {title} | {row['n']} | "
                + " | ".join(number(v, 3) for v in errors)
                + " |"
            )
    status = (
        "All attempted solves succeeded."
        if not report["failed"]
        else f"{len(report['failed'])} solves failed."
    )
    lines.append(
        f"\nOf {report['total']} pipes, {omitted} were excluded before solving. {status} Flow reversed in {report['all']['reversed_flow']} pipes."
    )
    return "\n".join(lines)


def stock_table():
    lines = [
        "| Reference model and case | Test case | Pipes | Maximum relative error (%) | Maximum absolute error (Nm³) |",
        "|---|---:|---:|---:|---:|",
    ]
    for file, label, cases in [
        ("ports", "GERG-2008, case 3", [2, 5]),
        ("papay", "Papay, case 1", [4]),
    ]:
        rows = read(HYDROGEN / f"comparaison-{file}.json")
        if sorted((r["case"], r["law"]) for r in rows) != [
            (c, m) for c in cases for m in ("ports", "uniform")
        ]:
            raise ValueError(f"Missing or duplicate linepack series in {file}")
        for row in rows:
            if row["law"] == "ports":
                rel = abs(row["worst"][0]["error_pct"])
                absolute = abs(row["max_nm3"]["delta_nm3"])
                lines.append(
                    f"| {label} | {row['case']} | {row['n']} | {number(rel, 8)} | {number(absolute, 4)} |"
                )
    return "\n".join(lines)


def nitrogen_table():
    reports = read(NITROGEN / "gaz_reel.json")["results"]
    models = {r["law"]: r["rows"] for r in reports if r["initial_pa"] == 5130000}
    samples = read(NITROGEN / "confrontation.json")["cases"]
    lines = [
        "| Drop from initial pressure (bar) | Measured delay (µs) | Ideal gas error (µs) | Peng-Robinson error (µs) | HEOS error (µs) |",
        "|---:|---:|---:|---:|---:|",
    ]
    for obs, *variants in zip(
        samples, models["ideal"], models["PR"], models["HEOS"], strict=True
    ):
        drop = obs["drop_bar"]
        delay = obs["observed"]["delay_us"]
        if any(
            v["drop_bar"] != drop or abs(v["delay_us"] - delay - v["error_us"]) > 1e-6
            for v in variants
        ):
            raise ValueError(f"Inconsistent nitrogen threshold or delay at {drop} bar")
        errors = " | ".join(number(v["error_us"], 1, True) for v in variants)
        lines.append(f"| {drop} | {number(delay, 1)} | {errors} |")
    return "\n".join(lines)


def triangle_deviations():
    data = read(TRIANGLE / "comparison.json")
    (run,) = (r for r in data["runs"] if r["run"] == ["colebrook", 1, 180])
    return run["deviations"]


def triangle_table():
    deviations = triangle_deviations()
    lines = [
        "| Quantity | Mean absolute error | Maximum | Bias | Within reading precision |",
        "|---|---:|---:|---:|---:|",
    ]
    for field, title in [
        ("p2_bar_abs", "Pressure at node 2 (bar)"),
        ("p3_bar_abs", "Pressure at node 3 (bar)"),
        ("entry_1_sm3_s", "Inlet flow (Sm³/s)"),
        *((f"pipe_{i}_sm3_s", f"Pipe {i} flow (Sm³/s)") for i in range(1, 4)),
        ("linepack_msm3", "Linepack (million Sm³)"),
    ]:
        row = deviations[field]
        lines.append(
            f"| {title} | {number(row['mean_abs'], 5)} | {number(row['maximum'], 5)} | {number(row['bias'], 5, True)} | {row['within_reading']}/49 |"
        )
    return "\n".join(lines)


def update_block(text, key, table):
    start, stop = f"<!-- chiffres:{key} -->", f"<!-- fin:{key} -->"
    if (
        text.count(start) != 1
        or text.count(stop) != 1
        or text.index(start) > text.index(stop)
    ):
        raise ValueError(f"Missing or ambiguous delimiters for {key}")
    return (
        text[: text.index(start) + len(start)]
        + "\n"
        + table
        + "\n"
        + text[text.index(stop) :]
    )


LAWS = {"ideal": "Ideal gas", "PR": "Peng-Robinson", "HEOS": "HEOS"}


def eng2s_table():
    report = read(VALIDATION / "series/eng2s-d02/resultats.json")
    lines = [
        "| Model | Mean absolute error | 95th percentile | Maximum error | Coverage | Width |",
        "| --- | ---: | ---: | ---: | ---: | ---: |",
    ]
    for key, label in [
        ("persistence", "Last reading carried forward"),
        ("static", "Flows at the same sample index"),
        ("dynamic", "Flows and changes in flow"),
    ]:
        model = report["persistence"] if key == "persistence" else report["models"][key]
        row = model["all"]
        if row["count"] != 867 or model["peak"] is not None:
            raise ValueError("EnG2S holdout set changed")
        metrics = " | ".join(number(row[field], 5) for field in ("mae", "p95", "max"))
        end = " | |" if key == "persistence" else (
            f" {row['covered']}/{row['count']} | {number(row['width'], 5)} |"
        )
        lines.append(f"| {label} | {metrics} |{end}")
    return "\n".join(lines)


def missing_passages():
    report = read(NITROGEN / "trajet/delais.json")
    speeds, = (
        case["rows"] for case in read(NITROGEN / "gaz_reel.json")["results"]
        if case["law"] == "HEOS" and case["initial_pa"] == 5130000
    )
    lines = [
        "| Sensor | Position (m) | Pressure drop (bar) | HEOS delay at 5.13 MPa (ms) | Minimum lead of prediction (ms) |",
        "|---|---:|---:|---:|---:|",
    ]
    positions = report["positions_m"]
    origin = report["observations"]["PT201"]["levels"]
    for name, pos in positions.items():
        levels = report["observations"][name]["levels"]
        for ref, obs, model in zip(origin, levels, speeds, strict=True):
            drop = obs["drop_bar"]
            if ref["drop_bar"] != drop or model["drop_bar"] != drop:
                raise ValueError("Inconsistent pressure threshold")
            window = (report["source"]["window_us"][1] - ref["time_us"]) / 1000
            delay = 1000 * (pos - positions["PT201"]) / model["speed_m_s"]
            if obs["time_us"] is None and delay <= window:
                lines.append(
                    f"| {name} | {number(pos, 3)} | {drop} | {number(delay, 3)} | {number(window - delay, 3)} |"
                )
    return "\n".join(lines)


def delay_table():
    lines = [
        "| Assumed absolute pressure (MPa) | Model | Clipped MAE over 55 (ms) | MAE over 42 (ms) | Bias over 42 (ms) | Before lower bound | After upper bound |",
        "|---:|---|---:|---:|---:|---:|---:|",
    ]
    for row in read(NITROGEN / "trajet/delais.json")["summary"]:
        if row["counts"] != {"paired": 42, "both_censored": 9, "observation_censored": 4}:
            raise ValueError("Number of observable crossings changed")
        metrics = " | ".join(
            number(row[key] / 1000, 3)
            for key in ("clipped_mae_us", "paired_mae_us", "paired_bias_us")
        )
        lines.append(
            f"| {number(row['initial_pa'] / 1e6, 2)} | {LAWS[row['law']]} | {metrics} | {row['before_lower']} | {row['after_upper']} |"
        )
    return "\n".join(lines)


def sonic_table():
    lines = [
        "| Model at 5.13 MPa | Sonic pressure (MPa) | First contact (ms) | Mass flow (kg/s) | Mass released (kg) | Outgoing pressure work (kJ) |",
        "|---|---:|---:|---:|---:|---:|",
    ]
    for model in read(NITROGEN / "trajet/bilans.json"):
        if model["initial_pa"] != 5130000:
            continue
        row, = (g for g in model["grids"] if g["panels"] == 1024)
        lines.append(
            f"| {LAWS[model['law']]} | {number(model['critical_pa'] / 1e6, 5)} | "
            f"{number(1000 * row['duration_s'], 3)} | {number(row['discharge_kg_s'], 3)} | "
            f"{number(row['released_kg'], 5)} | {number(row['pressure_work_j'] / 1000, 3)} |"
        )
    return "\n".join(lines)


def wall_table():
    report = read(NITROGEN / "paroi/resultats.json")
    cases = report["cases"]
    if [(r["darcy"], r["cells"]) for r in cases] != [
        (f, n) for f in (0., 0.01) for n in (512, 1024, 2048)
    ]:
        raise ValueError("Incomplete friction test grids")
    lines = [
        "| Absolute pressure (MPa) | Darcy | Clipped MAE over 55 | MAE over 42 | Bias over 42 | Predicted only | Both censored | Before / after bounds |",
        "|---:|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for pressure in (5130000, 5230000):
        for case in (cases[2], cases[5]):
            row, = (r for r in case["results"] if r["initial_pa"] == pressure)
            counts = row["counts"]
            missing = counts.get("observation_censored", 0)
            if (counts["paired"] != 42 or sum(counts.values()) != 55
                    or missing + counts["both_censored"] != 13
                    or sum(r["counts"]["paired"] for r in row["levels"]) != 42):
                raise ValueError("Inconsistent threshold crossings during expansion with friction")
            factor = number(case["darcy"], 3) if case["darcy"] else "0"
            lines.append(
                f"| {number(pressure / 1e6, 2)} | {factor} | {number(row['clipped_mae_us'] / 1000, 3)} | "
                f"{number(row['paired_mae_us'] / 1000, 3)} | {number(row['paired_bias_us'] / 1000, 3, True)} | "
                f"{missing} | {counts['both_censored']} | {row['before_lower']} / {row['after_upper']} |"
            )
    return "\n".join(lines)


def dew_table():
    report = read(VALIDATION / "hydrates-e08/rosee/confrontation.json")
    lines = [
        "| Series | Pairs | Bias (K) | Mean absolute error (K) | Maximum absolute error (K) | Temperatures in sensitivity range |",
        "|---|---:|---:|---:|---:|---:|",
    ]
    for key, label in [
        ("frost", "Frost, all points"),
        ("frost_up_to_284_01_k", "Subset at 283.89 K"),
        ("frost_above_284_01_k", "Subset above 284.01 K"),
        ("fonseca", "Fonseca and von Solms"),
    ]:
        row = report[key]
        if row["incomplete"] or not 0 <= row["in_sensitivity"] <= row["count"]:
            raise ValueError(f"Check dew point sensitivity for {label}")
        metrics = " | ".join(
            number(row[key], 3) for key in ("bias_k", "mae_k", "maximum_abs_k")
        )
        lines.append(f"| {label} | {row['count']} | {metrics} | {row['in_sensitivity']} |")
    return "\n".join(lines)


def scaling_table():
    root = VALIDATION / "benchmarks/d14-full-networks"
    report = read(root / "parallele.json")
    rows = report["rows"]
    order = [(pair, n) for pair in range(21) for n in ((2, 1) if pair % 2 else (1, 2))]
    if ([(r["pair"], r["threads"]) for r in rows] != order
            or report["cpu_quota"] != 2 or report["max_step_s"] != 300):
        raise ValueError("Incorrect parallel benchmark order or settings")
    gaps = read(root / "ecarts-288.json")
    previous = read(root / "mesures-600bb6e.json")
    if (gaps["steps"] != 288 or gaps["input_hashes"] != report["input_sha256"]
            or gaps["candidate"]["binary"] != report["binary_sha256"]
            or gaps["base"]["binary"] != previous["build_sha256"]["base"]):
        raise ValueError("Incorrect provenance for the two 288-step benchmarks")
    for n in (300, 3600):
        timing = read(root / f"horaire-{n}.json")
        if (timing["binary"] != report["binary_sha256"] or timing["adaptive_max_s"] != n
                or timing["input_hashes"] != report["input_sha256"]
                or not timing["passed"] or not timing["reference_adequate"]):
            raise ValueError("Hourly check results changed")
    for row in rows:
        if (not all(type(row[k]) in (int, float) and isfinite(row[k]) and row[k] > 0
                    for k in ("simulate_ms", "elapsed_s", "cpu_s", "rss_kib"))
                or row["simulate_ms"] > row["elapsed_s"] * 1000):
            raise ValueError("Invalid runtime or memory measurement")
    lines = [
        "| Threads | Median simulation time (s) | 95th percentile (s) | Median process time (s) | Median CPU time (s) | Median peak RSS (MiB) | Under 2 s |",
        "|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for n in (1, 2):
        group = [r for r in rows if r["pair"] and r["threads"] == n]
        times = sorted(r["simulate_ms"] / 1000 for r in group)
        metrics = (median(times), times[18], median(r["elapsed_s"] for r in group),
                   median(r["cpu_s"] for r in group), median(r["rss_kib"] for r in group) / 1024)
        values = " | ".join(number(v, 3) for v in metrics)
        lines.append(f"| {n} | {values} | {sum(t < 2 for t in times)}/20 |")
    return "\n".join(lines)


def gerg_table():
    report = read(VALIDATION / "cases/gerg-nist-grid/precision.json")
    lines = [
        "| Gas | Density before | After | Increments before | After | Wrong-sign changes before and after |",
        "|---|---:|---:|---:|---:|---:|",
    ]
    for key, name in [("methane_pur", "Pure methane"), ("gaz_h", "H-gas")]:
        gas = report["results"][key]
        for field, count in (("centers", 50), ("increments", 100)):
            row = gas[field]
            if row["count"] != count or row["improved"] + row["worse"] + row["unchanged"] != count:
                raise ValueError(f"Incomplete precision grid for {name}")
        values = " | ".join(
            number(gas[metric][arm + "_mean_ulp"], 3)
            for metric in ("centers", "increments") for arm in ("before", "after")
        )
        lines.append(
            f"| {name} | {values} | {gas['negative_steps_before']} then {gas['negative_steps_after']} |"
        )
    return "\n".join(lines)


def energy_table():
    directory = VALIDATION / "nominations/c12-day582"
    data = read(directory / "cost.json")
    days = read(directory / "bilans.json")[-2:]
    arms = [data["hold"], data["redistribute"]]
    if (data["pricing"] != {"gas_eur_per_kg": 0.5, "hypothetical": True, "electrical_input_mwh": 0}
            or (data["steps"], data["step_s"]) != (288, 300)):
        raise ValueError("GasLib-582 economic assumptions changed")
    for day, arm in zip(days, arms, strict=True):
        if (not day["accepted"] or day["journal_sha256"] != arm["journal_sha256"]
                or day["protocol_sha256"] != data["protocol_sha256"]
                or day["source_sha256"] != data["source_sha256"]
                or abs(day["delivery_kg"] - arm["delivery_kg"]) > 1e-4
                or arm["gas_purchase_eur"] != arm["supply_kg"] * 0.5
                or arm["fuel_part_eur"] != arm["fuel_kg"] * 0.5
                or arm["gas_net_of_stock_eur"] != (arm["supply_kg"] - arm["change_kg"]) * 0.5):
            raise ValueError("Costs inconsistent with GasLib-582 balances")
    lines = ["| 24 h quantity | Hold | Redistribution |", "|---|---:|---:|"]
    for field, label in [
        ("delivery_kg", "Delivery (kg)"), ("fuel_kg", "Fuel (kg)"),
        ("shaft_mwh", "Shaft energy (MWh)"), ("drive_input_mwh", "Energy input on an LHV basis (MWh)"),
    ]:
        if data["redistribute_minus_hold"][field] != arms[1][field] - arms[0][field]:
            raise ValueError(f"Incorrect GasLib-582 difference for {field}")
        values = " | ".join(f"{r[field]:,.3f}".replace(",", " ") for r in arms)
        lines.append(f"| {label} | {values} |")
    return "\n".join(lines)


def mass_table():
    directory = VALIDATION / "nominations/c12-day582"
    data = read(directory / "bilans.json")
    lines = [
        "| Day | Cumulative solver residual (kg) | External balance (kg) | Sum of absolute local residuals (kg) | Verdict |",
        "|---|---:|---:|---:|---|",
    ]
    expected = [(old, trial) for old in (True, False) for trial in ("hold", "redistribute")]
    if [(r["historical"], r["trial"]) for r in data] != expected:
        raise ValueError("Balance runs in the wrong order")
    for row in data:
        if (row["count"] != 278 * 288 or row["steps"] != 288
                or row["protocol_sha256"] != data[0]["protocol_sha256"]
                or row["source_sha256"] != data[0]["source_sha256"]
                or row["delivery_kg"] != row["target_kg"]
                or row["absolute_cells_kg"] < abs(row["signed_cells_kg"])
                or row["min_nomination_margin_pa"] < 0
                or abs(row["balance_kg"]) > 1e-4 or abs(row["change_kg"]) > 1
                or row["accepted"] != (abs(row["solver_balance_kg"]) <= 1e-7)):
            raise ValueError("Inconsistent GasLib-582 balance")
        trial = "Hold" if row["trial"] == "hold" else "Redistribution"
        arm = "historical" if row["historical"] else "after correction"
        verdict = "Accepted" if row["accepted"] else "Rejected"
        metrics = " | ".join(
            f"{row[key]:.4e}".replace("-", "−")
            for key in ("solver_balance_kg", "balance_kg", "absolute_cells_kg")
        )
        lines.append(f"| {trial}, {arm} | {metrics} | {verdict} |")
    return "\n".join(lines)


def service_grid_table():
    base = VALIDATION / "transient/b14"
    report = read(base / "maillage11.json")
    if report["protocol_sha256"] != hashlib.sha256((base / "protocole-maillage11.md").read_bytes()).hexdigest():
        raise ValueError("Three-day protocol changed")
    variants = {"nominal": "Nominal", "peak": "Peak", "outage": "Outage"}
    grids = [(300, 28), (150, 28), (75, 28), (150, 56), (75, 56), (75, 112)]
    if set(report["studies"]) != set(variants):
        raise ValueError("Missing or unexpected variants")
    rows = ["| Day | Step (s) | Cells per pipe | Minimum margin (Pa) | Signed balance (kg) | Decision |",
            "|---|---:|---:|---:|---:|---|"]
    for variant, name in variants.items():
        cases = report["studies"][variant]["cases"]
        if [(c["step_s"], c["cells"]) for c in cases] != grids:
            raise ValueError("Service grids differ from the protocol")
        for c in cases:
            residual, margin = c["residual_kg"], c["margin_pa"]
            if not (isfinite(margin) and isfinite(residual)) or (
                    not c["issues"] and (abs(residual) > 1e-7 or margin < -1)):
                raise ValueError("Inconsistent decision for GasLib-11")
            verdict = "Rejected" if c["issues"] else "Accepted"
            mass = f"{residual:+.3e}"
            rows.append(f"| {name} | {c['step_s']} | {c['cells']} | {number(margin, 2)} | {mass} | {verdict} |")
    return "\n".join(rows)


def service_grid_delta_table():
    report = read(VALIDATION / "transient/b14/maillage11.json")
    fields = ("pressure_pa", "flow_kg_s", "fuel_kg_s", "stock_kg", "change_kg")
    grids = [(300, 28), (150, 28), (75, 28), (150, 56), (75, 56), (75, 112)]
    comparisons = [(0, 1), (1, 2), (2, 4), (4, 5), (3, 4), (0, 5)]
    rows = ["| Day | Pressure (Pa) | Mass flow (kg/s) | Fuel (kg/s) | Linepack (kg) | Change since t = 0 (kg) |",
            "|---|---:|---:|---:|---:|---:|"]
    for variant, name in (("nominal", "Nominal"), ("peak", "Peak"), ("outage", "Outage")):
        data = report["studies"][variant]
        pairs = data["pairs"]
        for pair, (i, j) in zip(pairs, comparisons, strict=True):
            if tuple(pair["left"]) != grids[i] or tuple(pair["right"]) != grids[j]:
                raise ValueError("Incorrect grid pair")
            if pair["stride_s"] != grids[i][0]:
                raise ValueError("Incompatible comparison interval")
        fine = data["fine_time_at_300s"]
        if fine["stride_s"] != 300:
            raise ValueError("Time refinement requires common timestamps every 300 s")
        for pair in [*pairs, fine]:
            for field in fields:
                peak = pair["maxima"][field]
                if (not isfinite(peak["abs"]) or peak["abs"] < 0
                        or not 0 < peak["time_s"] <= 86400 or peak["time_s"] % pair["stride_s"]):
                    raise ValueError("Invalid maximum or off-grid timestamp")
        for axis, coarse, refined in (("time", pairs[0], fine), ("space", pairs[2], pairs[3])):
            flags = {k: coarse["maxima"][k]["abs"] > refined["maxima"][k]["abs"] for k in fields}
            if flags != data[f"decreasing_{axis}"] or not all(flags.values()):
                raise ValueError("Recheck the conclusion that differences decrease")
        pressure, flow, fuel, stock, change = [pairs[-1]["maxima"][f]["abs"] for f in fields]
        fuel_text = f"{fuel:.2e}"
        rows.append(f"| {name} | {number(pressure, 3)} | {number(flow, 7)} | {fuel_text} | "
                    f"{number(stock, 3)} | {number(change, 3)} |")
    return "\n".join(rows)


def hydrogen_jt_table():
    report = read(VALIDATION / "h2-binary-thermophysics/detente-h2/resultats.json")
    points = report["isotherms"]
    if set(points) != {str(298.15 + 25 * i) for i in range(6)}:
        raise ValueError("Unexpected expansion isotherms")
    lines = ["| T (K) | Measurements | Bias | Mean absolute deviation | Maximum absolute deviation | Beyond u | Beyond 2u + 0.005 |",
             "|---|---:|---:|---:|---:|---:|---:|"]
    for key in ("count", "negative", "beyond_u", "beyond_2u_rounding"):
        if report["overall"][key] != sum(x[key] for x in points.values()):
            raise ValueError("Inconsistent expansion counts")
    for t, r in [*sorted(points.items()), ("Total", report["overall"])]:
        n = r["count"]
        if (n != (84 if t == "Total" else 14) or not 0 <= r["beyond_2u_rounding"] <= r["beyond_u"] <= n
                or not 0 <= r["negative"] <= n or not isfinite(r["max_abs"])
                or not abs(r["mean_signed"]) <= r["mean_abs"] <= r["max_abs"]):
            raise ValueError("Inconsistent expansion deviations")
        lines.append(f"| {t} | {n} | {number(r['mean_signed'], 5, True)} | "
                     f"{number(r['mean_abs'], 5)} | {number(r['max_abs'], 5)} | "
                     f"{r['beyond_u']} | {r['beyond_2u_rounding']} |")
    return "\n".join(lines)


def bukacek_tables():
    data = read(VALIDATION / "hydrates-e08/rosee/bukacek/resultats.json")
    contents = ["| Water content at measured T and P | Out of range | Comparisons | Relative bias | Mean absolute relative error | Maximum absolute relative error |",
                "|---|---:|---:|---:|---:|---:|"]
    temperatures = ["| Temperature at measured y and P | Bracketed roots | Bias (K) | Mean absolute error (K) | Maximum absolute error (K) | Maximum dry-basis effect (K) |",
                    "|---|---:|---:|---:|---:|---:|"]
    for key, name, total, outside in [("frost", "Frost et al.", 22, 6), ("fonseca", "Fonseca and von Solms", 6, 0)]:
        row = data[key]
        water, temp = row["content_percent"], row["temperature_k"]
        n, m = water["count"], temp["count"]
        if (row["total"] != total or row["outside"] != outside or n + outside != total
                or m + row["unbracketed"] != n or m != row["dry_pairs"] or not 0 < m <= n
                or not 0 <= row["max_dry_shift_k"] < float("inf")):
            raise ValueError("Bukacek coverage differs from archived results")
        for errors in (water, temp):
            if not abs(errors["bias"]) <= errors["mae"] <= errors["maximum_abs"] < float("inf"):
                raise ValueError("Inconsistent Bukacek errors")
        contents.append(f"| {name} | {outside} | {n} | {number(water['bias'], 2, True)} % | "
                        f"{number(water['mae'], 2)} % | {number(water['maximum_abs'], 2)} % |")
        temperatures.append(f"| {name} | {m} of {n} | {number(temp['bias'], 3, True)} | "
                            f"{number(temp['mae'], 3)} | {number(temp['maximum_abs'], 3)} | "
                            f"{number(row['max_dry_shift_k'], 3)} |")
    return "\n".join(contents), "\n".join(temperatures)


def paired_dew_table():
    base = VALIDATION / "hydrates-e08/rosee/bukacek"
    original = read(base / "resultats.json")
    data = read(base / "apparie.json")
    rows = ["| Publication | Pairs | Bukacek mean absolute deviation (K) | HEOS (K) | Bukacek closer | HEOS closer | Ties |",
            "|---|---:|---:|---:|---:|---:|---:|"]
    for key, name in (("frost", "Frost et al."), ("fonseca", "Fonseca and von Solms")):
        r, ref = data[key], original[key]
        a, b = r["bukacek"], r["heos"]
        n = a["count"]
        wins = (r["closer_bukacek"], r["closer_heos"], r["equal"])
        if (a != ref["temperature_k"] or r["total"] != ref["total"] or n != b["count"]
                or r["excluded"] != dict(domain=ref["outside"], bukacek_only_missing=ref["unbracketed"],
                                         heos_only_missing=0, both_missing=0)
                or sum(wins) != n or not all(type(v) is int and v >= 0 for v in wins)
                or not abs(b["bias"]) <= b["mae"] <= b["maximum_abs"] < float("inf")):
            raise ValueError("Unpaired dew point sample")
        rows.append(f"| {name} | {n} | {number(a['mae'], 3)} | {number(b['mae'], 3)} | "
                    f"{wins[0]} | {wins[1]} | {wins[2]} |")
    return "\n".join(rows)


def replication_table():
    report = read(VALIDATION / "transient/replication/mesures.json")
    limits = {
        "pressure_pa": 0.001, "density_kg_m3": 1e-8, "flow_kg_s": 1e-9,
        "stock_kg": 1e-6, "vs_single_kg": 1e-6, "boundary_kg": 1e-6,
        "step_kg": 1e-8, "cumulative_kg": 1e-7, "cell_kg_s": 1e-10,
    }
    precisions = {1e-14: "10⁻¹⁴", 1e-15: "10⁻¹⁵", 5e-16: "5 × 10⁻¹⁶"}
    expected = {
        (tol, h, n, hourly) for tol in precisions for h in (2, 24)
        for n in (1, 16, 256, 2112) for hourly in (False, True)
    }
    cases = {}
    for row in report:
        key = (row["relative_tolerance"], row["hours"], row["copies"], row["hourly"])
        if type(row["hourly"]) is not bool or key not in expected or key in cases:
            raise ValueError(f"R08, unexpected or duplicate configuration {key}")
        errors = row["max_abs"]
        if errors.keys() != limits.keys() or not all(
            0 <= errors[name] <= limit for name, limit in limits.items()
        ) or row["pass"] is not True:
            raise ValueError(f"R08, verdict or threshold violated {key}")
        stock = key[2] * 900 * (3145728 - 16384 * key[1] - 0.5) / 131072
        if not abs(row["final_kg"] - stock) <= limits["stock_kg"] or not all(
            0 < row[name] and isfinite(row[name]) for name in ("elapsed_s", "peak_kib")
        ):
            raise ValueError(f"R08, invalid linepack or measurement {key}")
        cases[key] = row
    if cases.keys() != expected:
        raise ValueError("R08, incomplete test series")
    for (tol, h, n, _), row in cases.items():
        other = cases[tol, h, n, True]
        if any(other[k] != row[k] for k in ("final_kg", "max_abs")):
            raise ValueError("R08, output modes disagree")
    lines = [
        "| Tolerance | Output | Runtime (s) | Peak (KiB) | Per step (kg) | Cumulative (kg) |",
        "|---|---|---:|---:|---:|---:|",
    ]
    for tol, label in precisions.items():
        for hourly, mode in [(False, "Final"), (True, "Hourly")]:
            row = cases[tol, 24, 2112, hourly]
            errors = row["max_abs"]
            step, total = [f"{errors[k]:.4e}".replace("-", "−")
                           for k in ("step_kg", "cumulative_kg")]
            lines.append(
                f"| {label} | {mode} | {number(row['elapsed_s'], 6)} | {row['peak_kib']} | {step} | {total} |"
            )
    return "\n".join(lines)


def coupled_table():
    folder = VALIDATION / "series/d02-dynamic"
    report = read(folder / "coupled-result.json")
    protocol = read(folder / "coupled.json")
    limits = protocol["decision"]
    digest = hashlib.sha256((folder / "coupled.json").read_bytes()).hexdigest()
    if report["manifest"]["sources"]["coupled.json"] != digest or report["passed"] is not True:
        raise ValueError("D02, protocol or verdict mismatch")
    lines = [
        "| Quantity | Method | Mean absolute error (282 shared timestamps) | Persistence | Maximum | Coverage |",
        "|---|---|---:|---:|---:|---:|",
    ]
    for key, label, decimals, bound in [
        ("pressure_pa_abs", "Pressure (Pa)", 2, limits["pressure_max_abs_error_pa"]),
        ("flow_kg_s", "Mass flow (kg/s)", 5, limits["flow_max_abs_error_kg_s"]),
    ]:
        for mode, name in [("snapshot", "Snapshot"), ("window", "Window")]:
            result = report["reports"][mode]
            row = result[key]
            refusals = protocol["estimator"][mode + "_refusals"]
            n = protocol["duration_s"] // protocol["sample_interval_s"] + 1 - len(refusals)
            if not (
                result["refusals"] == refusals and row["count"] == n and row["common_count"] == 282
                and row["passed"] is True and row["coverage"] == row["covered"] / n
                and limits["coverage_lower_bound"] <= row["coverage"] <= 1
                and 0 <= row["common_mae"] <= row["max_abs"] <= bound
                and row["common_mae"] < row["previous_snapshot_mae"] and isfinite(row["previous_snapshot_mae"])
            ):
                raise ValueError(f"D02, inconsistent result for {mode} and {key}")
            values = [number(row[k], decimals) for k in ("common_mae", "previous_snapshot_mae", "max_abs")]
            lines.append(f"| {label} | {name} | " + " | ".join(values) + f" | {row['covered']}/{n} |")
    return "\n".join(lines)


def vessel_table():
    report = read(VESSEL / "comparaison.json")
    lines = [
        "| Blowdown | Assumption | Bias | Mean absolute error | Maximum absolute error | Intersections | With reading allowance |",
        "|---|---|---:|---:|---:|---:|---:|",
    ]
    for key, name in [("fast", "Fast"), ("slow", "Slow")]:
        for model, label in [("adiabatic", "Adiabatic"), ("isothermal", "Isothermal")]:
            row = report[key][model]
            if not (0 <= row["compatible"] <= row["expanded"] <= row["count"] == 48
                    and all(isfinite(row[k]) for k in ("bias", "mae", "max_abs"))):
                raise ValueError("Inconsistent blowdown results")
            lines.append(f"| {name} | {label} | {number(row['bias'], 5, True)} | {number(row['mae'], 5)} "
                         f"| {number(row['max_abs'], 5)} | {row['compatible']}/48 | {row['expanded']}/48 |")
    return "\n".join(lines)


def vessel_passage_table():
    report = read(VESSEL / "etude/mesures.json")
    checks = report["numerique"]
    if not (checks["passages"] == 36 and 0 <= checks["ecart_max"] < 1e-7
            and 0 <= checks["variation_simpson"] < 1e-9):
        raise ValueError("Threshold crossing time check failed")
    lines = [
        "| p/p₀ | Fast test range | Adiabatic | Isothermal | Slow test range | Adiabatic | Isothermal |",
        "|---:|---:|---:|---:|---:|---:|---:|",
    ]
    targets = [0.8, 0.6, 0.4, 0.25, 0.15]
    for target, fast, slow in zip(targets, report["rapide"], report["lente"], strict=True):
        cells = [number(target, 2)]
        for row in (fast, slow):
            lo, hi = row["debut"], row["fin"]
            if not (row["exploitable"] is True and row["cible"] == target and 0 <= lo <= hi <= 6):
                raise ValueError("Inconsistent pressure reading")
            cells.append(f"{number(lo, 3)} to {number(hi, 3)}")
            for key in ("adiabatic", "isothermal"):
                t = row[key]["tau"]
                if not 0 < t <= 6 or row[key]["compatible"] is not (lo <= t <= hi):
                    raise ValueError("Crossing and verdict disagree")
                cells.append(number(t, 3))
        lines.append("| " + " | ".join(cells) + " |")
    return "\n".join(lines)


def reserve_table():
    report = read(ROOT / "docs/testing/observation-prevision-r12-reserves.json")
    rows = report["runs"]
    lines = [
        "| Draw | Phase (min) | Original maximum | Guarded maximum | Guarded mean absolute error | Persistence |",
        "|---|---:|---:|---:|---:|---:|",
    ]
    keys = []
    for i, (base, guarded) in enumerate(rows, 1):
        inputs = base["fixture"]
        phase = inputs["phase_minutes"]
        keys.append(f"{inputs['seed']}:{phase}\n")
        if not (inputs == guarded["fixture"] and base["snapshot"] == guarded["snapshot"]
                and base["policy"] == "original" and guarded["policy"] == "conflict_guard"
                and base["common"][2] == guarded["common"][2]):
            raise ValueError("R12, unpaired comparison")
        for r in (base, guarded):
            common = r["common"]
            if not (len(common) == 3 and all(c["samples"] == 4191 for c in common)
                    and r["snapshot"]["samples"] == 4192 and r["window"]["samples"] == 4194
                    and all(.9 <= r[k]["coverage"] <= 1 for k in ("snapshot", "window"))
                    and all(0 <= c["mae_pa"] < common[2]["mae_pa"] for c in common[:2])
                    and 0 <= r["snapshot"]["max_abs_pa"] <= 175
                    and r["window"]["max_abs_pa"] == abs(r["worst_window"]["estimate_pa"] - r["worst_window"]["truth_pa"])
                    and r["window_gate_passes"] == (r["window"]["max_abs_pa"] <= 300)):
                raise ValueError("R12, inconsistent data or thresholds")
        if not guarded["window_gate_passes"] or len(guarded["switched_minutes"]) != 6:
            raise ValueError("R12, guarded window failed")
        values = [base["window"]["max_abs_pa"], guarded["window"]["max_abs_pa"],
                  guarded["common"][1]["mae_pa"], guarded["common"][2]["mae_pa"]]
        lines.append(f"| {i} | {phase} | " + " | ".join(number(v, 2) for v in values) + " |")
    if len(set(keys)) != 5 or len(keys) != 5 or hashlib.sha256("".join(keys).encode()).hexdigest() != report["sha256_keys"]:
        raise ValueError("R12, draws differ from the sealed set")
    return "\n".join(lines)


def demand_table():
    report = read(ROOT / "docs/testing/forecast-d03/variation-odre.json")
    series = {"distribution-natran": "Distribution excluding Teréga", "distribution-terega": "Teréga distribution",
              "distribution-idf": "Île-de-France", "distribution-occitanie": "Occitanie",
              "centrales-natran": "Power plants"}
    lines = ["| Receipt | Series | Peaks | Baseline MAE | Variant MAE | Baseline peak MAE | Variant peak MAE |",
             "|---|---|---:|---:|---:|---:|---:|"]
    for mode, delay in (("main", "Fast"), ("sensitivity", "Late")):
        if set(report[mode]) != set(series):
            raise ValueError("ODRÉ series differ from the plan")
        for key, name in series.items():
            case = report[mode][key]
            n = case["peaks"]["pairs"]
            if case["grid"] != 7296 or case["all"]["pairs"] != 7248 or not 0 < n <= 7248:
                raise ValueError("Inconsistent ODRÉ denominators")
            values = [case[group][model]["mae_mwh"] for group in ("all", "peaks")
                      for model in ("baseline", "variation")]
            if any(not isfinite(x) or x < 0 for x in values):
                raise ValueError("Invalid ODRÉ absolute error")
            lines.append(f"| {delay} | {name} | {n} | " + " | ".join(number(x, 2) for x in values) + " |")
    return "\n".join(lines)


def sonic_refinement_table(real):
    folder = NITROGEN / "amorcage"
    modes = ("uniform", "fixed", "growing")
    if real:
        rows = read(folder / "raffinement-heos.json")
    else:
        data = read(folder / "raffinement-ideal.json")
        rows = [{"cells": r["cells"], "modes": {m: data[m][i] for m in modes}}
                for i, r in enumerate(data["uniform"])]
    if [r["cells"] for r in rows] != [256, 512, 1024, 2048]:
        raise ValueError("Unexpected expansion grids")
    lines = ["| Cells | Cell transits | Handover (ms) | Accepted maximum (Pa) | Predictor maximum (Pa) | Accepted maximum from 10 ms (Pa) |",
             "|---:|---:|---:|---:|---:|---:|"]
    for row, count in zip(rows, (16, 23, 32, 46), strict=True):
        n = row["cells"]
        if real and row["excluded"] != (["PT216"] if n == 256 else []):
            raise ValueError("Unexpected excluded positions")
        for key, width in zip(modes, (0, 32, count), strict=True):
            r = row["modes"][key]
            errors = r["relative_residuals"]
            if (r.get("cells", n) != n or r["widths"] != width or not 0 <= r["start_ms"] < 10
                    or set(errors) != {"kg", "kg_m_s", "j"}
                    or not all(0 <= x < 1e-10 for x in errors.values())):
                raise ValueError("Inconsistent expansion startup or balance")
            values = [r[k] for k in ("max_accepted_pa", "max_predictor_pa", "max_late_pa")]
            if not all(isfinite(x) and x >= 0 for x in values) or values[2] > values[0]:
                raise ValueError("Inconsistent pressure deviation")
            if real and (r["changes"] or [a["bar"] for a in r["errors"]] != [2, 5, 10, 15, 20]
                         or sum(a["pairs"] for a in r["errors"]) != (43 if n == 256 else 46)):
                raise ValueError("Expansion crossings cannot be compared")
            if n == 1024 and key == "growing":
                if r != row["modes"]["fixed"]:
                    raise ValueError("Identical handovers produced different results")
                continue
            lines.append(f"| {n} | {width} | {number(r['start_ms'], 3)} | "
                         + " | ".join(number(v, 2) for v in values) + " |")
    return "\n".join(lines)


def sonic_arrivals_table():
    report = read(NITROGEN / "amorcage/raffinement-heos.json")[-1]["modes"]
    lines = ["| Pressure drop (bar) | Crossings | Immediate (µs) | 32 cell transits (µs) | 46 cell transits (µs) |",
             "|---:|---:|---:|---:|---:|"]
    for idx, (level, n) in enumerate(zip((2, 5, 10, 15, 20), (10, 10, 9, 9, 8), strict=True)):
        samples = [report[m]["errors"][idx] for m in ("uniform", "fixed", "growing")]
        if not all(s["bar"] == level and s["pairs"] == n
                   and 0 <= s["mae_us"] <= s["max_us"] < float("inf") for s in samples):
            raise ValueError("Inconsistent crossing times or counts")
        lines.append(f"| {level} | {n} | " + " | ".join(number(s["mae_us"], 3) for s in samples) + " |")
    return "\n".join(lines)


INVENTORY = VALIDATION / "transient/b13/pointes/campagne/stock"


def inventory_table():
    report = read(INVENTORY / "grilles.json")
    records = report["records"]
    trials, repeats = records[:4], records[4:]
    if [r["step_s"] for r in trials] != [300, 360, 450, 600] or len(repeats) != 3:
        raise ValueError("Incomplete linepack grids")
    if report["engine_sha256"] != read(INVENTORY / "resultats.json")["provenance"]["engine_sha256"]:
        raise ValueError("Refill engine differs")
    lines = [
        "| Step (s) | CLI runtime (s) | Pressure (Pa) | Inlet flow (kg/s) | Outlet flow (kg/s) | Linepack (kg) |",
        "|---:|---:|---:|---:|---:|---:|",
    ]
    limits = {"pressure_pa_abs": (100, 3), "inlet_mass_flow_kg_s": (.01, 6),
              "outlet_mass_flow_kg_s": (.01, 6), "linepack_kg": (10, 3)}
    for row in records:
        check = row["controls"]
        if not (row["ok"] and not row["code"] and row["b13"]["passed"]
                and check["admissible"] and check["complete"] and check["steps"] * row["step_s"] == 86400
                and abs(check["delta_stock_kg"]) <= 2619 and isfinite(row["cli_seconds"]) and row["cli_seconds"] > 0):
            raise ValueError("Refill check failed")
        values = [str(row["step_s"]), number(row["cli_seconds"], 3)]
        for field, (threshold, precision) in limits.items():
            gap = row["b13"]["gaps"][field]
            if gap["threshold"] != threshold or not 0 <= gap["absolute"] <= threshold:
                raise ValueError("Hourly refill threshold exceeded")
            values.append(number(gap["absolute"], precision))
        if row in trials:
            lines.append("| " + " | ".join(values) + " |")
    typical = median(r["cli_seconds"] for r in repeats)
    if (report["selected_s"] != 600 or typical != report["median_cli_s"]
            or any(r[k] != trials[-1][k] for r in repeats
                   for k in ("input_sha256", "controls", "step_s", "b13"))):
        raise ValueError("Inconsistent refill confirmation")
    lines.extend(["", f"The median CLI runtime over three confirmation runs at 600 s was **{number(typical, 3)} s**."])
    return "\n".join(lines)


def check_tables(write):
    count = 0
    for path, blocks in [
        *public_passages(ROOT),
        (INVENTORY / "grilles.md", [("recharge", inventory_table)]),
        (VESSEL / "README.md", [("cuves", vessel_table)]),
        (VESSEL / "etude/README.md", [("cuvepassages", vessel_passage_table)]),
        (NITROGEN / "amorcage/raffinement-ideal.md", [("ideal", lambda: sonic_refinement_table(False))]),
        (NITROGEN / "amorcage/raffinement-heos.md", [
            ("heos", lambda: sonic_refinement_table(True)), ("passagesheos", sonic_arrivals_table),
        ]),
        (VALIDATION / "series/d02-dynamic/README.md", [("coupled", coupled_table)]),
        (VALIDATION / "transient/replication/README.md", [("replication", replication_table)]),
        (VALIDATION / "hydrates-e08/rosee/bukacek/README.md", [
            ("teneur", lambda: bukacek_tables()[0]), ("temperature", lambda: bukacek_tables()[1]),
            ("apparie", paired_dew_table)
        ]),
        (VALIDATION / "transient/b14/maillage11.md", [
            ("maillage11", service_grid_table), ("ecarts11", service_grid_delta_table)
        ]),
        (VALIDATION / "h2-binary-thermophysics/detente-h2/README.md", [("detenteh2", hydrogen_jt_table)]),
        (VALIDATION / "benchmarks/d14-full-networks/parallele.md", [("fils", scaling_table)]),
        (VALIDATION / "cases/gerg-nist-grid/README.md", [("precision", gerg_table)]),
        (VALIDATION / "nominations/c12-day582/cout.md", [("energie582", energy_table)]),
        (VALIDATION / "nominations/c12-day582/README.md", [("masse582", mass_table)]),
        (HYDROGEN / "README.md", [("pression", pressure_table), ("stock", stock_table)]),
        (ROOT / "docs/testing/observation-prevision-r12.md", [("reserves", reserve_table)]),
        (ROOT / "docs/testing/forecast-d03/variation-odre.md", [("demande", demand_table)]),
        (NITROGEN / "gaz_reel.md", [("azote", nitrogen_table)]),
        (TRIANGLE / "simone.md", [("triangle", triangle_table)]),
        (VALIDATION / "series/eng2s-d02/README.md", [("eng2s", eng2s_table)]),
        (VALIDATION / "hydrates-e08/rosee/README.md", [("rosee", dew_table)]),
        (NITROGEN / "paroi/README.md", [("paroi", wall_table)]),
        (NITROGEN / "trajet/README.md", [
            ("passages", missing_passages), ("retards", delay_table), ("sonique", sonic_table)
        ]),
    ]:
        count += len(blocks)
        old = path.read_text(encoding="utf-8")
        new = old
        for key, renderer in blocks:
            new = update_block(new, key, renderer())
        if old != new:
            if not write:
                diff = "".join(
                    unified_diff(old.splitlines(True), new.splitlines(True), n=1)
                )
                raise ValueError(
                    f"Table differs from the report in {path.relative_to(ROOT)}\n{diff}"
                )
            path.write_text(new, encoding="utf-8")
    return count


@lru_cache(maxsize=None)
def anchors(path):
    text = path.read_text(encoding="utf-8")
    headings = re.findall(r"^#{1,6}[ \t]+(.+)$", text, re.MULTILINE)
    ids = set(re.findall(r'<(?:a|span)\s+(?:name|id)="([^"]+)"', text))
    for title in headings:
        slug = re.sub(r"[^\w -]", "", title.strip().lower()).replace(" ", "-")
        target = slug
        i = 0
        while target in ids:
            i += 1
            target = f"{slug}-{i}"
        ids.add(target)
    return ids


def check_links(root, paths):
    errors = []
    count = 0
    for path in paths:
        fence = None
        for line_num, line in enumerate(
            path.read_text(encoding="utf-8").splitlines(), 1
        ):
            if line.lstrip().startswith(("```", "~~~")):
                marker = line.lstrip()[:3]
                if not fence or fence == marker:
                    fence = marker if not fence else None
                continue
            if fence:
                continue
            for raw in re.findall(r"\]\(([^\s)]+)\)", line):
                url = urlsplit(raw)
                if url.scheme or url.netloc:
                    continue
                target = (
                    (path.parent / unquote(url.path)).resolve() if url.path else path
                )
                count += 1
                if (
                    not target.is_relative_to(root)
                    or not target.exists()
                    or (
                        url.fragment
                        and target.suffix == ".md"
                        and unquote(url.fragment) not in anchors(target)
                    )
                ):
                    errors.append(f"{path.relative_to(root)}:{line_num} → {raw}")
    if errors:
        raise ValueError("Unresolved local links\n" + "\n".join(errors))
    return count


def native_result(validation):
    """Report the original paired comparison, without extrapolating its timing."""
    directory = validation / "transient/osiadacz_triangle"
    run = read(directory / "native74.json")
    digest = hashlib.sha256((directory / "reference-input.json").read_bytes()).hexdigest()
    if (run["paired"] is not True or run["input_sha256"] != digest
            or run["max_spread"] != {"Pa": 0, "kg": 0, "Sm3/s": 0}
            or not 0 <= run["max_balance_kg"] <= 1e-5):
        raise ValueError("Check the native triangle comparison")
    rows = []
    for machine in ("x86_64", "aarch64"):
        host, times = run["systems"][machine], run["process_s"][machine]
        series = times["measured"]
        if (len(series) != 5 or any(not isfinite(t) or t <= 0 for t in series)
                or host["cpu_max"] != "200000 100000" or host["rayon"] != 1
                or (min(series), median(series), max(series))
                != (times["minimum"], times["median"], times["maximum"])):
            raise ValueError("Check native settings and timing distribution")
        rows.append(f'| `{machine}` | {times["median"]:.3f} | {min(series):.3f} | {max(series):.3f} |')
    return f"""### Native triangle comparison

The [paired run](https://github.com/Improba/gazflow/actions/runs/53120352100)
at `{run["revision"][:8]}` used one Rayon worker and a two-CPU quota. Across
both hosts and all twelve executions, the maximum difference was zero
for every sampled pressure, standard flow and inventory. The largest
absolute cumulative mass defect was {run["max_balance_kg"]:.3e} kg.

| Linux host | Median (s) | Minimum (s) | Maximum (s) |
|---|---:|---:|---:|
{rows[0]}
{rows[1]}

Each row excludes one warm-up and covers five measured processes.
The [archived summary](science/validation/transient/osiadacz_triangle/native74.json)
records processor identifiers, binaries and individual times. Hardware
and runner load differ. These observations cannot isolate the effect of
the instruction set or establish accuracy against measurements."""


def public_passages(root):
    """Bind the network, measurement scope, units and outcomes in one generated block."""
    validation = root / "docs/science/validation"
    pool = read(validation / "benchmarks/d14-full-networks/pool66/pool66.json")
    pilot = validation / "transient/c05/pilotage60"
    combined = read(pilot / "combine.json")
    runs = combined["runs"]
    selection = read(pilot / "amont-resultat.json")
    settings = pool["settings"]
    proof = pool["identity"]["proof"]
    modes = pool["identity"]["station_modes_at_end"]
    if (pool["identity"]["simulated_seconds"] != 86400 or len(modes) != 29
            or set(modes.values()) != {"bypass"}
            or settings["GAZFLOW_D14_DATASET"] != "GasLib-135"
            or settings["GAZFLOW_D14_WORKERS"] != "2" or pool["performance_qualified"] is not False
            or proof["pipe_storage"] != "isothermal" or proof["estimator"] != "embedded"
            or proof["adaptive"] is not True or proof["max_seconds"] != 300):
        raise ValueError("Unexpected GasLib-135 benchmark")
    rows = []
    for arm, label in (("main", "Main thread"), ("pool", "Rayon worker")):
        durations = pool[arm]["duration_ms"]["values"]
        processes = pool[arm]["elapsed_s"]["values"]
        if (len(durations) != pool["pairs"] or len(processes) != pool["pairs"]
                or not all(isfinite(x) and x > 0 for x in durations + processes)):
            raise ValueError("Invalid GasLib-135 timing series")
        solver, process = median(durations) / 1000, median(processes)
        if solver <= 2:
            raise ValueError("Review GasLib-135 target verdict")
        rows.append(f"| {label} | {solver:.3f} s | {process:.3f} s |")
    main = median(pool["main"]["duration_ms"]["values"]) / 1000
    count = 2 * (pool["pairs"] + pool["warmup_pairs"])
    steps = pool["identity"]["accepted_steps"]
    pipes = len(selection["settings"]["pipes"])
    if (set(runs) != {"75", "37.5"} or combined["passed"] is not True
            or not 0 <= combined["time"]["gap_pa"] < 5
            or combined["time"]["under_5_pa"] is not True
            or abs(runs["75"]["stock_change_kg"]) >= 0.05):
        raise ValueError("Review GasLib-4197 combined verification")
    for step, run in runs.items():
        if (run["origin_sha256"] != selection["runs"]["front" + step]["origin"]
                or not isfinite(run["elapsed_s"]) or run["elapsed_s"] <= 300
                or not abs(run["balance_kg"]) <= 1e-7 or run["gates"]["limits_and_mass"] is not True
                or run["gates"]["inventory_within_1kg"] is not True
                or not -1 <= run["stock_change_kg"] < 0):
            raise ValueError("Unexpected GasLib-4197 run or verdict")
    coarse, fine = runs["75"], runs["37.5"]
    coarse_time = f'{coarse["elapsed_s"]:,.0f}'
    fine_time = f'{fine["elapsed_s"]:,.0f}'
    home = f"""For a simulated day on **GasLib-135**, the median solver time was
**{main:.3f} s** in the [isothermal benchmark](docs/science/validation/benchmarks/d14-full-networks/pool66/README.md)
with all 29 stations in bypass. On **GasLib-4197**, one run with thermal
relaxation and a maximum step of 75 s took **{coarse_time} s**, excluding the
setpoint search. These workloads differ in physics as well as size."""
    d14 = f"""### GasLib-135 on 28 December 2026

The [thread placement experiment](science/validation/benchmarks/d14-full-networks/pool66/README.md) used isothermal storage, the embedded TR-BDF2 estimator, a 300 s maximum step and a 0.01% withdrawal ramp. All 29 stations stayed in bypass. Each run accepted {steps} steps. All {count} runs, including warm-up, reproduced the reference trajectories and final state fingerprints.

| Where the solver ran | Median simulation time | Median process time |
|---|---:|---:|
{rows[0]}
{rows[1]}

Neither variant reached the 2 s target. The experiment changes where the solver starts within the same two-worker configuration. It does not measure scaling with the number of threads."""
    c05 = f"""On [GasLib-4197, nomination 1590](science/validation/transient/c05/pilotage60/README.md#cross-check-without-new-correction), the controller adjusts the final
pressure at one source. With the same setpoint and {pipes} refined pipes,
one day takes **{coarse_time.replace(",", " ")} s at a maximum step of 75 s** and **{fine_time.replace(",", " ")} s at
37.5 s**. The corresponding linepack deficits are {-coarse["stock_change_kg"]:.3f} and {-fine["stock_change_kg"]:.3f} kg.
These individual timings exclude the setpoint search. They exceed the
target of 300 s per day."""
    return [
        (root / "README.md", [("GasLib-135-4197", lambda: home)]),
        (root / "docs/performance.md", [
            ("native74", lambda: native_result(validation)),
            ("GasLib-135", lambda: d14), ("GasLib-4197", lambda: c05),
        ]),
        (pilot / "README.md", [("parcel-width", lambda: parcel_width_table(pilot, selection))]),
    ]


def parcel_width_table(pilot, selection):
    previous = read(pilot.parent / "fenetre59/resultats.json")
    short = read(pilot / "front-resultat.json")
    rows = [
        "| Selection | Deviation from fine classes at 75 s (Pa) | At 37.5 s (Pa) | Deviation between steps (Pa) | Parcel peak at 37.5 s | Durations at 75 s and then at 37.5 s (s) |",
        "|---|---:|---:|---:|---:|---:|",
    ]

    def spaced(value):
        return f"{value:,.0f}".replace(",", " ")

    def append(label, source, prefix, gap):
        a, b = [source["runs"][prefix + t] for t in ("75", "37.5")]
        gaps = source["gaps"]
        deviation = ("Reference | Reference" if prefix == "fines" else
                     " | ".join(f'{gaps[prefix + t]["gap_pa"]:.3f}' for t in ("75", "37.5")))
        rows.append(f'| {label} | {deviation} | {gap:.3f} | {spaced(b["peak_total_parcels"])} | '
                    f'{spaced(a["elapsed_s"])} / {spaced(b["elapsed_s"])} |')

    def temporal(key):
        series = previous["hourly"][key]
        if [r["t_s"] for r in series] != list(range(3600, 86401, 3600)):
            raise ValueError("Incomplete hourly series")
        for t in ("75", "37.5"):
            name = key + t
            if previous["runs"][name]["sha256"] != selection["runs"][name]["sha256"]:
                raise ValueError("Incompatible parcel reference")
        return max(r["gap_pa"] for r in series)

    append("[0.001 everywhere](../fenetre59/resultats.json)", selection, "milieu", temporal("milieu"))
    for source, file in ((short, "front"), (selection, "amont")):
        size = len(source["settings"]["pipes"])
        append(f"[{size} pipes]({file}-resultat.json)", source, "front", source["gaps"]["time"]["gap_pa"])
    append("0.0001 everywhere", selection, "fines", temporal("fines"))
    size = len(selection["settings"]["pipes"])
    gaps = selection["gaps"]
    a, b, delta = [gaps[key] for key in ("front75", "front37.5", "time")]
    if (not all(0 <= g["gap_pa"] < 5 and g["under_5_pa"] is True and g["pairs"] == 4197 * 24
                for g in (a, b, delta)) or a["node"] != b["node"] or delta["t_s"] != 86400):
        raise ValueError("Review the 5 Pa comparison")
    rows.append(f"""
With uniform 0.001 bins, the largest hourly difference from the fine
reference occurs at `{gaps["milieu75"]["node"]}` at {gaps["milieu75"]["t_s"]/3600:g} h on the 75 s grid and
at `{gaps["milieu37.5"]["node"]}` at {gaps["milieu37.5"]["t_s"]/3600:g} h on the 37.5 s grid. Refining {size}
pipes shifts that maximum to `{a["node"]}` at {a["t_s"]/3600:g} h on the 75 s grid and
{b["t_s"]/3600:g} h on the 37.5 s grid. The largest difference between the two refined
runs occurs at `{delta["node"]}` at midnight. **All three hourly maxima for
the {size}-pipe selection are below 5 Pa.** The [recorded comparisons](amont-resultat.json)
cover {a["pairs"]:,} node-time pairs each.""")
    return "\n".join(rows)


def check_coverage(root):
    """Compare the current public ledger to the register, family counts and summaries."""
    plans = root / "docs/plans"
    public = plans / "parite-donnees-publiques.md"
    register = plans / "plan-implementation-simone.md"
    expected = [f"R{i:02}" for i in range(1, 24)]
    families = re.findall(r"^\| \*\*(R\d\d)\*\* · (F[1-4]) · ",
                          register.read_text(encoding="utf-8"), re.MULTILINE)
    if [code for code, _ in families] != expected:
        raise ValueError("The use case register must be complete and ordered")
    rows = []
    family = None
    for line in public.read_text(encoding="utf-8").splitlines():
        if heading := re.match(r"^### (F[1-4]) · ", line):
            family = heading[1]
        if re.match(r"^\| R\d\d ", line):
            match = re.match(r"^\| (R\d\d) [^|]+ · (reference case|open) \|", line)
            if not match:
                raise ValueError(f"Missing or unknown use case status in {line[:30]}")
            rows.append((match[1], family, match[2] == "reference case"))
    if [(code, group) for code, group, _ in rows] != families:
        raise ValueError("Use cases or families differ between the public plan and the register")
    summary = f"**{sum(covered for _, _, covered in rows)} reproducible workflows across {len(rows)} use cases**"
    comparison = root / "docs/comparison.md"
    for path in (comparison, register, public, plans / "essais-reprise.md", root / "docs/science/README.md"):
        if path.read_text(encoding="utf-8").count(summary) != 1:
            raise ValueError(f"Update the count in {path} (expected {summary})")
    counts = re.findall(r"^\| (F[1-4]) · [^|]+ \| (\d+) of (\d+) \|",
                        comparison.read_text(encoding="utf-8"), re.MULTILINE)
    expected_counts = []
    for group in ("F1", "F2", "F3", "F4"):
        covered = [ok for _, family, ok in rows if family == group]
        expected_counts.append((group, str(sum(covered)), str(len(covered))))
    if counts != expected_counts:
        raise ValueError(f"Inconsistent family counts in {comparison}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--write-tables",
        action="store_true",
        help="Regenerate tables and figures from previously verified reports.",
    )
    args = parser.parse_args()
    for script in ("verifier_mesures.py", "verifier_bilan.py", "verifier_courant.py"):
        subprocess.run(
            [sys.executable, "-B", str(VALIDATION / "benchmarks/d14-full-networks" / script)],
            check=True,
        )
    subprocess.run(
        [sys.executable, "-B", "-m", "unittest", "discover", "-s",
         str(VALIDATION / "transient/b13/pointes")],
        check=True,
    )
    for suite in (NITROGEN / "groves", INVENTORY, INVENTORY / "pilotage",
                  VALIDATION / "racleur-e02", VALIDATION / "planning/decision38",
                  VALIDATION / "planning/bilan52", VALIDATION / "transient/e06/branches51",
                  VALIDATION / "transient/e06/branches53", VESSEL / "echange53",
                  VALIDATION / "transient/r03-web/raffinement",
                  VALIDATION / "series/h2-simnet-transfert/stock-horodate"):
        subprocess.run([sys.executable, "-B", "-m", "unittest", "discover", "-s", str(suite)], check=True)
    tables = check_tables(args.write_tables)
    figures = {
        "stock-semaine.svg": weekly_chart(read(INVENTORY / "cycle7.json"), read(INVENTORY / "pilotage/pilotage.json")),
        "raffinement-debit.svg": refinement_chart(read(VALIDATION / "transient/b13/pointes/raffinement.json")),
        "stock-horaire.svg": stock_chart(read(VALIDATION / "transient/b13/pointes/mesures.json")),
        "detente-sonique.svg": sonic_chart(read(NITROGEN / "amorcage/raffinement-heos.json")),
        "temps-gaslib135.svg": duration_chart(
            read(VALIDATION / "benchmarks/d14-full-networks/reemploi.json")
        ),
        "mesures-masquees.svg": coupled_chart(read(VALIDATION / "series/d02-dynamic/coupled-result.json")),
        "decharge-cuves.svg": vessel_chart(read(VESSEL / "points.json"), read(VESSEL / "comparaison.json")),
        "triangle-simone.svg": triangle_chart(triangle_deviations()),
    }
    check_figures(ROOT / "docs/assets", figures, args.write_tables)
    files = [
        ROOT / "README.md",
        ROOT / "docs/quickstart.md",
        ROOT / "docs/parcours.md",
        ROOT / "docs/assets/README.md",
        ROOT / "docs/plans/essais-reprise.md",
        ROOT / "docs/testing/prevoir42.md",
        ROOT / "docs/testing/reprise50/interruption.md",
        ROOT / "docs/testing/prevoir45.md",
        ROOT / "docs/testing/prevoir46.md",
        ROOT / "docs/testing/prevoir47.md",
        ROOT / "docs/testing/prevoir47b.md",
        *sorted((ROOT / "docs/testing/surveillance47").glob("*.md")),
        ROOT / "docs/testing/connecteurs-d07.md",
        *sorted((ROOT / "docs/testing/surveillance46").glob("*.md")),
        *sorted((ROOT / "docs/testing/surveillance45").glob("*.md")),
        *sorted((ROOT / "docs/testing/surveillance42").glob("*.md")),
        ROOT / "docs/testing/README.md",
        ROOT / "docs/testing/transport-plan-c10.md",
        ROOT / "docs/testing/estimation-d02-multiloop.md",
        ROOT / "docs/testing/observation-prevision-r12.md",
        *sorted((ROOT / "docs/testing/forecast-d03").rglob("*.md")),
        ROOT / "docs/plans/ecarts-simone.md",
        ROOT / "docs/plans/parite-donnees-publiques.md",
        ROOT / "docs/testing/passation40/rejeu.md",
        ROOT / "docs/testing/r14-inventaires.md",
        *sorted((ROOT / "scripts/r08-4197").glob("*.md")),
        *sorted(SCIENCE.rglob("*.md")),
        ROOT / "docs/plans/plan-implementation-simone.md",
    ]
    # Keep the required paths above and also check navigation from the guides,
    # English evidence copies and historical originals. Skip local docs/temp drafts.
    for folder in (".", "docs", "scripts/nova", "back/oracles/pandapipes", "deployment"):
        files.extend((ROOT / folder).glob("*.md"))
    for folder in ("architecture", "archive", "contracts", "examples", "personas", "plans", "testing"):
        files.extend((ROOT / "docs" / folder).rglob("*.md"))
    files = sorted(set(files))
    check_coverage(ROOT)
    count = check_links(ROOT, files)
    print(
        f"{count} local links checked in {len(files)} documents, {tables} tables and {len(figures)} figures verified."
    )


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, TypeError, KeyError, IndexError) as exc:
        sys.exit(f"Scientific documentation check failed. {exc}")
