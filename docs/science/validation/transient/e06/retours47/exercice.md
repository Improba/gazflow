# Exercice corrigé · Quand peut-on interpréter un écho de pression ?

Une impulsion de compression se propage dans un raccord à quatre branches
sur un banc d’air. Le capteur 1 est du côté de la source. Les trois autres
sont sur les sorties. La branche 4 est la plus courte. Les sorties sont
toutes ouvertes ou toutes fermées. On connaît le montage et l’instant de
départ, mais on ignore la condition aux extrémités.

Pour chaque ligne, choisir **ouvertes**, **fermées** ou **indéterminé**.
Les valeurs sont des variations de pression simulées en Pa par rapport à
l’état initial. Une case vide indique une mesure indisponible. Les lignes
sont des observations séparées, pas les étapes d’une même manœuvre.

| Cas | Temps (ms) | Capteur 1 | Capteur 2 | Capteur 3 | Capteur 4 |
|---|---:|---:|---:|---:|---:|
| A | 12,50 | −2 398 | 3 138 | 3 164 | 3 193 |
| B | 14,50 | −354 | 873 | 774 | |
| C | 14,50 | −354 | 873 | 774 | −2 294 |
| D | 14,50 | −354 | 873 | 774 | 3 650 |
| E | 17,00 | 1 401 | 1 619 | 1 636 | |
| F | 17,00 | −1 352 | −1 082 | −1 117 | |

<details>
<summary>Afficher le corrigé et le calcul des délais</summary>

**A et B sont indéterminés.** Le premier écho qui distingue les deux
montages atteint le capteur 4 après un trajet de
3,10 + 2 × 0,845 − 0,43 = 4,36 m. À 337,37 m/s, il faut 12,92 ms.
À 12,50 ms les quatre traces sont donc identiques entre montages.
À 14,50 ms seul le capteur 4 permet de trancher. Son absence dans B
rend les deux montages compatibles avec les données.

**C correspond aux sorties ouvertes et D aux sorties fermées.**
La pression réfléchie change de signe à l’extrémité ouverte. Sur ce banc
et à cet instant, la variation est négative au capteur 4 dans C et positive
dans D. Les trois autres capteurs donnent encore les mêmes valeurs.

**E correspond aux sorties fermées et F aux sorties ouvertes.**
L’écho retraverse la jonction puis parcourt 0,48 m vers les capteurs
1 et 3, ou 0,52 m vers le capteur 2. Il leur parvient entre 15,62 et
15,74 ms. À 17 ms les trois capteurs disponibles distinguent les montages.

</details>

## Reproduire les valeurs

Depuis ce dossier, avec Python 3.10 ou plus récent, lancer le code suivant.
Le calcul emploie la correction de diffusion et un diamètre supposé de 10 mm.
Les figures 6 et 7 correspondent aux deux montages de la [comparaison aux
mesures](README.md#écho-du-bras-court).

```sh
python3 -B - <<'PYTHON'
from trajets import diffusion, echelons, pression, tube

for figure in (6, 7):
    traces = [echelons(signal, beta=diffusion(0.010)) for signal in tube(figure)]
    for t in (12.5, 14.5, 17.0):
        print(figure, t, [round(pression(trace, t)) for trace in traces])
PYTHON
```

Le [calcul acoustique](trajets.py) permet d’expliquer la propagation du signal.
Sur le banc publié, l’écho calculé au capteur 4 arrive trop tard et son
amplitude est trop faible avec le diamètre retenu. Le signe à une date
donnée dépend du montage. Cet exercice ne qualifie ni une méthode de
détection des fuites ni une [rupture sur un réseau de transport](../README.md).
