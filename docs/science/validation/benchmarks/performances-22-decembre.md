# Performances et portée des essais du 22 décembre 2026

[Accueil](../../../../README.md) · [Méthode scientifique](../../README.md#mesurer-les-performances) · [Journées simulées](#journées-simulées) · [Décisions métier](#décisions-métier)

Pour estimer la durée d’une étude, choisir un cas de même taille,
de même physique et de même durée simulée. Pour repérer une régression,
comparer le même calcul sur deux révisions. Une journée rapide peut
encore enfreindre une contrainte de pression ou épuiser le stock.

## Contrôle de la révision `1c341f2`

La [vérification GitHub n° 152](https://github.com/Improba/gazflow/actions/runs/50926949022)
compare les révisions `410eb55` et `1c341f2` sur la même machine. Les trois
tâches de publication ont réussi au premier passage. La validation, Docker
et les mesures de performance ont été exécutés. Les deux tâches conditionnelles
de nuit et de mutation de conduite ont été ignorées sur cette publication.

| Série | Mesures | Plus forte hausse de la médiane |
|---|---:|---:|
| GasLib-135 | 4 | +2,3 % |
| GasLib-582 | 4 | +1,3 % |
| GasLib-4197 | 4 | +1,0 % |
| Autres calculs, dont propriétés du gaz et systèmes creux | 42 | +17,6 % |

**54 comparaisons sur 54 dans la limite de +20 %.** Le calcul de compressibilité
`gerg_local_thermal_binary/compressibility` présente la plus forte hausse,
de 63 à 74 ns après arrondi. Le maximum GasLib concerne
`GasLib-135/gerg_pressure_table_cold`. Une seule campagne ne permet pas
d’attribuer un écart de durée à une modification précise.

[Mesures publiées au format CSV](criterion-152.csv) · [Journal du banc](https://github.com/Improba/gazflow/actions/runs/50926949022/job/157209342115) · [Conditions de reproduction](../../../testing/README.md#validation-scientifique-et-performances)

Les deux colonnes de temps du CSV reprennent les médianes de Criterion
arrondies à la nanoseconde dans le journal. Le [comparateur](../../../../scripts/compare-bench.py)
calcule le pourcentage avant cet arrondi, puis l’affiche à une décimale.
Le seuil porte sur chaque rapport candidat/référence avant arrondi.
Le fichier conserve les valeurs affichées et ne contient pas les échantillons bruts.

Les [douze mesures GasLib](../../../../back/crates/gazflow-io/benches/steady_gaslib.rs)
chronomètrent une résolution stationnaire avec GERG direct ou tabulé.
Pour chaque réseau, le cas `cold` part sans solution antérieure et le cas
`warm` utilise une solution voisine sur des conditions perturbées.
Le [script de mesure](../../../../scripts/bench-ci.sh) fixe quatre threads Rayon
pour ce banc. Les durées de journée ci-dessous proviennent d’autres essais.

## Journées simulées

### GasLib-135 et GasLib-582

Sur **GasLib-135**, le passage calme avec table prend **3,40 s**.
La [campagne initiale avec table](../transient/b13/pointes/campagne/cli.md)
donne des médianes de **4,88 s, 8,18 s, 10,34 s et 13,60 s** pour des hausses
de 0,01 %, 1 %, 5 % et 10 %. La cible de 5 à 10 s dépend donc du scénario.
Ces durées incluent l’initialisation et l’écriture du résultat. Aux 24 heures
communes, les deux modes diffèrent de moins de 0,004 Pa sur les pressions
et de 0,16 kg sur le stock.

Le **mode direct** réutilise automatiquement les états GERG strictement
identiques. Les [sept résultats de contrôle](../transient/b13/pointes/campagne/cli.md#vérifier-le-mode-direct-avec-cache-exact)
restent identiques à leur référence du même mode, hors identifiant de calcul.
La journée calme en mode direct prend 30,68 s en médiane. Le passage à +10 %
a pris 147 s contre 129 auparavant. Ces deux derniers temps sont isolés.

Sur le [banc de 582 nœuds avec compression](../planning/cache42/README.md),
les deux programmes du lendemain demandent 6,66 s et 6,20 s d’intégration
en médiane avec le cache. Le maximum observé est de 9,06 s. Le chronomètre exclut la
préparation. La répétition des mêmes pressions y est particulièrement forte.

![Temps mesurés sur trois répétitions des deux programmes du 582](../planning/cache42/temps.svg)

### GasLib-4197 et conservation de la masse

Le [réseau de 4 197 nœuds](../transient/c05/pilotage42/README.md)
emploie une autre loi de gaz. Le même scénario piloté demande 409,59 s puis
356,91 s après réutilisation de la factorisation des mélanges, sur deux
passages isolés.

**Peut-on vérifier le stock à partir des résultats exportés ?** Sur ces
4 197 nœuds, le défaut de masse recalculé dépasse 10⁻⁷ kg à 77 fins de
pas avec l’ancienne somme. La [somme compensée](../transient/c05/pilotage42/README.md#stock-publié)
ramène ce nombre à **zéro sur 325**. Les pressions et débits enregistrés
restent identiques. Un passage isolé a alors pris 252,94 s.
Le réseau conserve 39 limites modifiées. Sur le [582](../planning/cache42/README.md#effet-de-la-sommation-des-stocks),
les archives de minuit restent identiques et l’écart de stock maximal
est inférieur à 3 × 10⁻⁸ kg.

**Quel gain sur une journée complète ?** Sur les 4 197 nœuds modifiés,
le [parcours ordonné des colonnes de gaz](../transient/c05/colonnes45/README.md#journée-pilotée)
ramène le temps de calcul de **252,09 à 186,34 s** et de **267,78 à 153,08 s**
en inversant l’ordre des essais. Les quatre sorties concordent hors temps
et mémoire. Ces chronos historiques couvrent l’intégration.

**La commande tient-elle en cinq minutes sur grand réseau ?** Oui sur
cette [journée de 4 197 nœuds](../transient/c05/stabilite46/README.md).
La commande de banc dure en médiane **144,51 s à deux threads** et
**140,95 s à quatre threads**, avec un maximum de 144,97 s sur quatre essais.
Ces durées comprennent la lecture, l’initialisation depuis une amorce
préparée et l’écriture. Les 325 observations restent identiques. Il faut
toujours modifier 39 limites du réseau d’origine. La dernière optimisation
du transport raccourcit les essais à débits fixés, mais allonge les deux
intégrations comparées sur la journée de 1,06 et 8,35 %.

### GasLib-135, recharge et limites de pression

À la pression de référence de 60 bar abs,
le réseau dépasse la borne de `source_3`. À 53 bar abs, les [quatre variantes](../transient/b13/pointes/campagne/consigne.md)
vont jusqu’à 24 h sans dépassement nodal observé. La plus forte pointe
prélève 2 619 tonnes sur le stock initial. Les [quatre grilles avec recharge](../transient/b13/pointes/campagne/stock/grilles.md)
vérifient la restitution sur cette journée. Le pas uniforme de 600 s
respecte les seuils horaires mais manque une variation de débit à 18 h 10.
Avec des pas plus courts après chaque changement de pente, le calcul complet
prend **6,48 s en médiane** et passe les contrôles aux 156 dates calculées.
Le [rejeu sur sept jours](../transient/b13/pointes/campagne/stock/grilles.md#une-semaine-continue)
prend **37,25 s** sur un passage. Ces résultats supposent la table GERG
isotherme et les 29 stations en dérivation. Ils excluent la recherche
des consignes et ne mesurent aucun rapport de vitesse avec SIMONE.

Sur [GasLib-582 avec compression](../planning/actif40/README.md),
les trois calculs de 48 h demandent chacun entre 176 et 187 s pour
l’intégration et l’écriture, hors initialisation et audit. Cette mesure
partielle ne suffit pas à vérifier le délai de la commande complète.

![La recharge réduit le déficit de stock mais aussi la marge disponible sous la pression maximale](../../../assets/stock-semaine.svg)

### Précision et durée du calcul adaptatif

Sur le banc de calcul, les mesures isolent la simulation du reste du processus.

Pour une journée calme sur **GasLib-135**, on vise une simulation en **5 à 10 s**
ou moins. À 300 s par pas, la dernière série donne **9,60 s** en médiane,
avec un passage sur trois à 10,065 s. Le processus du banc prend 12,01 s
en médiane. Le repère de 2 s reste un objectif d’optimisation.

En autorisant jusqu’à 1 800 s entre deux pas avec contrôle adaptatif, on obtient
les durées suivantes sur le même réseau. Les 29 stations restent en dérivation forcée.
Chaque ligne résume trois passages après chauffe sur deux fils partagés.

| Hausse de la demande à midi | Simulation médiane | Processus du banc | Écart maximal de stock aux heures communes |
|---|---:|---:|---:|
| 0,01 % | 1,67 s | 1,99 s | 0,010 kg |
| 1 % | 4,08 s | 4,52 s | 0,819 kg |
| 5 % | 4,72 s | 5,17 s | 2,565 kg |
| 10 % | 8,24 s | 8,88 s | 8,442 kg |

**Pourquoi regarder entre les heures ?** À 10 %, l’écart entre les minima de stock
observés sur tous les pas du calcul rapide et du calcul fin atteint 182 kg.
Cette différence inclut les dates d’échantillonnage. Pour décider d’une marge
de stock, contrôler le creux avec un pas plus fin ou une sortie ciblée.
[Protocole, durées et erreurs](../transient/b13/pointes/campagne/README.md) · [Contrôle des minima](../transient/b13/pointes/minima.md).

Le [témoin connecté de 4 197 nœuds](../transient/replication/interconnexion.md) vérifie séparément
un réseau synthétique sans frottement. Il ne prédit pas le temps de GasLib-4197.

## Décisions métier

- **Choisir une consigne.** Sur [GasLib-582 pendant 48 h](../planning/actif40/README.md),
  la hausse temporaire de pression économise 151 kg de combustible à service
  égal. Payer 0,02 €/kg de plus les deux matins suffit à la rendre plus chère.
- **Interpréter une alerte.** Sur [quatre pertes simulées](../../../testing/surveillance40.md),
  le destinataire de secours reçoit deux alertes dans le délai visé.
  Avec des [stocks de secours](../../../testing/surveillance42/README.md),
  trois pertes sur quatre sont localisées. Un biais commun aux instruments
  peut toujours imiter une fuite. Les [index indépendants](../../../testing/surveillance45/README.md)
  éliminent 16 minutes de fausse alerte dans huit essais complémentaires.
  Dans six scénarios de panne des index, les douze pertes ne déclenchent
  aucune alarme. Le [contrôle complémentaire](../../../testing/surveillance47/README.md)
  signale un écart après 127 s pour chacune. Un biais partagé peut produire ce
  même signal hors perte.
- **Réduire une pointe.** Sur le [banc de régulation](../transient/manoeuvres40/README.md),
  une réduction à 5 s permet de servir la demande révisée. Le régulateur
  atteint sa butée après la réduction, le temps que l’onde lui parvienne.

### Vérifier les contraintes d’origine

Le [test de montée en charge](../transient/replication/README.md)
passe désormais 48 fois sur 48. Il reproduit jusqu’à 2 112 fois le même
petit réseau indépendant. Sur un grand réseau interconnecté, une commande
locale peut modifier les pressions à distance. Sur le
[réseau public de 4 197 nœuds](../transient/c05/echelle40/README.md),
le point de départ retenu dépasse 39 limites d’origine. Dans la première journée
à limites modifiées, deux nœuds passent sous la pression minimale à 4 h 25.
Le [réglage des sources 10 et 11](../transient/c05/pilotage42/README.md)
maintient les pressions dans ces limites aux 325 fins de pas et ramène
l’écart final de stock de +316 tonnes à +2,10 kg. Les 39 écarts aux limites
d’origine subsistent. Le [bilan reconstruit à partir des totaux](../transient/c05/pilotage42/README.md)
respecte désormais le seuil de 10⁻⁷ kg à chacune des 325 fins de pas.

Avant ce pilotage, le scénario modifié atteint 24 h en **263 s** d’intégration sur deux CPU.
Sur 302 fins de pas, 114 présentent des sous-pressions, puis 98 des
surpressions. Le stock termine 316 t au-dessus de l’ouverture. Des
pressions conformes au départ et un bon bilan de masse ne suffisent donc
pas à garantir le service sur toute la journée.

![Évolution du stock et nombre de nœuds hors pression sur le 4 197 modifié](../transient/c05/echelle40/journee.svg)

### Vérifier la robustesse des prévisions

Sur [cinq séries synthétiques](../../../testing/observation-prevision-r12.md),
la protection contre les conflits de capteurs ramène l’erreur maximale
de pression de 377 à 141 Pa. Sur le jour atypique du test de prévision,
la méthode de ce banc manque les 24 valeurs. Une [correction expérimentale](../../../testing/forecast-d03/variation-odre.md)
en couvre 21, mais elle aggrave l’erreur en pointe dans 9 des 10 comparaisons
sur données publiques. Les [écarts par usage](../../../plans/ecarts-simone.md)
précisent les conséquences métier de ces résultats.

### Transitoires rapides et décharges

GazFlow calcule la décharge d’une cuve isolée. Les [deux expériences sur air](../transient/e06/cuve/README.md)
illustrent le rôle des échanges de chaleur. Sur un [tube sans frottement](../transient/e06/detente/amorcage/raffinement-heos.md),
améliorer la pression initiale dégrade certains temps de passage.
Sur un [tube d’azote avec paroi d’acier](../transient/e06/detente/thermique40/README.md),
l’erreur absolue moyenne sur 42 délais passe de 0,994 à 0,352 ms.
Le [prototype de rupture à deux lèvres](../transient/e06/rupture40/README.md)
reste sans mesures sur le réseau ramifié. Le moteur refuse ces scénarios.
Sur [deux bancs pneumatiques](../transient/e06/ondes45/moteur/README.md),
l’amplitude mesurée après deux périodes vaut 51 à 56 % de sa valeur initiale.
Le modèle isotherme simplifié avec frottement en conserve 69 à 101 % sur
la grille la plus fine. Ces essais de faible amplitude laissent ouverte la
question de la rupture à haute pression.

Un [calcul acoustique indépendant](../transient/e06/ondes46/README.md)
qui tient compte de la viscosité et des échanges thermiques donne **49 à 58 %**.
Une période reste trop courte et le choix des cycles influence le résultat.
Ce calcul exploratoire concerne deux petits réseaux d’air à faibles perturbations.

![Amplitude conservée après deux périodes, mesures et modèles](../transient/e06/ondes46/amortissement.svg)

### Établir la faisabilité d’une nomination

Sur les [nominations publiées](../nominations/README.md),
GasLib-40 donne une solution vérifiée. La recherche reste sans point vérifié
sur GasLib-135 et GasLib-582 `mild_618`. Cela laisse leur faisabilité ouverte.
Le [dossier scientifique](../../README.md) détaille les équations,
les comparaisons aux mesures et les [écarts aux courbes publiées de SIMONE](../../README.md#comparaisons-avec-simone).

## Historique des contrôles de performance

**Contrôle de performance du 20 décembre 2026.** Sur la [vérification GitHub n° 135](https://github.com/Improba/gazflow/actions/runs/50678457844),
les tests Docker et les cas de validation passent. Le contrôle de performance
échoue sur une des 54 comparaisons à chaque tentative. L’opération qui dépasse
le seuil de 20 % change entre les deux passages, à sources de calcul identiques.
La [vérification suivante, n° 136](https://github.com/Improba/gazflow/actions/runs/50687717130/job/156407552038),
passe les 54 comparaisons sur le même moteur. La hausse maximale est de 2,7 %.

<details>
<summary>Quels gains a-t-on mesurés entre versions de GazFlow ?</summary>

![Sur GasLib-135, la médiane passe de 11,026 à 9,766 secondes et le 95e centile de 11,487 à 10,072 secondes. La cible interne est de 2 secondes.](../../../assets/temps-gaslib135.svg)

Sur GasLib-135, lors d’une première campagne, le réemploi des calculs de conduite fait passer la durée
médiane de **11,026 à 9,766 s** pour 24 h simulées, soit une baisse
de **11,4 %** à sorties identiques. Aucun des 20 essais de la nouvelle
version ne passe sous 2 s. Les 29 stations sont en dérivation forcée.
Le graphique compare **deux versions de GazFlow**. Il manque un chronométrage
de SIMONE dans les mêmes conditions pour comparer leur vitesse.

Lors d’une [seconde campagne](../benchmarks/d14-full-networks/residus-compacts-mesures.md), le moteur évite
de réécrire les dérivées pendant la recherche du pas de Newton. Sur la même
journée, la médiane passe de **10,666 à 10,134 s**. Le nouveau moteur
est plus rapide dans 15 des 20 paires. La charge du poste partagé varie
entre campagnes. Comparer les versions au sein de chaque campagne.

</details>
