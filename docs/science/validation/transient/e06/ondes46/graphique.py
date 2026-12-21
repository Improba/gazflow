"""Diagramme de comparaison des rapports, SVG autonome sur stdout."""

import json
from pathlib import Path

ICI = Path(__file__).resolve().parent
ENCRE, GRIS = "#112c42", "#4b6477"
VERT, OCRE, BLEU = "#00665a", "#b7470b", "#4355ac"


def texte(x, y, contenu, taille=16, gras=400, couleur=ENCRE, ancre="start"):
    print(f'<text x="{x}" y="{y}" text-anchor="{ancre}" '
          f'font-size="{taille}" font-weight="{gras}" fill="{couleur}">{contenu}</text>')


def marque(x, y, serie):
    if serie == 0:
        print(f'<circle cx="{x}" cy="{y}" r="6" fill="{VERT}"/>')
    elif serie == 1:
        print(f'<path d="M{x} {y-7}l7 13h-14Z" fill="{OCRE}"/>')
    else:
        print(f'<rect x="{x-5}" y="{y-5}" width="10" height="10" '
              f'fill="white" stroke="{BLEU}" stroke-width="3"/>')


def abscisse(rapport):
    return round(132 + (rapport * 100 - 35) * 7.5)


def figure():
    voies = json.loads((ICI / "resultats.json").read_text())["voies"]
    moteur = json.loads((ICI.parent / "ondes45/moteur/visqueux.json").read_text())
    darcy = {(v["m"], v["fond"]): v["rapport"] for v in moteur if v["N"] == 32}
    print('<svg xmlns="http://www.w3.org/2000/svg" width="1040" height="602" '
          'viewBox="0 0 1040 602" role="img" aria-labelledby="titre info">')
    print('<title id="titre">Amplitude conservée après deux périodes</title>')
    print('<desc id="info">Sur les quatre voies, les rapports thermovisqueux sont '
          'dans les plages de lecture et les rapports du moteur avec Darcy sont au-dessus. '
          'Deux extrema en bord de fenêtre affectent la dernière voie.</desc>')
    print('<rect width="1040" height="602" fill="white"/><g font-family="DejaVu Sans, sans-serif">')
    texte(32, 44, "Amplitude conservée après deux périodes", 28, 700)
    texte(32, 76, "Troisième excursion crête-creux divisée par la première, en %  ·  Échelon négatif", 18)
    print('<rect x="32" y="106" width="30" height="19" fill="#d9e3ea"/>')
    texte(72, 121, "Plage de lecture")
    for i, (x, nom) in enumerate(((288, "Viscosité et thermique"), (545, "Viscosité seule"),
                                  (750, "Moteur avec Darcy"))):
        marque(x, 115, i)
        texte(x + 16, 121, nom)
    texte(32, 168, "Voie", 15, 700, GRIS)
    texte(742, 168, "Lue", 15, 700, GRIS, "middle")
    for serie in range(3):
        marque(814 + 80 * serie, 162, serie)
    for pct in range(40, 111, 10):
        x = abscisse(pct / 100)
        texte(x, 168, pct, 15, 400, GRIS, "middle")
        trait = GRIS if pct == 100 else "#d7dfe6"
        print(f'<path d="M{x} 180V503" stroke="{trait}" stroke-dasharray="4 3"/>')
    for j, (a, b) in enumerate(zip(voies["complet"], voies["visqueux"], strict=True)):
        m, fond = a["m"], a["fond"]
        assert (m, fond) == (b["m"], b["fond"])
        y = 220 + 81 * j
        label = "I" * m + f"  P{fond}" + (" *" if a["grilles"][2]["bords"] else "")
        texte(32, y + 6, label, 17, 700)
        bas, centre, haut = a["lecture"]["rapport"]
        print(f'<rect x="{abscisse(bas)}" y="{y-33}" width="{abscisse(haut)-abscisse(bas)}" '
              'height="66" rx="3" fill="#d9e3ea"/>')
        print(f'<path d="M{abscisse(centre)} {y-33}v66" stroke="{GRIS}" stroke-width="2"/>')
        texte(742, y + 6, f"{100 * centre:.1f}".replace(".", ","), 17, 400, GRIS, "middle")
        ratios = a["grilles"][2]["rapport"], b["grilles"][2]["rapport"], darcy[m, fond]
        for i, r in enumerate(ratios):
            marque(abscisse(r), y + 20 * (i - 1), i)
            texte(814 + 80 * i, y + 6, f"{100 * r:.1f}".replace(".", ","),
                  17, 700, (VERT, OCRE, BLEU)[i], "middle")
        print(f'<path d="M32 {y+40}h976" stroke="#d7dfe6"/>')
    texte(32, 536, "* Deux extrema en bord de fenêtre sur II P3. Sur II P2, avancer la sélection d’un cycle fait passer", 16)
    long = next(v for v in voies["complet"] if (v["m"], v["fond"]) == (2, 2))
    debut, fin = long["grilles"][2]["rapport"], long["avance"]["rapport"]
    plage = f"{100 * debut:.1f} à {100 * fin:.1f}".replace(".", ",")
    texte(32, 559, f"le rapport avec les deux pertes de {plage} %. Les bandes illustrent la sensibilité de lecture.", 16)
    texte(32, 585, "Yoshioka et Morikawa (1976), fig. 9  ·  Calculs E06 sur air, hors domaine de rupture.", 15, 400, GRIS)
    print("</g></svg>")


if __name__ == "__main__":
    figure()
