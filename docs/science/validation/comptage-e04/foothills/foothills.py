"""Audit E04 against a sealed TC Energy daily report, without copying its tables."""
import argparse
from dataclasses import dataclass
from datetime import datetime
from decimal import Decimal as D
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tempfile
from zoneinfo import ZoneInfo

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[4] / "scripts/comptage-e04"))
import comptage

PDF_SHA256 = "f075e10b40ecc23739600aea4aebb487a0abdd752dd533e25be97aaf7e415942"
CSV_SHA256 = "5d0bf930e62fa1bc0131422a2570109f03877e58b35bc4b23350b744179eae41"
DAY_MS = 86_400_000
VOLUME_BASE = {"metering_pressure_pa_abs": 101325, "metering_temperature": "c15",
               "gas_basis": "dry"}
BASIS = {**VOLUME_BASE, "calorific": "gross", "combustion_temperature": "c15"}


@dataclass(frozen=True)
class Day:
    pcs_mj_m3: D
    volume_e3m3: D
    energy_gj: D


def read_pdf(path):
    """Match the exact printed digits of the fixed page, no fuzzy OCR."""
    data = path.read_bytes()
    if sha256(data).hexdigest() != PDF_SHA256:
        raise ValueError("unexpected TC Energy PDF")
    with tempfile.TemporaryDirectory() as temp:
        out = Path(temp) / "page"
        subprocess.run(["pdfimages", "-f", "31", "-l", "31", "-", str(out)],
                       input=data, check=True)
        ppm = (Path(temp) / "page-000.ppm").read_bytes()
    header = b"P6\n912 716\n255\n"
    if not ppm.startswith(header) or len(ppm) != len(header) + 912 * 716 * 3:
        raise ValueError("unexpected screenshot layout")
    pixels = ppm[len(header):]

    def glyph(row, x):
        start = ((257 + 22 * row) * 912 + x) * 3
        return b"".join(pixels[i:i + 15] for i in range(start, start + 9 * 912 * 3, 912 * 3))

    # The units digits of April 1 to 10 provide all ten templates.
    digits = {glyph(i, 75): str((i + 1) % 10) for i in range(10)}
    if len(digits) != 10:
        raise ValueError("ambiguous glyphs")

    def read(row, *columns):
        return "".join(digits.get(glyph(row, x), "?") for x in columns)

    csv = ""
    for i in range(16):
        date = read(i, 49, 56, 68, 75, 87, 94, 101, 108)
        if date != f"04{i + 1:02d}2024":
            raise ValueError("unexpected gas date")
        pcs = read(i, 280, 287) + "." + read(i, 297, 304)
        volume = read(i, 422, 429, 436, 443) + "." + read(i, 453)
        energy = read(i, 502, 509, 516, 523, 530, 537)
        csv += f"{date[2:4]},{pcs},{volume},{energy}\n"
    if sha256(csv.encode()).hexdigest() != CSV_SHA256:
        raise ValueError("disagreement with visual transcription")
    return [Day(*map(D, line.split(",")[1:])) for line in csv.splitlines()]


def archive(days, scenario):
    """Only PCS and volume are inputs. Energy remains reserved for comparison."""
    start = int(datetime(2024, 4, 1, 9, tzinfo=ZoneInfo("America/Chicago")).timestamp()) * 1000
    sources = {"tc": {"kind": "measured", "reference": f"TC Energy p.31 {PDF_SHA256}",
                      "method_version": "daily-display/v1"}}
    intervals = []
    for i, day in enumerate(days):
        begin = start + i * DAY_MS
        pcs = {"source": "tc", "quality": "suspect", "value": day.pcs_mj_m3 / D("3.6"),
               "absolute_bound": D("0.005") / D("3.6")}
        if scenario == "rotate":
            pcs["value"] = days[i - 1].pcs_mj_m3 / D("3.6")
        elif i == 14 and scenario == "gap":
            pcs.update(quality="missing", value=None, absolute_bound=None)
        elif i == 14 and scenario == "carry":
            sources["previous"] = {"kind": "substituted", "reference": "tc 2024-04-14",
                                   "method_version": "carry/v1", "reason": "PCS absent le 15"}
            pcs.update(source="previous", value=days[i - 1].pcs_mj_m3 / D("3.6"),
                       absolute_bound=None)
        intervals.append({
            "start_utc_ms": begin, "end_utc_ms": begin + DAY_MS,
            "volume_basis": VOLUME_BASE.copy(), "pcs_basis": BASIS.copy(),
            "observations": {
                "reference_volume_m3": {"source": "tc", "quality": "suspect",
                                        "value": day.volume_e3m3 * 1000, "absolute_bound": 50},
                "pcs_kwh_m3": pcs,
            },
        })
    return {"schema_version": "gazflow-comptage-e04/v1", "scope": "Foothills-SASK-Z9-p31",
            "grid": {"start_utc_ms": start, "step_ms": DAY_MS, "end_utc_ms": begin + DAY_MS},
            "sources": sources, "basis": BASIS.copy(), "intervals": intervals}


def gj(energy, field="value"):
    if energy is None or energy[field] is None:
        return None
    return (D(energy[field]) * D("0.0036")).quantize(D("0.00001"))


def audit(days, scenario):
    output = comptage.reconstruct(archive(days, scenario))
    summary = output["summary"]
    energy = summary["gross_energy_total_kwh"]
    residuals, unknown, outside, substituted = [], [], [], []
    for i, (day, result) in enumerate(zip(days, output["intervals"], strict=True), 1):
        if result["substituted_inputs"]:
            substituted.append(i)
        value = result["gross_energy_kwh"]
        if value is None:
            continue
        residuals.append(gj(value) - day.energy_gj)
        if value["lower"] is None:
            unknown.append(i)
        elif (gj(value, "lower") > day.energy_gj + D("0.5")
              or gj(value, "upper") < day.energy_gj - D("0.5")):
            outside.append(i)
    total = sum(day.energy_gj for day in days)
    return {
        "volume_days": summary["volume_coverage_ms"] // DAY_MS,
        "energy_days": summary["energy_coverage_ms"] // DAY_MS,
        "substituted_days": substituted, "unbounded_energy_days": unknown,
        "outside_rounding_days": outside,
        "known_gj": gj(summary["known_energy_kwh"]), "total_gj": gj(energy),
        "total_delta_gj": gj(energy) - total if energy else None,
        "lower_gj": gj(energy, "lower"), "upper_gj": gj(energy, "upper"),
        "daily_mae_gj": sum(map(abs, residuals)) / len(residuals),
        "max_abs_gj": max(map(abs, residuals)),
        "paired_pcs_mj_m3": (D(summary["weighted_pcs_on_covered_volume_kwh_m3"]["value"])
                             * D("3.6")).quantize(D("0.000001")),
    }


def report(path):
    days = read_pdf(path)
    # Independently read from the printed totals line.
    if sum(d.volume_e3m3 for d in days) != D("65404.2") or sum(d.energy_gj for d in days) != 2571867:
        raise ValueError("unexpected daily sums")
    return {"pdf_sha256": PDF_SHA256, "csv_sha256": CSV_SHA256,
            "basis": BASIS, "grid": archive(days, "dated")["grid"],
            "published_gj": 2571867, "published_m3": 65404200,
            "scenarios": {k: audit(days, k) for k in ("dated", "rotate", "gap", "carry")}}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pdf", type=Path)
    try:
        print(json.dumps(report(parser.parse_args().pdf), indent=2, default=str))
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.error(str(error))
