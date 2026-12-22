"""Représenter les relevés horaires du diagnostic 1590 sous les limites d’étude."""
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent


def render():
    row, = [r for r in json.loads((HERE / "pression.json").read_text()) if "day" in r]
    samples = [[0, row["p309_pa"], row["p677_pa"], 0], *row["day"]["hours_trace"]]
    if [t for t, *_ in samples] != list(range(25)):
        raise ValueError("Il faut un relevé par heure")
    svg = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 920 524" role="img">',
           '<title>GasLib-4197 modifié, marges de pression et variation du stock sur 24 h</title>',
           '<desc>Les deux marges horaires restent positives. Le stock baisse de près de 170 tonnes puis termine environ 2,45 tonnes sous le départ.</desc>',
           '<rect width="920" height="524" rx="14" fill="#f7fafc"/>',
           '<g font-family="system-ui,sans-serif" fill="#122d42">']
    def text(x, y, label, size=15, color="#122d42", align="start", weight=450):
        svg.append(f'<text x="{x}" y="{y}" text-anchor="{align}" font-size="{size}" fill="{color}" font-weight="{weight}">{label}</text>')

    def line(x1, y1, x2, y2, color):
        svg.append(f'<path d="M{x1} {y1}L{x2} {y2}" stroke="{color}" fill="none"/>')

    def curve(values, color):
        points = " ".join(f"{86+32*i},{y:.2f}" for i, y in enumerate(values))
        svg.append(f'<polyline points="{points}" stroke="{color}" stroke-width="3" stroke-linejoin="round" fill="none"/>')
        for i, y in enumerate(values):
            svg.append(f'<circle cx="{86+32*i}" cy="{y:.2f}" r="2.8" fill="{color}"/>')

    text(32, 38, "Deux pressions conformes, un stock à reconstituer", 24, weight=700)
    text(32, 67, "GasLib-4197 modifié  ·  hot_1590  ·  source 11 abaissée de 0,15 bar  ·  mesures simulées horaires")
    text(32, 101, "Marge avant la limite d’étude (bar)", 16, weight=650)
    text(387, 101, "309 au-dessus du minimum", 15, "#0756ad", weight=600)
    text(635, 101, "677 sous le maximum", 15, "#a23b00", weight=600)
    for i, label in enumerate(["0", "0,4", "0,8", "1,2"]):
        y = 256-44*i
        line(86, y, 854, y, "#7a90a3" if i == 0 else "#d4e0ea")
        text(74, y+5, label, align="end")
    curve([256-110*(p-5001325)/1e5 for _, p, _, _ in samples], "#0756ad")
    curve([256-110*(5300000-p)/1e5 for _, _, p, _ in samples], "#a23b00")
    text(32, 294, "Variation du stock depuis le départ (tonnes)", 16, weight=650)
    for change in (0, -60, -120, -180):
        y = 324 - 0.65*change
        line(86, y, 854, y, "#7a90a3" if not change else "#d4e0ea")
        text(74, y+5, str(change), align="end")
    curve([324-0.65*stock/1000 for _, _, _, stock in samples], "#007368")
    for t in range(0, 25, 4):
        text(86+32*t, 470, f"{t} h", align="middle")
    text(32, 505, "Le stock varie avec les apports et les soutirages. Le défaut de bilan se contrôle séparément.", 15)
    return "\n".join([*svg, "</g>", "</svg>", ""])


if __name__ == "__main__":
    print(render(), end="")
