"""Generate or check the three-run timing plot from the measured report."""
import json
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).parent


def label(value):
    return f"{value:.2f}".replace(".", ",")


def plot(report):
    ink, muted, green = "#112e43", "#475d6b", "#007368"
    lines = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 910 384" role="img" aria-labelledby="titre info">',
        '<title id="titre">GasLib-582 avec compression, temps des deux programmes de J2</title>',
        '<desc id="info">Chaque point représente une intégration de 576 pas. Le tableau donne les médianes et le temps de référence sans cache.</desc>',
        '<rect width="910" height="384" rx="14" fill="#f6f9fa"/>',
        '<g font-family="system-ui, sans-serif">',
    ]

    def text(x, y, value, size=16, color=ink, bold=400, align="start"):
        lines.append(f'<text x="{x}" y="{y}" text-anchor="{align}" fill="{color}" '
                     f'font-size="{size}" font-weight="{bold}">{value}</text>')

    text(32, 43, "Combien de temps pour simuler demain ?", 26, ink, 700)
    text(32, 75, "GasLib-582 avec compression  ·  576 pas par jour  ·  2 CPU partagés", 17, muted)
    text(32, 119, "Consigne", 15, muted)
    text(190, 119, "Trois passages avec cache (s)", 15, muted)
    text(680, 119, "Médiane", 15, muted, 400, "middle")
    text(813, 119, "Sans cache¹", 15, muted, 400, "middle")
    for tick in range(0, 11, 2):
        x = 190 + tick * 40
        lines.append(f'<path d="M{x} 137 V262" stroke="#c9d6dd"/>')
        text(x, 286, tick, 15, muted, 400, "middle")
    for key, name, y in (("hold", "Maintien", 170), ("quarter", "Hausse", 230)):
        row = report[key]
        times = sorted(row["runtime_s"])
        if (len(times) != 3 or median(times) != row["median_s"]
                or not 0 < times[0] <= times[-1] <= 10 or row["steps"] != 576):
            raise ValueError("Mesures absentes ou hors échelle")
        text(32, y+6, name, 18, ink, 600)
        xs = [190 + t * 40 for t in times]
        lines.append(f'<path d="M{xs[0]:.2f} {y} H{xs[-1]:.2f}" stroke="{green}" stroke-width="3"/>')
        for i, x in enumerate(xs):
            fill = green if i == 1 else "white"
            lines.append(f'<circle cx="{x:.2f}" cy="{y}" r="6" fill="{fill}" stroke="{green}" stroke-width="3"/>')
        text(680, y+6, label(times[1])+" s", 19, green, 700, "middle")
        text(813, y+6, label(row["reference_s"])+" s", 18, ink, 500, "middle")
    text(32, 326, "Chaque pas est identique à sa référence. Le point plein indique la médiane.", 16, ink, 500)
    text(32, 357, "¹ Un seul passage antérieur par plan. Durées d’intégration hors préparation et contrôle.", 15, muted)
    return "\n".join(lines + ["</g></svg>", ""])


if __name__ == "__main__":
    figure = plot(json.loads((HERE / "rapport.json").read_text()))
    if sys.argv[1:] == ["--check"]:
        if figure != (HERE / "temps.svg").read_text():
            raise SystemExit("Figure des temps de reprise à régénérer")
    else:
        sys.stdout.write(figure)
