# R12 · Débit masqué sur une nouvelle trajectoire horodatée

**Le témoin synthétique passe le plafond de 0,5 kg/s.** L’erreur maximale
est de **0,1294 kg/s** sur 144 intervalles. Avec deux mesures retardées et
une mesure absente, l’estimateur conserve cette précision sur les 140
intervalles où le débit est identifiable. Il signale les quatre refus
attendus, dont un en pointe, et reprend sans modifier les résultats déjà
publiés. [Protocole avant tirage](protocole.md) · [Résultats scellés](resultats.json)

| Rejeu de la même trajectoire | Débits publiés | MAE (kg/s) | Maximum (kg/s) | Couverture sur débits publiés | Pointes publiées |
| --- | ---: | ---: | ---: | ---: | ---: |
| Réception dans les délais | 144/144 | 0,04328 | 0,12939 | 144/144 | 15/15 |
| Retards et lacune | 140/144 | 0,04340 | 0,12939 | 140/140 | 14/15 |

Le calcul utilise les deux pressions et températures et le débit à
l’entrée. La grandeur estimée est le débit moyen sur la dernière minute.
La variation de stock représente jusqu’à 4,836 kg/s sur la trajectoire.
L’estimation sans variation de stock donne une MAE de 1,585 kg/s en
nominal. Sur 143 dates communes, la MAE vaut 0,04321 kg/s pour l’estimation
et 0,25267 kg/s pour le maintien du débit estimé au cycle précédent. La
demi-largeur maximale des intervalles est de 0,266 kg/s. Le seuil et
l’ordre de traitement des horloges ont été fixés avant le calcul.

Le [transfert H₂-SimNet](../README.md) reste en échec, avec une erreur
maximale de **1,173 kg/s**. Cette série ne fournit pas les mesures de
température active ni une mesure directe du stock nécessaire au nouveau
calcul. Le membre perturbé `down/constant_segment/startdelayC1` des
archives H₂-SimNet V2 ne comporte pas de colonne d’heure dans les
versions propre et bruitée. Le contrôle a lu leurs en-têtes seulement.
Un numéro de ligne ne donne ni l’heure de la mesure ni celle de sa
réception. La documentation ne lie pas non plus ce membre à un journal
d’exécution du scénario. [Données publiques](https://zenodo.org/records/17871393) · [Audit de provenance](../../h2-simnet-d02/physique/provenance/README.md)

## Reproduction

Depuis ce dossier, avec Python 3.11+ et sa bibliothèque standard, utiliser
un répertoire de passage encore inexistant. Le lecteur de prédiction
reçoit le flux autorisé sur son entrée standard. Les deux fichiers
`*.predictions.jsonl` sont scellés avant la notation.

```sh
sha256sum -c avant-tirage.sha256
python3 -B -m unittest -v
r12_workspace=$(mktemp -d)
r12_passage="$r12_workspace/passage"
r12_seed=9925754796733021179
python3 -B trajectoire.py prepare "$r12_passage" --seed "$r12_seed"
python3 -B -I estimer.py < "$r12_passage/nominal.jsonl" > "$r12_passage/nominal.predictions.jsonl"
python3 -B -I estimer.py < "$r12_passage/retards.jsonl" > "$r12_passage/retards.predictions.jsonl"
r12_seal=$(python3 -B trajectoire.py commit "$r12_passage")
cmp scelle.json "$r12_passage/scelle.json"
python3 -B trajectoire.py score "$r12_passage" --seed "$r12_seed" --seal "$r12_seal" > "$r12_workspace/resultats.json"
cmp resultats.json "$r12_workspace/resultats.json"
```
