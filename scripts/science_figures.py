"""Graphiques SVG des rapports D14, D02, E06 et du triangle, sans dépendance externe."""

from html import escape
from math import isfinite
from statistics import median

MINT = "#57e0c3"
BLUE = "#8fc6ff"
AMBER = "#ffca76"
MUTED = "#bdcfe2"


def label(x, y, text, size=18, color="#f4f8fc", anchor="start", bold=False):
    return (
        f'<text x="{x}" y="{y}" text-anchor="{anchor}" font-size="{size}" '
        f'font-weight="{700 if bold else 400}" fill="{color}">{escape(text)}</text>'
    )


def bar(x, y, width, color):
    return (
        f'<rect x="{x}" y="{y}" width="{width:.2f}" height="20" '
        f'rx="4" fill="{color}"/>'
    )


def figure(title, subtitle, height, marks):
    return "\n".join([
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 960 {height}" '
        f'width="960" height="{height}" role="img" aria-labelledby="title desc">',
        f'<title id="title">{escape(title)}</title>',
        f'<desc id="desc">{escape(subtitle)}</desc>',
        '<rect width="100%" height="100%" rx="14" fill="#101e2d"/>',
        '<g font-family="DejaVu Sans, sans-serif">',
        label(32, 45, title, 26, bold=True),
        label(32, 79, subtitle, 18, MUTED),
        *marks,
        '</g>', '</svg>', '',
    ])


def coupled_chart(report):
    """Chaque échelle part de zéro. Les lignes portent sur les mêmes dates."""
    rows = report["reports"]
    marks = []
    for key, title, top, digits in [
        ("pressure_pa_abs", "Pression en D (Pa)", 126, 2),
        ("flow_kg_s", "Débit à l’entrée de DC (kg/s)", 302, 5),
    ]:
        instant = rows["snapshot"][key]
        window = rows["window"][key]
        baseline = instant["previous_snapshot_mae"]
        if not (baseline == window["previous_snapshot_mae"] and 0 < baseline < float("inf")
                and instant["common_count"] == window["common_count"] == 282):
            raise ValueError("Comparaison D02 incohérente")
        marks.append(label(32, top, title, 21, bold=True))
        for index, (name, value, color) in enumerate([
            ("Maintien", baseline, AMBER),
            ("Instantané", instant["common_mae"], MINT),
            ("Fenêtre", window["common_mae"], BLUE),
        ]):
            if not 0 <= value <= baseline:
                raise ValueError("Échelle D02 à revoir")
            y = top + 40 + 37 * index
            marks.extend([
                label(32, y, name),
                bar(206, y - 16, 565 * value / baseline, color),
                label(924, y, f"{value:.{digits}f}".replace(".", ","), 19, color, "end", True),
            ])
    return figure(
        "Peut-on retrouver une mesure manquante ?",
        "Erreur absolue moyenne sur 282 instants communs · Réseau simulé à deux boucles",
        451, marks,
    )


