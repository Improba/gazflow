"""Tracé du scénario méthane publié à partir des 121 dates du calcul."""
import json
from pathlib import Path
import sys

from simuler import HERE, load, require


def chart(report):
    require(report["scenario"] == load(HERE/"methane.json"), "Scénario différent")
    pairs = list(zip(report["left"]["frames"],report["right"]["frames"],strict=True))
    require(len(pairs)==121 and all(g["time_s"] == d["time_s"] for g,d in pairs), "Horloge")
    time = [1000*g["time_s"] for g,d in pairs]
    rate = [d["outlet_kg_s"]-g["outlet_kg_s"] for g,d in pairs]
    mass = [1000*(d["released_kg"]-g["released_kg"]) for g,d in pairs]
    parts = ['<svg xmlns="http://www.w3.org/2000/svg" width="900" height="534" viewBox="0 0 900 534">',
             '<title>Écarts de débit et de masse émise entre les deux lèvres</title>',
             '<rect width="900" height="534" fill="white"/>',
             '<g font-family="sans-serif" font-size="15" fill="#17283c">']
    def label(x,y,s,extra=""):
        parts.append(f'<text x="{x}" y="{y}" {extra}>{s}</text>')
    def line(x1,y1,x2,y2,stroke):
        parts.append(f'<path d="M{x1:.2f} {y1:.2f}L{x2:.2f} {y2:.2f}" stroke="{stroke}"/>')
    def axis(t):
        return 81+744*t/time[-1]
    label(32,34,"Le débit du côté ramifié passe sous celui du tube simple", 'font-size="23" font-weight="bold"')
    label(32,61,"Méthane à 51,3 bar • acier • mêmes stocks initiaux • côté ramifié D moins tube simple G")
    for t in range(0,301,50):
        x = axis(t)
        line(x,120,x,256,"#e2e8ed")
        line(x,334,x,470,"#e2e8ed")
        label(x,494,t,'text-anchor="middle"')
    for values, top, caption, ticks, color in [
        (rate,120,"Différence de débit instantané (kg/s)",(-.3,0,.3,.6),"#1263ad"),
        (mass,334,"Différence de masse cumulée (g)",(-10,0,20,40,60),"#037560")]:
        def y(v):
            return top+136*(ticks[-1]-v)/(ticks[-1]-ticks[0])
        require(min(values)>=ticks[0] and max(values)<=ticks[-1], "Échelle du tracé")
        label(32,top-18,caption,'font-weight="bold"')
        for v in ticks:
            line(81,y(v),825,y(v),"#a3afbf" if v==0 else "#e2e8ed")
            label(69,y(v)+5,str(v).replace(".",","),'text-anchor="end"')
        points = " ".join(f"{axis(t):.2f},{y(v):.2f}" for t,v in zip(time,values))
        parts.append(f'<polyline points="{points}" stroke="{color}" stroke-width="3" fill="none"/>')
        label(832,y(values[-1])+5,f"{values[-1]:.3g}".replace(".",","),f'fill="{color}"')
    label(452,521,"Temps depuis la coupure (ms)",'text-anchor="middle"')
    return "\n".join(parts+["</g></svg>"])


if __name__ == "__main__":
    print(chart(json.loads(Path(sys.argv[1]).read_bytes())))
