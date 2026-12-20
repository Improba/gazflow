# Effet propre des manomètres sur les débits corrigés

Cette exploration reprend les cibles après leur ouverture. Le
[protocole séparé](conditional.md) et les deux programmes ont été
[figés](conditional.sha256) avant lecture des profils du nouveau calcul.
L’inversion initiale n’a pas été modifiée. Les trois expériences ne
disposent pas de la même information.

| Expérience | Information autorisée | Rôle |
|---|---|---|
| Instantané et fenêtre | Lectures bruitées reçues jusqu’à la date de calcul, sans les six cibles, même à la première date | [Essai D02 protégé](README.md) |
| GazFlow brut | État complet de départ de GasTranSim, parcours exact des frontières jusque dans les rampes | Comparaison conditionnée entre méthodes numériques |
| GazFlow corrigé | Même état complet et même parcours, plus les lectures courantes de débit puis de débit et pression utilisées dans D02 | Effet supplémentaire des mesures, à information initiale identique |

Le coût de produire un état initial complet et le risque d’une erreur de
programme ne sont pas simulés. Le démarrage à l’équilibre reste une autre
expérience. Aucun profil corrigé n’est réinjecté dans la simulation. Une
correction locale ne garantit pas la conservation de tout le champ dans
le temps. Les intervalles proviennent de la covariance linéarisée et ne
décrivent pas les erreurs systématiques communes aux deux simulateurs.

## Reproduction

Conserver le dossier du [premier essai](README.md) et les variables
`D`, `F` et `O`. Reproduire les [quatre calculs](../../transient/yamal/README.md)
pour obtenir `runs.jsonl`. L’arrêt initial dû à l’identifiant 1 partagé
par un nœud et la conduite n’a fourni aucun profil. Le calcul corrigé
nomme la conduite p1 dans GazFlow.

```sh
(cd "$D" && sha256sum --check conditional.sha256)
python3 -B "$D/conditional.py" "$F/observations.jsonl" /results/runs.jsonl > "$F/conditional.jsonl"
sha256sum "$F/conditional.jsonl"
```

Le premier programme ne lit aucune nouvelle valeur de référence. Conserver
l’empreinte des prédictions avant de passer à la notation.

```sh
CHECK=2d21b856ba356f78d0ddeb3a1070db310c003b08b6712b5a24209e6ec3544567
python3 -B "$D/score_conditional.py" "$F" "$O" "$CHECK" > "$F/combined.json"
```

Le code de sortie 1 avec rapport conserve le résultat négatif. SHA-256
du premier rapport complet, qui inclut les deux méthodes protégées et les
trois variantes conditionnées, sur les dates communes et par rampe,
`e96ec0bc422a73b9363f22ca02cc5d756b8ff77cd26738217a32ce2e8efa8052`.

## Résultat de la correction

L’ajout des pressions bat les deux références conditionnées dans cinq des
six comparaisons de débit. Le [critère](conditional.md) exige les six.
Chaque erreur absolue moyenne en kg/s porte sur trois dates, aux indices
15 à 17 pour la montée et 37 à 39 pour la descente. La colonne fenêtre
rappelle le résultat protégé, qui dispose de moins d’information.

| Rampe | Débit | Fenêtre | GazFlow brut | Débits seuls | Débits et pressions |
|---|---|---:|---:|---:|---:|
| Montée | q20 | 0,701 | 0,116 | 0,141 | 0,043 |
| Montée | q60 | 0,666 | 0,195 | 0,197 | 0,102 |
| Montée | q101 | 0,992 | 0,392 | 0,125 | 0,021 |
| Descente | q20 | 1,177 | 0,052 | 0,132 | 0,150 |
| Descente | q60 | 1,332 | 0,126 | 0,154 | 0,071 |
| Descente | q101 | 2,058 | 0,397 | 0,238 | 0,041 |

Sur q20 en descente, les erreurs signées du calcul brut sont +0,051,
+0,012 et −0,094 kg/s. La correction combinée ajoute respectivement
−0,149, −0,152 et −0,119 kg/s. Elle dépasse l’écart à corriger aux deux
premiers instants et aggrave le troisième. Le filtrage a retiré p40.
La première pression encore disponible après l’entrée est p81. Les
mesures de pression contraignent alors une perte de charge intégrée sur
plus de 81 km, avec peu d’information locale sur q20. À l’indice 37,
la seule innovation p81 contribue à hauteur de −0,109 kg/s à la
correction de q20. Pour retrouver ce terme, conserver le modèle et la
matrice des poids de `conditional.update` et ramener à zéro toutes les
autres innovations sans ôter les capteurs. Cette décomposition linéaire
explique la correction au premier instant sans isoler un effet causal du
retrait de p40 sur toute la rampe.

Les six maxima respectent les plafonds sur les 56 dates communes.
Deux couvertures restent sous 90 %, sur p101 et q60.

| Cible | MAE combinée | Maximum absolu | Demi-largeur moyenne | Couverture |
|---|---:|---:|---:|---:|
| p20 (Pa) | 182,06 | 430,91 | 406,33 | 55/56 |
| p60 (Pa) | 148,39 | 491,85 | 417,69 | 56/56 |
| p101 (Pa) | 191,22 | 730,28 | 367,05 | 48/56 |
| q20 (kg/s) | 0,0813 | 0,2366 | 0,2039 | 53/56 |
| q60 (kg/s) | 0,0677 | 0,2143 | 0,1254 | 50/56 |
| q101 (kg/s) | 0,0538 | 0,1762 | 0,1725 | 56/56 |

Le gain observé sur q101 pendant la descente justifie d’étudier une
nouvelle trajectoire avec une initialisation indépendante. Le nombre
de rampes, l’état de départ connu et les défauts de couverture excluent
de valider cette correction sur le seul présent banc.
