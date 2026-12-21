"""Reproduce the external E08 comparison on two overlapping Semenov tables."""
import argparse
from decimal import Decimal
from hashlib import sha256
import json
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[4] / "scripts/hydrates-e08"))
import equilibrium as e08

XML_SHA256 = {
    "PMC10877679.1": "72796dc9ee09dff84769aaaf239c97ead611fe93f4603ee82009ad53d2c2caf9",
    "PMC9876827.1": "33aa2b3ce6357dfe7d15e3fb466e59d5813b9f8d736a5fed782178d3425c5715",
}


def table_one(folder, version):
    data = (folder / f"{version}.xml").read_bytes()
    if sha256(data).hexdigest() != XML_SHA256[version]:
        raise ValueError(f"{version}: unexpected XML, review the source")
    table = ET.fromstring(data).find(".//table-wrap[@id='tbl0001']")
    return [["".join(c.itertext()) for c in r] for r in table.findall("./table/tbody/tr")]


def observations(folder):
    # Table 1, system 1 (H2O). Footnotes a and b give expanded uncertainties.
    rows = table_one(folder, "PMC10877679.1")
    if rows[0][:6] != ["1", "H2O", "0", "0", "0", "0"] or rows[12][0] != "2":
        raise ValueError("unexpected water block")
    points = []
    for i, row in enumerate(rows[:12], 1):
        if (row[6] != str(i) or row[9:] != ["0", "0.1 K/h ramp heating"]
                or (i > 1 and any(row[:6]))):
            raise ValueError("unexpected sample, point or technique")
        points.append(e08.Point(i, int(Decimal(row[8]) * 1_000_000), 20_000, float(row[7]), 0.1))

    # First column group, DW spans five rows. Pressures printed to 0.01 MPa.
    old = table_one(folder, "PMC9876827.1")
    if old[0][0] != "DW":
        raise ValueError("unexpected DW block")
    matches = []
    for i, row in enumerate(old[:5]):
        t, p, shift = row[1:4] if i == 0 else row[:3]
        match, = (x.index for x in points if x.t == float(t) and
                  abs(x.p - Decimal(p) * 1_000_000) <= 5_000 and shift == "0")
        matches.append(match)
    if len(set(matches)) != 5:
        raise ValueError("repeated match")
    return points, matches


def sensitivity(band, point):
    """Residual extrema for an increasing linear segment with uncertain endpoints."""
    a, b = band.left, band.right
    if (b.index != a.index + 1 or a.p + a.up > point.p - point.up
            or b.p - b.up < point.p + point.up or a.t + a.ut >= b.t - b.ut):
        raise ValueError("requires a single resolved increasing segment")

    def residual(sign):
        left = a.p - sign * a.up
        right = b.p - sign * b.up
        weight = (point.p + sign * point.up - left) / (right - left)
        y = (1 - weight) * (a.t + sign * a.ut) + weight * (b.t + sign * b.ut)
        return y - (point.t - sign * point.ut)

    return [residual(-1), residual(1)]


def report(cache, folder):
    model, baseline = e08.load(cache)
    if baseline != json.loads((HERE.parent / "comparison.json").read_text()):
        raise ValueError("changed E08 reference or exclusions")
    points, matches = observations(folder)
    summary, _ = e08.compare(model.points, points)
    details = []
    for point in points:
        band = e08.bracket(model.points, point.p, point.up)
        if band is None:
            continue
        low, high = sensitivity(band, point)
        details.append({
            "row": point.index,
            "baseline_rows": [band.left.index, band.right.index],
            "touches_exclusion": any(not (e08.below(point.p + point.up, lo)
                                          or e08.below(hi, point.p - point.up))
                                     for lo, hi in model.conflicts),
            "liquid_dew_separation_impossible": band.high_k >= model.points[-1].t,
            "residual_k": round(band.interpolated_k - point.t, 6),
            "sensitivity_k": [round(low, 6), round(high, 6)],
        })
    return {
        "xml_sha256": XML_SHA256, "model": baseline["model"],
        "table_2024_rows_matching_2023_dw": matches,
        "table_2024_water_rows": len(points),
        "comparison_before_exclusions": summary,
        "details": details,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    parser.add_argument("xml", type=Path)
    args = parser.parse_args()
    try:
        print(json.dumps(report(args.cache, args.xml), indent=2, allow_nan=False))
    except (OSError, ValueError) as error:
        parser.error(str(error))
