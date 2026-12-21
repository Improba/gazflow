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


def refinement_chart(data):
    """Même trajectoire, deux grilles de lecture. Écarts absolus maximaux en g/s."""
    marks = [label(32, 127, "Pas imposés comparés", 17, MUTED),
             label(300, 127, "Écart maximal de débit sur les 170 éléments (g/s)", 17, MUTED)]
    for i, pair in enumerate(("150/75", "75/37.5", "37.5/18.75")):
        y = 172 + 85 * i
        marks.append(label(32, y + 10, pair.replace(".", ",").replace("/", " s et ") + " s", 19, bold=True))
        for j, (grid, color) in enumerate((("3600", BLUE), ("150", AMBER))):
            gap = 1000 * data[grid][pair]["maxima"]["mass_flow_kg_s"]["absolute"]
            if not (0 <= gap <= 1):
                raise ValueError("Écart de débit hors de l’échelle de la figure")
            width = gap * 520
            top = y - 18 + j * 26
            marks.extend((bar(300, top, width, color),
                          label(312 + width, top + 16, f"{gap:.4f}".replace(".", ","), 17, color)))
    for x, color, text in ((32, BLUE, "24 dates, toutes les heures"), (448, AMBER, "576 dates, toutes les 150 s")):
        marks.extend((bar(x, 408, 24, color), label(x + 36, 425, text, 18)))
    marks.append(label(32, 469, "Même échelle depuis zéro. Ces écarts comparent des calculs sur le même maillage.", 17, MUTED))
    return figure("L’heure de lecture change le maximum observé",
                  "GasLib-135  ·  Pointe de 10 % à midi  ·  TR-BDF2 à pas fixe  ·  3 533 cellules", 496, marks)


def stock_chart(data):
    """Minimum de stock entre 21 h et 22 h sur la pointe de 1 %."""
    series = data["inventory_window"]
    y = series["linepack_kg"]
    if (series["factor"] != "1.01" or series["start_s"] != 75600 or series["step_s"] != 75
            or len(y) != 49 or any(type(v) not in (int, float) or not isfinite(v) or v <= 0 for v in y)):
        raise ValueError("Grille ou stock invalide")
    base = y[-1]
    if (y[0] < base or y.index(min(y)) != 31 or round(base - min(y), 2) != 139.64
            or max(y) - base > 350):
        raise ValueError("Le minimum ou la légende de la figure de stock a changé")

    def coord(i):
        return 90 + 674 * i / 48, 300 - (y[i] - base) * .50

    def dot(i, r=4):
        a, b = coord(i)
        return f'<circle cx="{a:.3f}" cy="{b:.3f}" r="{r}" fill="#005e68" />'

    items = ['''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 820 476" role="img" aria-labelledby="titre info">
    <title id="titre">Un creux de stock invisible sur le relevé horaire</title>
    <desc id="info">Sur la référence à 75 secondes et pour la hausse de demande de 1 pour cent, le stock entre 21 et 22 heures atteint un minimum à 21 h 38 min 45 s, 139,64 kg sous le plus bas des deux relevés horaires.</desc>
    <rect width="820" height="476" fill="#f3f6fa" rx="14"/>
    <g fill="#132f44" font-family="system-ui,sans-serif">
    <text x="30" y="39" font-size="24" font-weight="700">Deux relevés horaires peuvent masquer un creux de stock</text>
    <text x="30" y="69" font-size="16">GasLib-135 · pointe de demande de 1 % · 49 valeurs de la même simulation à pas de 75 s</text>
    <text x="30" y="105" font-size="15" font-weight="600">Stock du réseau en kg, par rapport au relevé de 22 h</text>''']
    for v in (300, 200, 100, 0, -100):
        h = 300 - v / 2
        color = '#8ea4b7' if not v else '#c7d6de'
        items.append(f'<path d="M90 {h} H764" stroke="{color}" /><text x="75" y="{h+5}" font-size="15" text-anchor="end">{v}</text>')
    for i, t in [(0, '21 h'), (12, '21 h 15'), (24, '21 h 30'), (36, '21 h 45'), (48, '22 h')]:
        items.append(f'<text x="{coord(i)[0]}" y="411" font-size="15" text-anchor="middle">{t}</text>')
    points = " ".join("%.3f,%.3f" % coord(i) for i in range(len(y)))
    items.append(f'<polyline fill="none" stroke="#006a69" stroke-width="2.5" points="{points}"/>')
    items.extend(dot(i, 5 if i in (0, 48) else 2.5) for i in range(49))
    a, b = coord(31)
    items.append(f'''<path d="M{a:.2f} {b:.2f} V300" stroke="#ae3e08" stroke-width="2" stroke-dasharray="4 3"/>
    <circle cx="{a:.2f}" cy="{b:.2f}" r="5" fill="#ae3e08"/>
    <text x="415" y="228" font-size="19" font-weight="700" fill="#953506">139,64 kg sous le relevé de 22 h</text>
    <text x="415" y="254" font-size="16" fill="#953506">Minimum observé à 21 h 38 min 45 s</text>
    <path d="M{a:.2f} 268 V300" stroke="#ae3e08" stroke-width="1.5" />
    <text x="30" y="449" font-size="14">Le stock à 22 h vaut {base:,.2f} kg. Le creux mesure un effet de la fréquence de lecture.</text>
    </g></svg>'''.replace(f'{base:,.2f}',f'{base:,.2f}'.replace(',',' ').replace('.',',')))
    return "\n".join(items)


