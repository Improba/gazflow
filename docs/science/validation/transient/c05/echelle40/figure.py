"""Variation de stock et écarts de pression à chaque fin de pas acceptée."""
import json
from math import ceil, floor, isfinite
from pathlib import Path

HERE = Path(__file__).resolve().parent


def draw(steps):
    t = [s["t_s"] for s in steps]
    if not t or t[0] <= 0 or t[-1] > 86400 or any(a >= b for a, b in zip(t, t[1:])):
        raise ValueError("Chronologie incorrecte")
    initial = steps[0]["linepack_kg"] - steps[0]["net_boundary_kg"]
    for s in steps:
        error = s["linepack_kg"] - initial - s["net_boundary_kg"]
        if not isfinite(error) or abs(error) > 0.001:
            raise ValueError("Bilan de masse à vérifier")
    delta = [(s["linepack_kg"] - initial) / 1000 for s in steps]
    low, high = ([s[key] for s in steps] for key in ("low_nodes", "high_nodes"))
    outside = [max(a, b) for a, b in zip(low, high)]
    first = next(x for x, count in zip(t, outside) if count)
    ink, muted, stock, alert, over = "#142f48", "#496075", "#007267", "#b7471b", "#5340a4"

    def label(x, y, value, size=15, color=ink, bold=400, align="start"):
        return (f'<text x="{x}" y="{y}" text-anchor="{align}" font-size="{size}" '
                f'font-weight="{bold}" fill="{color}">{value}</text>')

    def x_at(time):
        return 84 + 808 * time / 86400

    def grid(y, bottom):
        for hour in range(0, 25, 3):
            x = x_at(hour * 3600)
            yield f'<path d="M{x},{y} V{bottom}" stroke="#d7e1e9"/>'

    fig = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 940 562" role="img" aria-labelledby="titre texte">',
           '<title id="titre">GasLib-4197, suivi de la journée avec limites modifiées</title>',
           '<desc id="texte">Le stock baisse avant le premier écart de pression aux nœuds. Les limites de cette étude ont été élargies au départ.</desc>',
           '<rect width="940" height="562" rx="14" fill="#f8fafc"/>',
           '<g font-family="system-ui, sans-serif">',
           label(32, 41, "GasLib-4197 · Journée avec limites modifiées", 25, ink, 700),
           label(32, 71, "38 plafonds de pression et un minimum de débit modifiés pour accepter le point de départ", 16, muted),
           label(32, 117, "Stock par rapport au départ (t)", 17, stock, 700),
           label(32, 334, "Nœuds hors limites", 17, ink, 700),
           label(244, 334, "Sous le minimum", 16, alert, 700),
           label(428, 334, "Au-dessus du maximum", 16, over, 700)]
    for values, top, color, interval in [(delta, 145, stock, 100), (outside, 362, alert, 1)]:
        lo = min(0, floor(min(values) / interval) * interval)
        spacing = max(1, ceil((max(values + [0]) - lo) / (4 * interval))) * interval
        hi = lo + 4 * spacing
        fig.extend(grid(top, top + 134))
        for i in range(5):
            y, v = top + i * 33.5, hi - i * spacing
            stroke = "#899baa" if v == 0 else "#d7e1e9"
            fig.extend([f'<path d="M84,{y} H892" stroke="{stroke}"/>',
                        label(73, y + 5, v, 14, muted, align="end")])
        traces = [(values, color)] if top == 145 else [(low, alert), (high, over)]
        for trace, hue in traces:
            points = " ".join(f"{x_at(time):.2f},{top + (hi-val)*134/(hi-lo):.2f}"
                              for time, val in zip([0]+t, [0]+trace))
            fig.append(f'<polyline points="{points}" stroke="{hue}" stroke-width="2.8" fill="none"/>')
        fig.append(f'<path d="M{x_at(first):.2f},{top} v134" stroke="{alert}" stroke-dasharray="4 4"/>')
    for hour in range(0, 25, 3):
        fig.append(label(x_at(hour * 3600), 522, f"{hour} h", 14, muted, align="middle"))
    fig.extend([label(892, 334, f"Premier écart observé à {int(first // 3600)} h {int(first % 3600 // 60):02}",
                      16, alert, 600, "end"),
                label(32, 549, f"{len(t)} fins de pas acceptés · Les courbes relient les observations successives.", 14, muted),
                '</g></svg>'])
    return "\n".join(fig) + "\n"


if __name__ == "__main__":
    print(draw(json.loads((HERE / "pas-journee.json").read_text())), end="")
