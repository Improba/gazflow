# R05, jusqu'à quel retard le service tient-il encore ?

**Avec le même retard sur la mesure et sur le repli, la cuve sert 24 s
à 400 ms dans A et à 300 ms dans B.** Ce sont les derniers délais
communs qui passent sur une grille de 50 ms. Les points précédents
passent aussi. Les points suivants échouent pendant la pointe. Cette
grille ne permet pas de trancher pour chaque délai intermédiaire.

**Avec 400 ms sur le seul repli dans A, le bilan à 16 s donne une
conclusion trompeuse.** La cuve a livré les 69,6 kg demandés et il lui
reste entre 166 et 180 g au-dessus du minimum. Elle touche pourtant sa
limite entre **16,148129 et 16,173021 s**. La deuxième ouverture ne
peut l'aider avant 17,837240 s. On refuse le service à 20 et 24 s.

## Deux retards distincts

Le [banc](../regulation42/criteres.md) part d'un soutirage de 3 kg/s
et d'une cuve de 11 250 kg, avec un minimum de 11 238 kg. La pointe vaut
7 kg/s dans A, 7,5 kg/s dans B. Le débit demandé revient à 3 kg/s à
5 s dans A et 4 s dans B, plus le retard de repli b. Le régulateur, de
son côté, commande la vanne à partir d'une mesure continue de pression
vieille de m. Ces deux retards s'appliquent en parallèle.

| Retard m de mesure | Retard b de repli | Service de A à 24 s | Service de B à 24 s |
|---:|---:|---:|---:|
| 0 ms | 0 ms | 92 kg | 90 kg |
| 200 ms | 0 ms | 92 kg | 90 kg |
| 0 ms | 200 ms | 92,8 kg | 90,9 kg |
| 200 ms | 200 ms | 92,8 kg | 90,9 kg |
| 400 ms | 0 ms | 92 kg | 90 kg |
| 0 ms | 400 ms | Refus après 16 s | Refus avant le repli |
| 400 ms | 400 ms | 93,6 kg | Refus avant le repli |

Dans A, avec le repli à 5,4 s, le premier rappel survient vers 7,736 s
si la mesure est instantanée, vers 8,397 s si elle est retardée de
400 ms. La première ouverture commence elle aussi plus tard, mais
seulement de 400 ms. La vanne fournit donc davantage de gaz pendant
cette première séquence. À 16 s, la marge avec mesure retardée dépasse
1,667 kg. Le résultat ne permet pas de recommander de retarder une
mesure. Il montre qu'on ne peut pas résumer le risque par la somme
des deux délais ni supposer que le cas où chacun est maximal est le
plus contraignant.

Dans B, les mesures retardées seules de 200 et 400 ms provoquent un
rappel avant la fin de la deuxième montée. À 400 ms, la vanne remonte
pendant 3,078 à 3,216 s pour une course complète de 4 s. La descente
repart de la position atteinte. Ajouter des rampes complètes produirait
une commande différente.

## Après la deuxième ouverture

Les chiffres suivants utilisent la grille à 40 subdivisions. L'arrivée
désigne l'ordre de deuxième ouverture plus les 4 s de propagation. La
marge minimale couvre les 24 s en continu. La dernière colonne mesure la
marge restante à 24 s. Le supplément livré par rapport au témoin sans
retard correspond à la pointe prolongée.

| Essai et délai commun | Masse servie à 16 / 20 / 24 s (kg) | Arrivée à la cuve (s) | Marge minimale (g) | Marge à 24 s (kg) |
|---|---:|---:|---:|---:|
| A, 0 ms | 68 / 80 / 92 | 17,845911 à 17,849004 | 472,029 à 473,394 | 24,320 à 24,376 |
| A, 400 ms | 69,6 / 81,6 / 93,6 | 18,729244 à 18,732441 | 11,415 à 12,932 | 23,577 à 23,626 |
| B, 0 ms | 66 / 78 / 90 | 19,379648 à 19,387192 | 515,245 à 516,214 | 19,171 à 19,243 |
| B, 300 ms | 67,35 / 79,35 / 91,35 | 20,055502 à 20,064417 | 14,114 à 15,235 | 16,932 à 17,003 |

L'horizon de 20 s serait encore trop court dans B à 300 ms. Dans les
quatre essais ci-dessus, le calcul à 24 s inclut le retour de la deuxième
ouverture et contrôle aussi le rappel suivant à la vanne.

## Limites de délai et refus

Le [contact sous pointe maintenue](../regulation46/README.md) précède
la première influence possible de la vanne, même avec mesure instantanée.
Cela donne une borne d'impossibilité indépendante de m ≥ 0.

| Essai | Dernier délai commun servi testé | Service impossible si b dépasse | Instant du contact avant repli |
|---|---:|---:|---:|
| A | 400 ms | 411,279 ms | 5,410897 à 5,411279 s |
| B | 300 ms | 309,231 ms | 4,308989 à 4,309231 s |

Sur les 28 couples et scénarios du [protocole](criteres.md), 22 tiennent
24 s. Cinq échouent avant le repli, A à 450 ms sur les deux voies, B
à 350, 400 ou 450 ms sur les deux voies et B à 400 ms sur le repli
seul. Le sixième refus est celui de A après 16 s. Aucun refus ne
repose sur un simple chevauchement de l'intervalle de stock avec la
limite.

## Vérification et portée

La [méthode](preuve.md) prolonge le [calcul continu à 16 s](../regulation47/README.md).
Elle en reprend l'arithmétique et les caractéristiques avec frottement
de Darcy signé. Les commandes sont recalculées sur chaque trajectoire.
L'encadrement inclut les valeurs entre nœuds, les limites des deux ports
et le régime critique de la vanne. Le calcul à 20 subdivisions couvre
toutes les lignes. Les cinq lignes à 40 subdivisions reprennent les deux
témoins sans délai, les derniers délais communs de grille précédant le
contact de la campagne 46 et l'échec tardif dans A. Dans ce dernier cas,
la largeur de l'encadrement passe de 76,004 à 24,892 ms.

Les valeurs décrivent deux expériences synthétiques sur un gaz parfait
isotherme, sans convection, une cuve idéale et une vanne à vitesse
constante. La méthode est indépendante du moteur. Elle ne mesure pas son
erreur pour ces nouveaux cas. Une chaîne instrumentée, des horloges
distinctes, un échantillonnage, un repli progressif ou une autre loi de
vanne pourraient modifier les décisions. Aucun délai d'exploitation ni
aucun service au-delà de 24 s n'est qualifié.

Depuis la racine du dépôt, avec Python 3.11 ou plus récent et sa
bibliothèque standard, respecter le [budget CPU](../../../../testing/cpu-budget.md).
La première commande Python exécute les tests ciblés. La seconde recalcule
les 33 trajectoires et compare le rapport complet.

~~~sh
d=docs/science/validation/transient/regulation49
python3 -B -m unittest discover -s "$d" -v
python3 -B "$d/retard.py" | cmp - "$d/resultats.json"
~~~

Dans les [résultats](resultats.json), `orders_us` donne les dates
d'application des ordres et `wave_us` la première influence possible du
troisième ordre. Pour une branche refusée, cette dernière date peut
dépasser le contact prouvé `contact_us`. Elle ne crédite aucune livraison.
Les clés 16, 20 et 24 donnent la masse servie en grammes et les marges
minimale et finale en milligrammes pour les seuls horizons couverts.
Les intervalles de temps sont en microsecondes. Les bornes sont arrondies
vers l'extérieur.