def check_figures(folder, figures, write=False):
    for name, svg in figures.items():
        path = folder / name
        if write:
            path.write_text(svg, encoding="utf-8")
        elif path.read_text(encoding="utf-8") != svg:
            raise ValueError(f"Figure à actualiser depuis le rapport vérifié : {name}")


def weekly_chart(cycle, tuning):
    """Deux stratégies sur la même grille adaptative, sous les mêmes bornes."""
    chosen, = [r for r in tuning["attempts"] if r["label"] == "tir-2"]
    days = list(range(1, 8))
    if (not chosen["target_met"] or chosen["ceiling_s"] != 1800
            or any([row["day"] for row in rows] != days for rows in (cycle["days"], chosen["days"]))
            or [r["cumulative_stock_change_kg"] for r in cycle["days"]] != tuning["reference_daily_stock_kg"]):
        raise ValueError("Campagnes hebdomadaires incompatibles")
    same = [(-r["cumulative_stock_change_kg"] / 1000, r["minimum_nodal_pressure"]["margin_pa"]/1e5)
            for r in cycle["days"]]
    adjusted = [(-r["stock_vs_initial_kg"]/1000, r["pressure_margin_pa"]/1e5) for r in chosen["days"]]
    marks = [label(32, 121, "Déficit cumulé de stock (t)", 20, bold=True),
             label(492, 121, "Marge minimale de pression (bar)", 20, bold=True)]
    for j, (top, digits) in enumerate([(1800, 0), (.4, 1)]):
        x0 = 96 + j*465
        for line in range(5):
            y = 154 + 52*line
            value = format(top * (4-line) / 4, f".{digits}f").replace(".", ",")
            marks += [label(x0-10, y+5, value, 15, MUTED, "end"),
                      f'<path d="M{x0} {y}h342" stroke="#435870"/>']
        marks.extend(label(x0+i*57, 387, f"J{i+1}", 15, MUTED, "middle") for i in range(7))
        for values, color in [(same, AMBER), (adjusted, MINT)]:
            points = []
            for i, pair in enumerate(values):
                if not -.001 <= pair[j] <= top:
                    raise ValueError("Échelle du graphique hebdomadaire")
                x = x0+i*57
                y = 362 - 208*pair[j]/top
                points.append(f"{x},{y:.2f}")
                marks.append(f'<circle cx="{x}" cy="{y:.2f}" r="4" fill="{color}"/>')
            marks.append(f'<polyline points="{" ".join(points)}" fill="none" stroke="{color}" stroke-width="3"/>')
    marks += [label(32, 430, "Même injection chaque jour", 18, AMBER, bold=True),
              label(370, 430, "Injections ajustées chaque jour", 18, MINT, bold=True),
              label(32, 468, "Le déficit ajusté reste sous 0,35 tonne. La marge tombe à 0,067 bar le septième jour.", 17)]
    return figure("GasLib-135 · Sept jours sans réinitialisation",
                  "Même demande et 29 stations en dérivation. Pas adaptatif plafonné à 1 800 s.", 495, marks)
