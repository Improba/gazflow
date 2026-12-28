"""Comparer les observations à leur date réelle, sans rééchantillonnage."""
from bilan import BASE, HERE, compare, read


def draw():
    control = read(HERE / "journee.json")
    policy = read(HERE / "commandes.json")
    if not compare(control, policy)["completed"]:
        raise ValueError("Journée incomplète")
    ref = read(BASE / "pas-journee.json")
    mass = control["initial_mass_kg"]
    ink, gray = "#142f48", "#506374"
    base, pilot = "#90441d", "#006e67"
    lines = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 920 578" role="img" aria-labelledby="titre description">',
        '<title id="titre">GasLib-4197, monitoring linepack and pressure</title>',
        '<desc id="description">The curves connect step ends for the reference and controlled runs. '
        'Node violations are counted against the modified limits of this study.</desc>',
        '<rect width="920" height="578" fill="#f8fafc" rx="14"/>',
        '<g font-family="system-ui, sans-serif">',
    ]

    def text(x, y, caption, size=15, color=ink, weight=400, align="start"):
        lines.append(f'<text x="{x}" y="{y}" text-anchor="{align}" font-size="{size}" '
                     f'font-weight="{weight}" fill="{color}">{caption}</text>')

    def at(t):
        return 84 + 792 * t / 86400

    text(32, 41, "GasLib-4197 · Two control strategies for the same day", 24, weight=700)
    text(32, 70, "38 pressure ceilings and one minimum flow changed at the outset", 16, gray)
    for x, hue, caption in [(34, base, "Reference"), (210, pilot, "Controlled")]:
        lines.append(f'<path d="M{x},99 h34" stroke="{hue}" stroke-width="3"/>')
        text(x + 45, 104, caption, 16, hue, 700)
    for top, lo, hi, title, ordinate in [
        (162, -600, 600, "Change in linepack from initial value (t)",
         lambda s: (s["linepack_kg"] - mass) / 1000),
        (368, 0, 20, "Nodes outside study pressure limits",
         lambda s: s["low_nodes"] + s["high_nodes"]),
    ]:
        text(32, top - 20, title, 17, weight=700)
        for h in range(0, 25, 3):
            x = at(h * 3600)
            lines.append(f'<path d="M{x},{top} v132" stroke="#d7e1e9"/>')
        for i in range(5):
            y, val = top + i * 33, hi - i * (hi - lo) // 4
            stroke = "#899baa" if val == 0 else "#d7e1e9"
            lines.append(f'<path d="M84,{y} H876" stroke="{stroke}"/>')
            text(72, y + 5, val, 14, gray, align="end")
        for steps, hue in [(ref, base), (control["steps"], pilot)]:
            data = [(0., 0.)] + [(s["t_s"], ordinate(s)) for s in steps]
            if any(not lo <= v <= hi for _, v in data):
                raise ValueError("Échelle à adapter")
            points = " ".join(f"{at(t):.2f},{top + 132 * (hi-v)/(hi-lo):.2f}" for t, v in data)
            lines.append(f'<polyline points="{points}" stroke="{hue}" stroke-width="2.6" fill="none"/>')
    for hour in range(0, 25, 3):
        text(at(hour * 3600), 528, f"{hour} h", 14, gray, align="middle")
    text(32, 558, "Lines connect step ends. The report details violations of the published limits.", 14, gray)
    lines.append('</g></svg>')
    return "\n".join(lines)


if __name__ == "__main__":
    print(draw())