def duration_chart(report):
    """Le banc alterne les bras, avec une paire de chauffe de rang zéro."""
    groups = {"base": {}, "candidate": {}}
    for values in report["rows"]:
        row = dict(zip(report["rows_columns"], values, strict=True))
        group = groups[row["arm"]]
        pair = row["pair"]
        seconds = row["simulate_ms"] / 1000
        if pair in group or not isfinite(seconds) or seconds <= 0:
            raise ValueError("Mesure D14 invalide ou dupliquée")
        group[pair] = seconds

    marks = []
    for arm, (name, group) in enumerate(groups.items()):
        if group.keys() != set(range(21)):
            raise ValueError("Il faut une chauffe et vingt paires D14")
        durations = sorted(group[i] for i in range(1, 21))
        # Centile empirique de rang supérieur, ici 19 sur 20.
        for index, value in enumerate((median(durations), durations[18])):
            if value > 12:
                raise ValueError("Revoir l’échelle de 12 secondes du graphique D14")
            y = 131 + 111 * index + 36 * arm
            color = (BLUE, MINT)[arm]
            marks.append(label(150, y + 16, report[name + "_revision"][:7], 17, color))
            marks.append(bar(250, y, 47 * value, color))
            marks.append(label(923, y + 16, f"{value:.3f} s".replace(".", ","), 19,
                               anchor="end", bold=True))

    for tick in range(0, 13, 2):
        x = 250 + 47 * tick
        marks.append(label(x, 336, str(tick), 17, MUTED, "middle"))
        if tick == 2:
            marks.append(f'<path d="M{x} 115 V310" stroke="{AMBER}" '
                         'stroke-width="3" stroke-dasharray="5 5"/>')
            marks.append(label(x, 109, "Cible de 2 s", 16, AMBER, "middle"))
    marks.extend([
        label(32, 165, "Médiane", bold=True),
        label(32, 276, "95ᵉ centile", bold=True),
        label(32, 374, "Durée de simulation en secondes  ·  29 stations en dérivation forcée", 18, MUTED),
    ])
    return figure("GasLib-135   /   Simuler 24 h avec deux versions de GazFlow",
                  "20 paires après chauffe  ·  2 fils de calcul  ·  3 533 cellules  ·  288 pas acceptés",
                  400, marks)


def triangle_chart(deviations):
    fields = {
        "p2_bar_abs": "Pression 2", "p3_bar_abs": "Pression 3",
        "entry_1_sm3_s": "Débit entrant",
        **{f"pipe_{i}_sm3_s": f"Débit conduite {i}" for i in range(1, 4)},
        "linepack_msm3": "Stock total",
    }
    marks = []
    for index, (field, name) in enumerate(fields.items()):
        count = deviations[field]["within_reading"]
        if type(count) is not int or not 0 <= count <= 49:
            raise ValueError(f"Décompte du triangle invalide pour {field}")
        y = 112 + index * 42
        marks.append(label(32, y + 16, name))
        marks.append(bar(238, y, 588, "#304459"))
        marks.append(bar(238, y, 12 * count, MINT))
        marks.append(label(922, y + 16, f"{count} / 49", anchor="end", bold=True))
    marks.append(label(32, 430, "La précision de lecture dépend de la grandeur. Elle ne fixe pas une tolérance métier.",
                       17, MUTED))
    return figure("Triangle   /   Écarts aux courbes publiées de SIMONE",
                  "Instants dans la précision de lecture du tracé  ·  49 comparaisons par série sur 24 h",
                  456, marks)



