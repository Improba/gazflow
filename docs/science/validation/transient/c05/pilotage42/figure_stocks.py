"""Generate the comparison from both sets of published inventories."""
from fractions import Fraction

from stocks import HERE, LIMIT, inventory, ledger, read


def chart():
    day = read(HERE / "journee.json")
    new = read(HERE / "stocks.json")["stocks_kg"]
    old = inventory(day)
    threshold = int(LIMIT * 10**9)
    rows = day["steps"]
    elements = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 960 465" role="img" aria-labelledby="titre description">',
        '<title id="titre">Contrôle du stock sur 4 197 nœuds</title>',
        '<desc id="description">Valeur absolue du bilan recalculé aux 325 fins de pas, en microgrammes.</desc>',
        '<rect width="960" height="465" rx="14" fill="#f7fafc"/>',
        '<g font-family="DejaVu Sans, sans-serif" fill="#142e49">',
        '<text x="40" y="40" font-weight="bold" font-size="24">Bilan de masse recalculé à partir des stocks publiés</text>',
        '<text x="40" y="71" font-size="17">4 197 nœuds · 325 fins de pas · défaut cumulé en valeur absolue (µg)</text>',
    ]
    for tick in range(0, 201, 50):
        y = 365 - tick
        elements += [
            f'<path d="M92 {y}H920" stroke="#cfdae2"/>',
            f'<text x="80" y="{y+5}" font-size="15" text-anchor="end">{tick}</text>',
        ]
    for h in range(0, 25, 4):
        x = 92 + h * 828 // 24
        elements.append(f'<text x="{x}" y="391" text-anchor="middle" font-size="15">{h} h</text>')
    elements += [
        f'<path d="M92 {365-threshold}H920" stroke="#384d61" stroke-width="2" stroke-dasharray="6 4"/>',
        f'<text x="40" y="439" font-size="16">Seuil de comparaison de {threshold} µg. Chaque point reprend le cumul depuis le début de la journée.</text>',
    ]
    for values, color, label, left in [(old, "#ad4628", "Avant", 58), (new, "#006f70", "Après", 522)]:
        summary = ledger(day, values)
        count = summary["above_limit"]
        peak = summary["max_abs_kg"] * 1e9
        legend = f'{label} · {count} au-dessus du seuil · pic {peak:.1f} µg'.replace(".", ",")
        elements.append(f'<text x="{left}" y="110" font-size="17" font-weight="bold" fill="{color}">{legend}</text>')
        elements.append(f'<g fill="{color}">')
        for step, value in zip(rows, values[1:], strict=True):
            net = Fraction(step["net_boundary_kg"])
            error = abs(Fraction(value) - Fraction(values[0]) - net)
            x = 92 + 828 * step["t_s"] / 86400
            y = 365 - float(error) * 1e9
            elements.append(f'<circle cx="{x:.2f}" cy="{y:.2f}" r="2.1"/>')
        elements.append('</g>')
    return "\n".join([*elements, "</g>", "</svg>", ""])


if __name__ == "__main__":
    print(chart(), end="")
