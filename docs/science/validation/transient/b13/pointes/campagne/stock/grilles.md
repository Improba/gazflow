# Une journée avec recharge en moins de dix secondes

La [journée de référence](README.md) monte de 10 % à midi et reçoit
une injection supplémentaire à quatre entrées. Le réseau est initialisé
à 53 bar absolus sur `source_1`. Les 29 stations sont en dérivation forcée.
Le [générateur](journee.py) retrouve la requête mesurée à l’octet près
à partir du réseau et de la nomination d’origine. Il utilise la table GERG isotherme et
un maximum de 600 s, avec des arrêts supplémentaires près des changements
de pente. Les pas de ce banc sont définis à l’avance. Le moteur conserve
ses réglages habituels pour les autres études.

## Rejouer sans refaire la recherche

Dans le conteneur de [calcul local](../../../../../../../quickstart.md#calculer-en-ligne-de-commande),
depuis `back/`, avec les fichiers de GasLib-135 installés dans `dat/`,
Python 3.11 ou plus récent et le moteur release construit, exécuter

```sh
d=../docs/science/validation/transient/b13/pointes/campagne/stock
out=$(mktemp -d)
python3 -B "$d/journee.py" dat "$out/etude.json"
target/release/gazflow-back run "$out/etude.json" > "$out/resultat.json"
python3 -B "$d/journee.py" dat "$out/semaine.json" --semaine
target/release/gazflow-back run "$out/semaine.json" > "$out/resultat-semaine.json"
echo "$out"
```

La commande vérifie la révision du réseau. L’empreinte SHA-256 du fichier
d’étude généré est `fef10c34133f299d61bf20a9668f1b0bb22400213e7c25c2e24ba0dbef47d1e8`.
Pour contrôler le résultat, ouvrir le JSON dans **Étude transitoire**.
Sur la journée, vérifier 156 pas acceptés, une variation de stock de −6,314 kg à 24 h
et aucune fin de pas au-delà des limites de pression nodale. Le défaut
massique signé est de +0,00000119 kg. Ce dernier mesure la fermeture du
bilan, indépendamment de la variation physique de stock.

## Coût et erreur de grille à pas uniforme

L’option `--uniforme` restitue le témoin à 600 s sans arrêts supplémentaires.

Les colonnes d’erreur donnent les maxima absolus sur les 24 heures
communes avec le calcul à 75 s, pour 135 pressions, les deux extrémités de
170 ouvrages et le stock. Les seuils de comparaison au pas fin restent
100 Pa, 0,01 kg/s et 10 kg. Le contrôle distinct de raffinement entre
150 et 75 s conserve le quart de ces seuils.

<!-- chiffres:recharge -->
| Pas (s) | Durée CLI (s) | Pression (Pa) | Débit amont (kg/s) | Débit aval (kg/s) | Stock (kg) |
|---:|---:|---:|---:|---:|---:|
| 300 | 12,239 | 3,390 | 0,000619 | 0,000499 | 1,238 |
| 360 | 12,641 | 4,989 | 0,000911 | 0,000736 | 1,822 |
| 450 | 9,534 | 7,944 | 0,001453 | 0,001172 | 2,897 |
| 600 | 6,077 | 14,366 | 0,002629 | 0,002122 | 5,229 |

Sur trois confirmations à 600 s, la médiane CLI vaut **6,178 s**.
<!-- fin:recharge -->

La [série](grilles.json) inclut les quatre essais dans cet ordre, puis les
répétitions du plus grand pas recevable parmi ces quatre, choisi sans
utiliser les durées. Les trois confirmations durent 6,028, 6,277 et 6,178 s.
Les sorties sont identiques hors identifiant de calcul. Chronométrage
de la commande, chargement, intégration et écriture JSON compris, hors
fabrication des entrées, démarrage Docker et vérification. Mesure sur
poste partagé, deux CPU, deux fils, sans affinité, binaire du
[protocole de recharge](README.md#reproduction).

Le mode fixe évite les deux demi-pas du contrôle d’erreur par doublement.
En contrepartie, il faut vérifier le choix du pas à chaque changement de
profil. Cette mesure ne s’étend ni aux commandes rapides ni aux réseaux
à compression active. Le choix du pas n’est pas appliqué par défaut.
Le [contrôle sur sept jours](README.md#sept-jours-sans-réinitialisation)
utilise une autre grille et montre la limite d’une décision sur 24 h.

## Contrôler aussi les intervalles

Le [contrôle supplémentaire](intervalles.json) reprend les seuils horaires
à toutes les fins de pas communes. Les pas de 300, 450 et 600 s divisibles
par 75 s sont directement comparables sans interpolation. Sur la sortie
des ouvrages, le pire écart atteint respectivement 0,01123, 0,01987 et
0,02721 kg/s. **Les trois dépassent 0,01 kg/s.** Les pics se trouvent
au premier pas après le sommet des injections de 18 h. Le pas uniforme
de 600 s manque notamment le débit de sortie de `pipe_98` à 18 h 10.

La [grille locale](pentes.py) conserve les 144 échéances de 600 s. Après
le départ, midi et 18 h, elle ajoute quatre dates à +150, +300, +450
et +900 s. Les profils physiques restent strictement identiques. Les
dates de restitution supplémentaires imposent des arrêts d’intégration.
Supprimer ces sorties change donc le calcul.

| Maxima face à 75 s | 600 s uniformes | Pas resserrés |
|---|---:|---:|
| Fins de pas comparées | 144 | 156 |
| Pression nodale (Pa) | 35,336 | 10,614 |
| Débit amont (kg/s) | 0,023994 | 0,002824 |
| Débit aval (kg/s) | 0,027215 | 0,003527 |
| Stock (kg) | 5,362 | 4,606 |

Les [trois mesures après chauffe](pentes.json) donnent 6,526, 6,478 et
6,376 s. La médiane de **6,478 s** inclut la production du résultat complet.
Les quatre trajectoires coïncident hors identifiant. Le minimum de stock
à 14 h diffère de 1,93 kg du minimum de la grille fine. Ce contrôle
exploratoire a été défini après localisation des écarts. Il ne garantit
pas la précision entre deux pas ni celle d’une autre commande.

## Une semaine continue

Le [programme à sept amplitudes](pilotage/README.md) est appliqué sans
réajustement ni redémarrage du réseau. La requête hebdomadaire sur la
grille locale porte le SHA-256
`880cd5b3dd9bcf5c120d4211012342988e9fe9e4204a3c7efa0ee5d23ea5125c`.

| Rejeu | Durée CLI sur un passage | Pas | Écart de stock au départ à 168 h |
|---|---:|---:|---:|
| [150 s uniformes](semaine.json) | 158,75 s | 4 032 | −347,905 kg |
| [600 s uniformes](semaine.json) | 38,41 s | 1 008 | −341,817 kg |
| [600 s avec arrêts supplémentaires](semaine-pentes.json) | 37,25 s | 1 092 | −342,098 kg |

Face aux 150 s, le pas uniforme de 600 s respecte les seuils aux 168 heures
mais s’écarte de 0,03478 kg/s au plus sur les débits de sortie de ses
1 008 pas. Le resserrement local garde les écarts sous **13 Pa, 0,00245 kg/s
et 6,59 kg** aux 1 092 échéances communes. La référence à 150 s est elle-même
numérique. La semaine fait intervenir les mêmes profils de demande que le
premier essai, avec des injections différentes. Elle ne constitue pas un
échantillon indépendant de configurations. Les durées isolées ne suffisent
pas pour classer les deux grilles les plus rapides.

Le rejeu resserré tient les 99 demandes dans la tolérance de continuité du
banc. Le défaut de masse signé cumulé est de +0,0188 g. La plus petite
marge nodale vaut **0,06745 bar** sous la borne haute de `source_3` le
septième jour à 2 h. Le [tableau dans Chromium](../../../../../../../assets/stock-168h.png)
affiche les sept variations quotidiennes. L’écart cumulé de stock reste dans
la bande de ±2 619 kg à chaque minuit. La [semaine suivante](quinzaine.md) demande de nouvelles consignes.
Ce calcul ne démontre aucune marge d’exploitation suffisante.

## Reproduire la comparaison

Après la recherche et la génération de la référence à 75 s, monter aussi
un dossier de résultats vide sous `/chrono` et exécuter dans le même environnement

```sh
support=/app/docs/science/validation/transient/b13/pointes/campagne/stock
python3 -B "$support/chronometrer.py" /cli/fast /cli/net135.json /stock /chrono
python3 -B "$support/intervalles.py" /stock /chrono
python3 -B "$support/pentes.py" /cli/fast /cli/net135.json /stock /chrono
```

Après le [rejeu du pilotage](pilotage/README.md#reproduction), continuer
avec les trajectoires obtenues sous `/stock/pilotage`. Le pas de 150 s
demande environ 186 Mo de sortie. Laisser les contrôles de semaine se
terminer avant la comparaison finale.

```sh
python3 -B "$support/semaine.py" /cli/fast /cli/net135.json /stock/pilotage /chrono
python3 -B "$support/semaine_pentes.py" /chrono --engine /cli/fast --network /cli/net135.json
python3 -B "$support/semaine_pentes.py" /chrono
```
