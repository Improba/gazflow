"""Pressions aux lèvres à partir des 40 sorties régulières du calcul à N = 512."""
from pathlib import Path
import json

report = json.loads(Path(__file__).with_name("resultats.json").read_text())
print("""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 920 348" role="img">
<title>Pressions aux deux lèvres de la rupture simulée à 512 cellules par L</title>
<desc>Sur les quatre dernières dizaines de millisecondes la pression est plus basse
sur la lèvre du tube droit sans frottement, plus haute avec frottement.</desc>
<rect width="920" height="348" fill="#ffffff"/>
<g fill="#163341" font-family="sans-serif" font-size="14">
<text x="20" y="24">Pression absolue (MPa)</text>""")
for j, (label, data) in enumerate([("Sans frottement", report), ("Darcy 0,010", report["darcy"])]):
    start = 56 + j*455
    print(f'<text x="{start+188}" y="54" text-anchor="middle" font-weight="bold">{label}</text>')
    for p in (4, 6, 8, 10, 12, 14):
        y = 266 - (p-4)*18
        tick = f"{p/10:.1f}".replace(".", ",")
        print(f'<path d="M{start} {y}h385" stroke="#cddbe0"/>')
        print(f'<text x="{start-8}" y="{y+5}" text-anchor="end">{tick}</text>')
    for ms in (0, 100, 200, 300, 400):
        print(f'<text x="{start+.85*ms}" y="286" text-anchor="middle">{ms}</text>')
    print(f'<text x="{start+384}" y="286" text-anchor="end">ms</text>')
    for side, (name, colour, dash) in enumerate([("G · tube droit", "#005e82", "none"),
                                                 ("D · deux branches", "#ae4012", "7 4")]):
        points = " ".join(f"{start+.85*r['ms']:.2f},{338-.00018*r['lips_pa'][side]:.2f}"
                          for r in data["trajectory_512"])
        style = f'stroke="{colour}" stroke-dasharray="{dash}" stroke-width="2.8" fill="none"'
        print(f'<polyline points="{points}" {style}/>')
        if not j:
            x = 245 + side*220
            print(f'<path d="M{x} 321h42" {style}/>')
            print(f'<text x="{x+50}" y="326">{name}</text>')
print("</g></svg>")
