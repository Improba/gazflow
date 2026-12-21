# Une autre pression de référence suffit-elle à tenir les bornes du 135 ?

[Étape suivante, rétablir le stock à 24 h puis sur sept jours](stock/README.md)

Sur **GasLib-135**, les quatre rampes à 53 bar absolus sur `source_1`
atteignent 24 h sans dépassement de pression nodale observé aux fins de pas.
La plus petite marge reste voisine de **0,248 bar**. La pointe de 10 %
consomme toutefois **2 619 tonnes de stock**. Cette journée ne démontre
ni un service répétable à stock constant, ni un optimum, ni un réglage
transposable à un réseau exploité.

[Étude initiale à 60 bar](cli.md) · [Données des huit variantes](consigne.json) · [Recalcul et contrôle indépendant aux nœuds](consigne.py)

## Hypothèses et contrôle

L’essai est exploratoire. La [première campagne](README.md) conserve ses
résultats. Sur la CLI, la pression de 60 bar abs choisie comme référence
conduit à environ 85,30 bar abs à `source_3` dès l’état initial, au-dessus
des 81,01325 bar abs du réseau. On essaie ensuite 52 puis 53 bar abs à
`source_1`, à l’initialisation et sur les trois points du profil. Les 104
débits prescrits, les rampes, les 29 stations en dérivation forcée, les
arrêts horaires, la table GERG, les 3 533 cellules et le contrôle adaptatif
à 1 800/15 s sont conservés. Le débit à la source de pression est libre.
Chaque variante démarre sur son propre état stationnaire. Les stocks
initiaux changent donc avec la consigne.

La sortie détaillée conserve chaque fin de pas. Pour chaque nœud autre que
`source_1`, le lecteur somme les débits amont des ouvrages sortants et
soustrait les débits aval des ouvrages entrants. Il compare le débit
résultant aux profils linéaires, ou à zéro aux nœuds internes. L’écart
maximal observé reste sous 8 × 10⁻¹⁴ kg/s sur les huit trajectoires,
y compris la portion calculée du cas interrompu. Il recalcule aussi les
deux marges de chaque nœud et retrouve le minimum du moteur à 10⁻⁶ Pa près.
Il s’agit d’un contrôle indépendant des sorties du même solveur.

| Pression de référence (bar abs) | Hausse | Dernier instant | Pas acceptés | Pire marge nodale (bar) | Variation de stock au dernier instant (t) |
|---:|---:|---:|---:|---:|---:|
| 52 | 0,01 % | 24 h | 131 | +0,8680 | −2,615 |
| 52 | 1 % | 24 h | 131 | +0,8680 | −261,614 |
| 52 | 5 % | 24 h | 137 | +0,8680 | −1 311,173 |
| 52 | 10 % | **12 h, arrêt** | 72 | +0,8680 | −1 516,480 |
| 53 | 0,01 % | 24 h | 48 | +0,2484 | −2,604 |
| 53 | 1 % | 24 h | 60 | +0,2485 | −260,520 |
| 53 | 5 % | 24 h | 67 | +0,2485 | −1 305,766 |
| 53 | 10 % | 24 h | 95 | +0,2484 | −2 619,046 |

À 52 bar et 10 %, le solveur refuse le redémarrage après midi. L’erreur
locale normalisée atteint 9,825 pour un seuil de 1 au minimum demandé de
15 s. Le refus reste visible. Une marge positive sur les 72 pas précédents
ne renseigne pas sur les 12 h restantes. La variation de stock ne doit pas
être confondue avec le résidu de conservation de masse, qui rapporte
l’écart après comptabilisation des échanges.

La vérification ne traite pas la capacité des stations actives, les limites
de tous les ouvrages, les extrema continus, la reconstitution du stock le
lendemain ni la validité physique des hypothèses sur le terrain.

## Reproduire les variantes

Depuis le conteneur du [protocole CLI](cli.md#reproduire-sur-une-installation-locale),
placer le document réseau `net135.json` dans le répertoire `out` de la série.
Le programme garde les sorties et accepte un arrêt déclaré par le moteur.
Pour relire les calculs existants, omettre le dernier argument.

```sh
python3 -B "$support/consigne.py" "$out" target/release/gazflow-back > "$out/consigne.json"
```

## Contrôle temporel à 53 bar et 10 %

La CLI optimisée enregistre tous les pas. Après une chauffe, les trois
exécutions prennent 9,685 s, 10,188 s et 11,392 s, soit **10,188 s en
médiane**. Les réponses coïncident hors identifiant. Le seuil de 10 s
est dépassé deux fois sur trois. Les délais de ces variantes ne permettent
pas d’attribuer un gain au changement de pression. Le poste est partagé
et la grille adaptative change.

[Relevé et empreintes](raffinement53.json) · [Programme de vérification](raffiner53.py)

| Calcul à comparer au pas fixe de 75 s | Pas acceptés | Pression (Pa) | Débit amont (kg/s) | Débit aval (kg/s) | Stock (kg) | Écart des minima de stock (kg) |
|---|---:|---:|---:|---:|---:|---:|
| Fixe 150 s | 576 | 0,3435 | 0,00004555 | 0,00004555 | 0,1813 | +2,06 |
| Adaptatif 1 800/15 s | 95 | 1,7604 | 0,00006555 | 0,00006591 | 4,5210 | +104,53 |

Les erreurs absolues maximales aux 24 heures communes respectent les
critères B13. Les trois bilans signés restent sous 0,012 g en valeur
absolue. Le minimum de marge de pression reste supérieur à 24 844 Pa
sur les trois grilles. La dernière colonne compare séparément les minima
aux dates propres à chaque calcul, y compris les 1 152 pas de la référence.
L’écart de 104,53 kg appelle donc un contrôle au voisinage du creux.

Le [sélecteur de date](../minima.md) appliqué au résultat local complet
propose 78 846 s. On ajoute cet instant à `output_times_s` sans modifier
les profils. Le [rejeu ciblé](creux53.json) donne son minimum à cet
instant contre 78 825 s à 75 s fixes. L’écart passe de +104,53 kg à
**−1,59 kg**, pour 9,885 s supplémentaires lors de cet essai. Les 95
fins de pas du rejeu gardent une marge de pression positive. Ce contrôle
est un second calcul, à compter séparément dans le délai d’une étude.

Après la création des variantes, lancer le [programme de contrôle ciblé](creux53.py)
après celui du raffinement. Le premier appel enregistre les trajectoires,
le deuxième les compare. Les fichiers d’entrée doivent rester inchangés.

```sh
python3 -B "$support/raffiner53.py" "$out" target/release/gazflow-back
python3 -B "$support/raffiner53.py" "$out" > "$out/raffinement53.json"
python3 -B "$support/creux53.py" "$out" target/release/gazflow-back > "$out/creux53.json"
```
