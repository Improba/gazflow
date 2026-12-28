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
        '<title id="titre">Linepack check on 4 197 nodes</title>',
        '<desc id="description">Absolute value of the recomputed balance at 325 step ends, in micrograms.</desc>',
        '<rect width="960" height="465" rx="14" fill="#f7fafc"/>',
        '<g font-family="DejaVu Sans, sans-serif" fill="#142e49">',
        '<text x="40" y="40" font-weight="bold" font-size="24">Mass balance recomputed from published inventories</text>',
        '<text x="40" y="71" font-size="17">4 197 nodes · 325 step ends · absolute cumulative residual (µg)</text>',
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
        f'<text x="40" y="439" font-size="16">Comparison threshold of {threshold} µg. Each point is cumulative from the start of the day.</text>',
    ]
    for values, color, label, left in [(old, "#ad4628", "Before", 58), (new, "#006f70", "After", 522)]:
        summary = ledger(day, values)
        count = summary["above_limit"]
        peak = summary["max_abs_kg"] * 1e9
        legend = f'{label} · {count} above threshold · peak {peak:.1f} µg'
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