def vessel_chart(measures, results):
    """Pressions réduites relevées sur deux essais et prévisions aux mêmes dates."""
    marks = []
    for x, name, color in [(32, "●    Mesure", "#ffffff"), (240, "━    Adiabatique", MINT),
                           (510, "┄    Isotherme", AMBER)]:
        marks.append(label(x, 120, name, 19, color, bold=True))
    for key, title, left in [("fast", "Décharge rapide", 82), ("slow", "Décharge lente", 544)]:
        raw = measures[key]
        x0, y0 = raw["origin"]
        ax, ay = raw["across"]
        bx, by = raw["down"]
        det = ax * by - ay * bx
        points = [(5 * ((x-x0)*by - (y-y0)*bx) / det, 1 - ((y-y0)*ax - (x-x0)*ay) / det)
                  for x, y in raw["centers"]]
        if (len(points) != 48 or not all(0 < t <= 5 and 0 < p <= 1 for t, p in points)
                or any(a[0] >= b[0] for a, b in zip(points, points[1:]))):
            raise ValueError("Mesures de décharge invalides")
        marks.append(label(left, 170, title, 21, bold=True))
        for i in range(6):
            y, x = 196 + i * 50, left + i * 74
            marks.append(f'<path d="M {left} {y} h370 M {x} 196 v250" stroke="#324960" fill="none"/>')
            marks.append(label(left - 12, y + 6, f"{1-i/5:.1f}".replace(".", ","), 16, MUTED, "end"))
            marks.append(label(x, 470, str(i), 16, MUTED, "middle"))
        for model, color, dash in [("adiabatic", MINT, ""), ("isothermal", AMBER, ' stroke-dasharray="9 5"')]:
            report = results[key][model]
            values = report["pressures"]
            errors = [value - p for value, (_, p) in zip(values, points, strict=True)]
            if (not all(0 < p <= 1 for p in values) or report["count"] != len(points)
                    or abs(sum(map(abs, errors)) / len(errors) - report["mae"]) > 1e-8
                    or abs(sum(errors) / len(errors) - report["bias"]) > 1e-8
                    or abs(max(map(abs, errors)) - report["max_abs"]) > 1e-8):
                raise ValueError("Chiffres de décharge incohérents")
            path = " ".join(f"{left+74*t:.2f},{446-250*p:.2f}" for (t, _), p in zip(points, values))
            marks.append(f'<polyline points="{left},196 {path}" fill="none" stroke="{color}" stroke-width="3"{dash}/>')
        for t, p in points:
            marks.append(f'<circle cx="{left+74*t:.2f}" cy="{446-250*p:.2f}" r="2.9" fill="#fff" stroke="#101e2d"/>')
        marks.append(label(left + 185, 501, "Temps réduit", 17, MUTED, "middle"))
    marks.append(label(32, 542, "Chaque essai a sa propre échelle de temps. Le point de départ est imposé.", 17, MUTED))
    return figure("La durée de la décharge change le rôle de la paroi",
                  "Pression divisée par sa valeur initiale  ·  48 mesures par cuve  ·  Dutton et Coverdill (1997)",
                  565, marks)


def sonic_chart(rows):
    """Erreurs du bord accepté et des passages, mêmes seuils et maillage."""
    if [r["cells"] for r in rows] != [256, 512, 1024, 2048]:
        raise ValueError("Grilles de détente modifiées")
    series = rows[-1]["modes"]
    marks = []
    for i, (heading, metric) in enumerate([
        ("Erreur maximale à la sortie, depuis le relais de chaque calcul (Pa)",
         lambda r: r["max_accepted_pa"]),
        ("Erreur maximale à la sortie, à partir de 10 ms pour tous (Pa)",
         lambda r: r["max_late_pa"]),
        ("Temps de passage après une baisse de 2 bar, erreur absolue moyenne (µs)",
         lambda r: r["errors"][0]["mae_us"]),
    ]):
        y = 124 + i * 139
        marks.append(label(32, y, heading, 19, bold=True))
        values = [metric(series[k]) for k in ("uniform", "fixed", "growing")]
        if not all(isfinite(x) and x > 0 for x in values):
            raise ValueError("Échelle de pression ou de délai invalide")
        for j, (name, value, color) in enumerate(zip(
            ("Immédiat", "32 traversées", "46 traversées"), values, (BLUE, AMBER, MINT), strict=True
        )):
            at = y + 34 + j * 30
            marks.extend([
                label(32, at, name, 17),
                bar(195, at - 16, 580 * value / max(values), color),
                label(922, at, f"{value:,.2f}".replace(",", " ").replace(".", ","), 18, color, "end", True),
            ])
    return figure(
        "Une meilleure pression initiale suffit-elle ?",
        "Azote simulé sans frottement · 2 048 cellules · Écarts à la solution par similitude",
        533, marks,
    )


def check_figures(folder, figures, write=False):
    for name, svg in figures.items():
        path = folder / name
        if write:
            path.write_text(svg, encoding="utf-8")
        elif path.read_text(encoding="utf-8") != svg:
            raise ValueError(f"Figure à actualiser depuis le rapport vérifié : {name}")
