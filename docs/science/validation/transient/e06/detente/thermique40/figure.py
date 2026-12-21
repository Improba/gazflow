"""Comparer les seules voies où la baisse de 2 bar a été observée."""
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent


def draw():
    base = json.loads((HERE/'courbes.json').read_text())['results']['2048']['constant']
    finite = json.loads((HERE/'acier.json').read_text())['results'][-1]
    assert (finite['cells'], finite['layers']) == (2048,32)
    pairs = [(sensor, values['arrived']['mae_bar'], finite['curves']['sensors'][sensor]['arrived']['mae_bar'])
             for sensor,values in base['sensors'].items() if 'arrived' in values]
    assert len(pairs)==10
    def fr(x):
        return f'{x:.3f}'.replace('.',',')
    def text(x,y,value,size=16,color='#193747',weight=400,anchor='start'):
        return f'<text x="{x}" y="{y}" font-size="{size}" fill="{color}" font-weight="{weight}" text-anchor="{anchor}">{value}</text>'
    a,b = '#a0441e','#007264'
    fig = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 910 568" role="img" aria-labelledby="titre description">',
           '<title id="titre">Erreur absolue moyenne sur la baisse de pression après arrivée à 2 bar</title>',
           '<desc id="description">La moyenne baisse sur neuf des dix capteurs. Elle augmente légèrement à PT207.</desc>',
           '<rect width="910" height="568" fill="#f8fafb" rx="14"/>','<g font-family="system-ui, sans-serif">',
           text(30,40,'Décompression de l’azote sur le tube du SINTEF',25,weight=700),
           text(30,69,'Erreur absolue moyenne de la baisse de pression après le passage de 2 bar, en bar',17),
           text(30,106,'Capteur',15,weight=700), text(728,106,'Darcy fixe',15,a,700,'end'),
           text(878,106,'Paroi d’acier',15,b,700,'end')]
    for tick in range(6):
        x=126+tick*95
        fig.extend([f'<path d="M{x},122 v350" stroke="#d4dfe3"/>',text(x,108,str(tick/4).replace('.',','),13,anchor='middle')])
    for i,(name,old,new) in enumerate(pairs):
        y=141+34*i
        assert max(old,new) < 1.32
        fig.append(text(30,y+6,name,16,weight=600))
        for value,dy,color,col in [(old,-5,a,728),(new,5,b,878)]:
            fig.extend([f'<rect x="126" y="{y+dy-4}" width="{value*380:.3f}" height="8" fill="{color}"/>',
                        text(col,y+6,fr(value),16,color,600,'end')])
    fig.extend([text(30,501,'PT207 est la seule voie où l’erreur augmente. PT216 ne franchit pas le seuil dans la fenêtre.',16,weight=600),
                text(30,534,'Essai 11 · 2 048 cellules · HEOS · Darcy fixe adiabatique ou frottement variable avec convection',15),
                text(30,554,'Source des pressions mesurées · Munkejord et al., SINTEF, 2020 · doi.org/10.5281/zenodo.3928227',13),
                '</g></svg>'])
    return '\n'.join(fig)+'\n'


if __name__ == '__main__':
    print(draw(),end='')
