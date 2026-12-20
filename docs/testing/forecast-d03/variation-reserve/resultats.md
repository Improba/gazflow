# D03 · Résultats de la réserve sur les variations de demande

Le candidat satisfait les **182 critères gelés** sur 15 cas, chacun évalué
avec un délai fixe de 2 h et des délais variables de 2 à 7 h. Les deux
méthodes produisent une prévision sur les 5 040 créneaux réservés. Les
140 rejeux de préfixe donnent exactement les mêmes émissions, intervalles
compris, lorsque les observations trop tardives sont retirées.

Sur les six changements abrupts de niveau, la MAE sur sept jours baisse de
84 % avec le délai fixe et de 79 % avec les délais variables. La MAE aux
pointes baisse respectivement de 84 % et 77 %. Les seuils de pointe sont
calculés à partir des 14 jours déjà observables à l’ouverture de chaque cas.

| Fenêtre des changements abrupts | Créneaux par mode | Persistance à 24 h | Candidat, délai fixe | Candidat, délais variables |
| --- | ---: | ---: | ---: | ---: |
| Sept jours | 1 008 | 0,620 | 0,101 | 0,133 |
| Pointes | 303 | 0,706 | 0,115 | 0,165 |
| Premières 24 h du changement | 144 | 2,421 | 0,335 | 0,447 |

Les erreurs absolues moyennes du tableau sont en kg/s. Sur les 15 cas, la
MAE des sept jours passe de 0,465 kg/s à 0,092 kg/s avec le délai fixe et
à 0,117 kg/s avec les délais variables. Les trois témoins satisfont les
marges fixées pour chaque journée. Les seuils portant sur le retour au
niveau initial et le biais de volume cumulé passent pour chaque cas.

Avec les réceptions variables, le cas R12 comporte une hausse de deux heures.
Pendant la hausse, le candidat présente une MAE de 2,879 kg/s, contre
2,927 kg/s pour la persistance. Sur les 24 h suivant le retour, le candidat
atteint 0,390 kg/s contre 0,335 kg/s. Cette hausse de 0,055 kg/s reste
dans la marge de 0,10 kg/s fixée avant ouverture. Le cas illustre le retard
de correction lorsqu’une perturbation se termine avant sa première mesure.

La couverture observée de l’intervalle nominal à 90 % atteint 86,5 % avec le
délai fixe et 85,9 % avec les délais variables, contre 78,3 % et 78,4 %
pour la persistance. La largeur moyenne du candidat est respectivement
de 0,102 et 0,147 kg/s, contre 0,725 kg/s dans les deux modes. Ces chiffres
décrivent les intervalles sur cette réserve synthétique. Le verdict porte
sur la précision des prévisions ponctuelles et les contrôles de causalité.

## Reproduction depuis la racine du dépôt

Le [protocole gelé](protocole.md), les [scénarios ouverts](reserve.json) et le
[rapport exhaustif](resultats.json) sont distribués ensemble. Le rapport
d’origine a été écrit lors du seul essai. Utiliser un chemin de sortie neuf
pour reproduire le calcul.

```sh
python3 -B docs/testing/forecast-d03/variation-reserve/evaluate.py \
  --candidate scripts/forecast-d03/variation.py \
  --baseline scripts/forecast-d03/forecast.py \
  --output /tmp/gazflow-d03-variation-reserve.json
```

| Fichier | SHA-256 |
| --- | --- |
| `gel.sha256`, communiqué avant l’essai | `6a35d177dec6e54bcb0686f9defcf9c69dc561b0426d6c82246c89d3fa1bf059` |
| `reserve.json` | `d99f5dec3da3de7d1d020c61b356cc85c9febdddd7d03a58d120562e0a317a31` |
| `resultats.json` | `93b10b049be062573a6e80c713bca6877e830c8591b681ba04253ff7dc60a612` |
