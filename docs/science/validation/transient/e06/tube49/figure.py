"""Comparer les erreurs par capteur après le retour théorique idéal."""
import argparse
import json
from pathlib import Path
from statistics import mean

HERE = Path(__file__).resolve().parent
COLORS = ("#304894", "#b65110", "#00715f")


def rows():
    ref = json.loads((HERE / "mesures/resultats.json").read_bytes())["0"]["by_sensor"]
    tests = json.loads((HERE / "paroi/resultats.json").read_bytes())["cases"]
    models = [next(c for c in tests if (c["model"], c["cells"], c["layers"]) == key)
              for key in [("rugueux", 2048, 0), ("acier", 2048, 32)]]
    for name in sorted(ref):
        ideal = ref[name]["after"]
        results = [c["by_sensor"][name]["after"] for c in models]
        if not all(r["count"] == ideal["count"] > 0 for r in results):
            raise ValueError(name)
        yield name, ideal["count"], (ideal["reflected_mae_bar"], *(r["mae_bar"] for r in results))


def render():
    data = list(rows())
    if len(data) != 16 or sum(n for _, n, _ in data) != 189:
        raise ValueError("Grille non conforme")
    svg = ['<svg xmlns="http://www.w3.org/2000/svg" width="1000" height="732" viewBox="0 0 1000 732" role="img">',
           '<title>Erreur absolue moyenne de baisse de pression après le retour idéal au capteur</title>',
           '<desc>Essai 11. Le modèle avec paroi en acier améliore la moyenne du modèle idéal sur 15 capteurs sur 16.</desc>',
           '<rect width="1000" height="732" rx="14" fill="#f7fafc"/>',
           '<g font-family="Arial, sans-serif" font-size="16" fill="#182c40">']

    def label(x, y, value, extra=""):
        svg.append(f'<text x="{x}" y="{y}" {extra}>{value}</text>')

    label(26, 36, "Après le retour de l’onde, où les erreurs restent-elles élevées ?",
          'font-weight="bold" font-size="23"')
    label(26, 64, "Erreur absolue moyenne sur la baisse de pression (bar) · SINTEF, essai 11 · 189 observations")
    label(26, 107, "Capteur")
    label(106, 107, "Points")
    for tick in range(0, 15, 2):
        x = 181 + 33 * tick
        label(x, 107, tick, 'text-anchor="middle"')
        svg.append(f'<path d="M{x} 119v497" stroke="#c7d4df"/>')
    for j, caption in enumerate(("Idéal", "Frottement", "+ Acier")):
        label(722 + 122*j, 107, caption, f'text-anchor="end" fill="{COLORS[j]}" font-weight="bold"')

    def values(y, numbers):
        for j, v in enumerate(numbers):
            if not 0 <= v <= 14:
                raise ValueError("Échelle à adapter")
            label(722 + 122*j, y, f"{v:.2f}".replace(".", ","),
                  f'text-anchor="end" font-weight="bold" fill="{COLORS[j]}"')

    for i, (name, count, numbers) in enumerate(data):
        y = 140 + i * 31
        if numbers[-1] > numbers[0]:
            svg.append(f'<rect x="17" y="{y-21}" width="968" height="29" fill="#ffefc2"/>')
        label(26, y, name)
        label(147, y, count, 'text-anchor="end"')
        svg.append(f'<path d="M181 {y-5}h462" stroke="#d3dfe9"/>')
        for j, v in enumerate(numbers):
            svg.append(f'<circle cx="{181+33*v:.2f}" cy="{y-11+j*6}" r="4.3" fill="{COLORS[j]}"/>')
        values(y, numbers)
    svg.append('<path d="M20 623H980" stroke="#8da7b7"/>')
    label(26, 650, "Moyenne à poids égal par capteur", 'font-weight="bold"')
    values(650, [mean(series) for series in zip(*(row[2] for row in data))])
    label(26, 683, "Frottement et + Acier utilisent l’azote réel. Seul + Acier inclut l’échange de chaleur.")
    label(26, 708, "À PT206, le modèle idéal reste le plus proche sur les deux points disponibles.")
    svg.extend(["</g>", "</svg>"])
    return "\n".join(svg) + "\n"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    path = HERE / "capteurs.svg"
    if parser.parse_args().check:
        if path.read_text(encoding="utf-8") != render():
            raise SystemExit("Figure des pressions à régénérer")
    else:
        path.write_text(render(), encoding="utf-8")
