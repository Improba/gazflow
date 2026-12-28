"""Publish paired scores and a chart from the journal audit, without raw series."""
import json
from pathlib import Path
import sys

HERE = Path(__file__).parent
NAMES = {
    "distribution-natran": "Distribution excl. Teréga",
    "distribution-terega": "Teréga distribution",
    "distribution-idf": "Île-de-France",
    "distribution-occitanie": "Occitanie",
    "distribution-bretagne": "Bretagne",
    "distribution-grand-est": "Grand Est",
    "centrales-natran": "Power plants",
}
MODES = ("horaire", "differee", "horaire_pertes", "differee_pertes")


def extract(report):
    result = {}
    for mode in MODES:
        result[mode] = {}
        for name in NAMES:
            row = report["scenarios"][mode][name]
            previous = row["cohortes_repli42"]
            current = row["cohortes"]
            subset = {}
            for scope in ("reserve", "pertes") if mode.endswith("_pertes") else ("reserve",):
                n = 1416 if scope == "reserve" else 84
                scores = [item[scope]["scores"]["robuste"] for item in (previous, current)]
                if any(score["n"] != n for score in scores):
                    raise ValueError(f"{name} {mode} {scope} incomplet")
                subset[scope] = dict(n=n, avant=scores[0]["mae"], apres=scores[1]["mae"])
            result[mode][name] = dict(reference=row["reference"], refus_avant=row["refus_repli42"],
                                      refus_apres=row["refus"], **subset)
    return result


def chart(data):
    out = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 980 478" role="img" aria-labelledby="titre explication">',
        '<title id="titre">Change in mean absolute error during outages</title>',
        '<desc id="explication">The two models are compared over the same 84 hours of missing measurements.</desc>',
        '<rect width="980" height="478" rx="14" fill="#f3f7fa"/>',
        '<g font-family="DejaVu Sans,sans-serif" fill="#143047">',
        '<text x="35" y="41" font-weight="bold" font-size="24">Forecasting demand with missing measurements</text>',
        '<text x="35" y="75" font-size="17">Change in mean absolute error relative to the previous fallback over 84 h of outages</text>',
    ]
    for x, mode, label in [(450, MODES[2], "Hourly receipt"), (816, MODES[3], "Delayed receipt")]:
        out.append(f'<text x="{x-55}" y="119" font-size="18" font-weight="bold" text-anchor="middle">{label}</text>')
        out.append(f'<path d="M{x} 130v264" stroke="#90a6b0"/>')
        for i, (name, title) in enumerate(NAMES.items()):
            row = data[mode][name]["pertes"]
            delta = 100 * (row["apres"] / row["avant"] - 1)
            y = 154 + 37 * i
            width = 2.85 * abs(delta)
            if x == 450:
                out.append(f'<text x="35" y="{y+5}" font-size="16">{title}</text>')
            left, color, anchor, offset = ((x-width, "#007069", "end", -8) if delta < 0
                                           else (x, "#b04223", "start", 8))
            value = f"{delta:+.1f} %".replace("-", "−")
            out += [f'<rect x="{left:.2f}" y="{y-9}" width="{width:.2f}" height="18" rx="3" fill="{color}"/>',
                    f'<text x="{x+2.85*delta+offset:.2f}" y="{y+5}" font-size="15" text-anchor="{anchor}" fill="{color}">{value}</text>']
    out += ['<text x="35" y="427" font-size="16">Negative values indicate improvement. Error increases in four of the fourteen comparisons.</text>',
            '<text x="35" y="454" font-size="15">ODRÉ · January and February 2022 · One-hour horizon · Two simulated outages of 12 h and 72 h</text>',
            '</g>', '</svg>']
    return "\n".join(out) + "\n"


if __name__ == "__main__":
    data = json.loads((HERE / "bilan.json").read_text())
    if len(sys.argv) > 1 and extract(json.loads(Path(sys.argv[1]).read_text())) != data:
        raise ValueError("Écart aux 28 cas publiés")
    print(chart(data), end="")
