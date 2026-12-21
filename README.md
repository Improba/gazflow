# GazFlow

**Simuler un réseau de gaz et vérifier si les débits demandés peuvent être livrés.**
GazFlow `1.0.0-rc` calcule les pressions, les débits et la masse de gaz contenue
dans les conduites. On peut étudier un point de fonctionnement, suivre une
journée ou comparer deux stratégies de compression.

[Première étude](docs/quickstart.md) · [Choisir une étude](docs/parcours.md) · [Dossier scientifique](docs/science/README.md) · [Résultats et limites](docs/science/validation/README.md)

## Études et interface

### Quelle pression a été saisie ?

Un minimum de **0 bar relatif** correspond à **101 325 Pa absolus** si
l’atmosphère de référence vaut 101 325 Pa. Sur [GasLib-39](docs/science/validation/nominations/gaslib39/README.md),
l’ingénieur doit trancher le sens du zéro à six entrées. Pour transmettre
sa décision, joindre le fichier `inlet_pressure_review.json` aux CSV du
ZIP dans [Tables CSV](docs/architecture/import-tables.md#transmettre-les-minima-de-pression-revus).
À la réouverture, l’interface indique pour chaque ouvrage la valeur
d’origine et la limite en Pa absolus.

### Peut-on livrer les débits prévus ?

Une **nomination** précise les quantités de gaz à injecter et à retirer,
avec des contraintes aux points du réseau. Dans **Étude de réseau**, choisir
**GasLib-11**, puis **Charger le jour** et **Vérifier la nomination**.

[Voir le formulaire et le réseau](docs/assets/nomination-gaslib11.png)

**Quelle contrainte est la plus proche ?** Le jour, il reste **8,00709 bar**
à `exit02` au-dessus du minimum réseau de 40 bar absolus. Choisir ensuite
**Charger la pointe** et relancer la vérification. Les deux stations
passent de la dérivation au service.

![En pointe sur GasLib-11, les débits calculés respectent la demande. La plus faible marge de la nomination concerne exit01.](docs/assets/marges-nomination.png)

En pointe, **0,27679 bar** sépare la pression à `exit01` du minimum
demandé par la nomination. Le minimum du réseau aux sorties laisse
**2,46157 bar** à `exit02` et à `exit03`. Ces deux marges répondent à
des questions différentes. Le tableau donne pour chaque point le débit
signé, la pression absolue et les deux types de limites. Le CSV reprend
tous les points avec les unités et la révision du réseau.

Si la recherche ne donne aucun point vérifié, **Faisabilité indéterminée**
signale que la question reste ouverte. **Infaisabilité démontrée** précise
le bilan incompatible ou la sortie isolée. On peut déplier la justification
pour contrôler les chiffres utilisés par le moteur.

[Reproduire les deux calculs et lire les marges](docs/quickstart.md#4-valider-une-nomination) · [Hypothèses scientifiques](docs/science/validation/nominations/README.md#démonstrations-gaslib-11-dans-linterface)

### Comment calculer sans navigateur ?

Pour un régime **Stationnaire**, saisir la pression de référence, les
débits et les commandes des stations. Pour une **Nomination**, choisir
la demande à vérifier. Sur un catalogue local compatible, ouvrir
**Calcul en ligne de commande** et télécharger `calcul.json`.

Depuis `back/`, avec le binaire installé et les données du même réseau,
lancer une étude sans démarrer le serveur.

```bash
gazflow-back run calcul.json > resultat.json
```

[Essayer directement les exemples Docker, compiler le moteur et lire les codes de sortie](docs/quickstart.md#calculer-en-ligne-de-commande).
Le mode local couvre le stationnaire, les nominations avec IPOPT et le
transitoire par lot. Les études protégées et les révisions en base passent par le serveur.

### La pression est revenue à la normale. Y a-t-il eu un dépassement ?

Dans **Étude transitoire**, lire **Pression et stock en fin de pas**.
Le bilan indique le premier dépassement observé, la marge la plus faible
et les nœuds couverts, même si on conserve seulement l’état final.
Une marge négative signifie que le calcul est sorti des bornes au nœud indiqué.

![Une sortie finale dans les limites peut masquer une pression trop basse et un creux de stock en cours de calcul.](docs/assets/pression-fin-pas.png)

[Reproduire le contrôle sur GasLib-11](docs/quickstart.md#calculer-en-ligne-de-commande)
· [Comprendre ce qui peut échapper aux relevés](docs/science/model/07-numerics.md#pression-et-stock-en-fin-de-pas)

### Peut-on reconduire les consignes demain ?

Dans **Étude transitoire**, lire le stock et la variation de pression
sur chaque tranche de 24 h. Sur cet exemple, la première journée rend
presque exactement la masse de départ. Avec les mêmes injections,
la deuxième journée prélève **345,5 tonnes** sur le réseau.

![Le stock du deuxième jour baisse de 345,5 tonnes et la pression baisse de 123 400 Pa à sink_95](docs/assets/stock-48h.png)

Pour éprouver la suite, les [sept jours de GasLib-135](docs/science/validation/transient/b13/pointes/campagne/stock/pilotage/README.md)
sont simulés sans réinitialiser les pressions. En ajustant les injections
chaque jour, le déficit final passe de **1 719 tonnes à moins de 350 kg**.
La répartition du gaz a pourtant changé. Il faut encore contrôler la
pression disponible à chaque livraison.

**Peut-on répéter ce programme la semaine suivante ?** Le [calcul sur quatorze jours](docs/science/validation/transient/b13/pointes/campagne/stock/quinzaine.md)
donne déjà 724 tonnes de déficit à la fin du huitième jour. En prolongeant
la tendance des trois derniers réglages, on reste dans la bande de stock
sur le profil prévu. Une pointe de 10,1 % au lieu de 10 % le huitième jour
suffit à en sortir. En recalculant les injections à partir du lendemain,
le déficit passe de 26,1 tonnes à 247 kg en une journée sur la grille
principale. Le dépassement du huitième jour reste dans le bilan.

Dans **Lire les résultats**, saisir une tolérance de stock de 2 619 kg
pour cette étude. Le tableau situe la première sortie de bande et le retour
observé, même si les deux semaines sont sur des pages différentes.
[Reproduire la lecture avec la CLI](docs/quickstart.md#vérifier-le-stock-du-lendemain)

![Suivi de stock sur quatorze jours, écart à J8 et retour à J9](docs/assets/stock-336h.png)

### Une alerte a-t-elle été reçue à temps ?

Dans **Transitoire**, ouvrir le relevé JSON de `gazflow-back replay-shift`
avec **Lire les résultats**. Le tableau distingue le tronçon à examiner,
le retard du message et la validité du plan au moment de la réception.
Un transport fiable ne garantit ni la détection ni la justesse du diagnostic.

Avec les [nouveaux relevés de comptage](docs/testing/surveillance45/README.md),
le tableau précise si les index confirment les débits ou si un contrôle
est impossible. Un écart peut provenir de la chaîne de mesure.

[Voir les trois minutes de contradiction entre débit et index](docs/assets/index-compteurs.png)

**Quand manque-t-il un bilan ?** Dans la même vue, ouvrir **Voir les
interruptions par tronçon**. Sur les [six pannes de comptage](docs/testing/surveillance46/README.md),
les interruptions recouvrent les douze pertes manquées. Elles couvrent
aussi six minutes sans perte sur 78. Une interruption invite à contrôler les
mesures. Elle ne localise aucune fuite.

![Durée et chronologie des interruptions sur chaque tronçon](docs/assets/disponibilite-bilans.png)

**Que vérifier pendant une interruption ?** Sur les [35 rejeux](docs/testing/surveillance47/README.md),
l’alarme localise 58 pertes simulées sur 70. Les 12 autres déclenchent
désormais un écart de comptage à examiner, reçu après 127 s. Le verdict
reste indéterminé sur le tronçon sans bilan. Un biais commun aux instruments
a aussi produit deux faux écarts sur un essai complémentaire.

![Écart de comptage et index indisponible sur un tronçon sans alarme](docs/assets/ecart-comptage.png)

[Rejouer les sept scénarios initiaux](docs/testing/surveillance42/README.md) · [Comprendre le bilan de masse](docs/science/model/12-offline-estimation.md#vérifier-une-livraison-avec-un-volume-tampon)

### Que faire si les mesures arrivent en retard ?

Le [secours expérimental en ligne de commande](docs/testing/prevoir45.md)
prévoit la demande de l’heure à venir. Sur janvier et février 2022,
il remplit les critères dans 12 cas sur 28, contre 7 pour le repli
précédent. Parmi les 14 cas avec interruptions, il ne les remplit
que deux fois, contre quatre. La commande de prévision habituelle reste inchangée.

![Écart de prévision pendant 84 heures de mesures manquantes](docs/assets/prevision-index.svg)

**Que donne le secours sur une autre période ?** Sur la [réserve de mars et avril 2022](docs/testing/prevoir46.md),
chacune des trois méthodes ne passe qu’un seul des 28 cas. Pendant les pannes,
la nouvelle méthode réduit l’erreur absolue moyenne dans huit cas sur quatorze
par rapport à la précédente. Elle élargit ses intervalles dans treize cas.
Cette réserve confirme le besoin de vérifier les pointes séparément.

Sur [janvier à mars 2023](docs/testing/prevoir47.md), le recalage sur
24 h de mesures reçues réduit l’erreur pendant les interruptions dans 13
cas sur 14. Sur l’ensemble des critères, il réussit 11 cas sur 28, contre
14 pour son prédécesseur évalué sur les mêmes données. Le [second essai](docs/testing/prevoir47b.md)
déclenche le recalage à partir du retard de réception observé. D’octobre
à décembre 2023, seuls quatre cas sur 28 passent tous les contrôles avec
cette règle. Pendant les interruptions, elle améliore l’erreur dans 1 cas sur 14
face à Prévoir 46. Dans 16 cas, les données de pointe sont trop peu nombreuses
pour conclure. La commande de référence reste inchangée.

### Quelle étude choisir ?

| Votre question | Parcours | Résultat à examiner |
|---|---|---|
| Que se passe-t-il si un ouvrage manque ? | [Indisponibilités N-1 et capacité](docs/parcours.md#vérifier-une-livraison) | Sorties desservies, limites actives et cas sans solution vérifiée |
| À quelle heure la pression descend-elle le plus bas ? | [Journée avec compression](docs/quickstart.md#contrôler-une-journée-avec-compression) | Courbe du nœud, instant du minimum et pas de temps |
| Quel plan retenir pour demain ? | [Plan de transport J/J+1](docs/quickstart.md#préparer-et-comparer-deux-jours-de-transport) | Demande servie, état de départ, stock final et écart de coût à service et stock comparables |
| Quand la cuve atteint-elle une pression donnée ? | [Décharge de cuve](docs/quickstart.md#comparer-deux-décharges-de-cuve) | Sensibilité au refroidissement et masse évacuée |
| Où placer un incident dans un exercice ? | [Préparation du tracé](docs/quickstart.md#préparer-un-exercice-de-rupture) | Sens, point kilométrique, diamètre et révision du réseau, sans simulation d’accident |
| Comment conserver une étude reproductible ? | [Import, révisions et archives](docs/quickstart.md#6-importer-modifier-et-archiver) | Révision du réseau, hypothèses, commandes et identifiant du calcul |

## Installation et vérification

Depuis la racine du dépôt, avec Docker et Docker Compose, télécharger le
petit réseau public puis démarrer les services locaux.

```bash
./scripts/fetch_gaslib.sh GasLib-11
./scripts/dev.sh
```

Ouvrir [GazFlow en local](http://localhost:9000). Le [guide de démarrage](docs/quickstart.md)
détaille les entrées, l’accès protégé et l’arrêt. L’API écoute sur
`http://localhost:3001/api/v2`. La [sonde de santé](http://localhost:3001/api/health)
permet de vérifier le serveur.

## Positionnement

GazFlow sert aux **études hors ligne** sur des conduites intactes, en gaz
monophasique et en régime subsonique. La simulation ne qualifie ni la
conduite en temps réel ni une décision de sécurité.

**Jusqu’à quand le réservoir peut-il fournir 7,5 kg/s ?** Sur un
[essai de cuve simulé](docs/science/validation/transient/regulation46/README.md),
la réserve atteint son minimum entre 4,308989 et 4,309231 s. Le dernier
instant servi sur la grille, 4,3125 s, dépasse déjà ce seuil. On peut
étudier le repli prévu à 4 s. La marge calculée suppose une baisse
instantanée du soutirage, sans retard de mesure.

Sur les [deux essais après réduction du débit](docs/science/validation/transient/regulation47/README.md),
le service tient pendant les 16 secondes simulées. La seconde ouverture de
vanne est datée jusqu’à 42,3 ms trop tard par le moteur à 256 mailles.

### Quelle différence fait la température pendant une décharge ?

Dans **Étude transitoire → Décharge de cuve**, lancer l’exemple de 50 L
d’air. La pression de 1,5 bar absolu est atteinte en **19,83 s** sans
apport de chaleur et en **24,17 s** à température constante. À 21 s,
le curseur montre la différence. [Rejouer le fichier avec la CLI](docs/quickstart.md#comparer-deux-décharges-de-cuve) · [Équations et mesures](docs/science/validation/transient/e06/cuve/etude/README.md).

![Temps de passage de la pression cible et valeurs des deux modèles à 21 secondes](docs/assets/decharge-comparaison.png)

**Où en est la comparaison avec SIMONE ?** Au 22 décembre 2026, le
[registre des 23 usages](docs/plans/plan-implementation-simone.md#registre-des-23-usages)
recense **22 parcours reproductibles sur 23 usages**. Un parcours
peut se limiter à un banc et conclure à un refus. R21 reste ouvert
pour les accidents sur réseau ramifié. Les 54 lots ont une
première réalisation, dont six partielles. Ce décompte mesure la couverture
des cas de référence.
**Aucune des quatre familles d’usages n’a passé la recette de remplacement.**
Par exemple, la fermeture d’une vanne est bien détectée, mais la pression
en aval peut devenir insuffisante.

| Famille d’usages | Parcours avec témoin reproductible | Exemple de limite |
|---|---:|---|
| F1 · Étudier le transport sur 24 h | 6 sur 6 | [Pression aval insuffisante après fermeture](docs/science/validation/transient/r03-web/reproduction.md) |
| F2 · Planifier et dimensionner | 5 sur 5 | [Montée en charge sur 4 197 nœuds](docs/science/validation/transient/c05/README.md) |
| F3 · Observer et prévoir | 4 sur 4 | [Erreur maximale sur un débit masqué](docs/science/validation/series/h2-simnet-transfert/README.md) |
| F4 · Étudier des phénomènes particuliers | 7 sur 8 | [Écart aux mesures lors d’une détente rapide](docs/science/validation/transient/e06/detente/paroi_reelle/README.md) |

Le [plan de travail sur données publiques](docs/plans/parite-donnees-publiques.md)
relie les 23 usages à leurs preuves et aux contrôles manquants.
Les [essais complémentaires](docs/plans/essais-reprise.md) reprennent
les [six décisions d’ingénierie](docs/plans/six-chantiers.md) avec de
nouvelles pannes, commandes et mesures.

- **Choisir une consigne.** Sur [GasLib-582 pendant 48 h](docs/science/validation/planning/actif40/README.md),
  la hausse temporaire de pression économise 151 kg de combustible à service
  égal. Payer 0,02 €/kg de plus les deux matins suffit à la rendre plus chère.
- **Interpréter une alerte.** Sur [quatre pertes simulées](docs/testing/surveillance40.md),
  le destinataire de secours reçoit deux alertes dans le délai visé.
  Avec des [stocks de secours](docs/testing/surveillance42/README.md),
  trois pertes sur quatre sont localisées. Un biais commun aux instruments
  peut toujours imiter une fuite. Les [index indépendants](docs/testing/surveillance45/README.md)
  éliminent 16 minutes de fausse alerte dans huit essais complémentaires.
  Quand les index sont eux-mêmes défaillants, les douze pertes des six
  scénarios de panne passent inaperçues.
- **Réduire une pointe.** Sur le [banc de régulation](docs/science/validation/transient/manoeuvres40/README.md),
  une réduction à 5 s permet de servir la demande révisée. Le régulateur
  atteint sa butée après la réduction, le temps que l’onde lui parvienne.

Le [test de montée en charge](docs/science/validation/transient/replication/README.md)
passe désormais 48 fois sur 48. Il reproduit jusqu’à 2 112 fois le même
petit réseau indépendant. Sur un grand réseau interconnecté, une commande
locale peut modifier les pressions à distance. Sur le
[réseau public de 4 197 nœuds](docs/science/validation/transient/c05/echelle40/README.md),
le point de départ retenu dépasse 39 limites d’origine. Dans la première journée
à limites modifiées, deux nœuds passent sous la pression minimale à 4 h 25.
Le [réglage des sources 10 et 11](docs/science/validation/transient/c05/pilotage42/README.md)
maintient les pressions dans ces limites aux 325 fins de pas et ramène
l’écart final de stock de +316 tonnes à +2,10 kg. Les 39 écarts aux limites
d’origine subsistent. Le [bilan reconstruit à partir des totaux](docs/science/validation/transient/c05/pilotage42/README.md)
respecte désormais le seuil de 10⁻⁷ kg à chacune des 325 fins de pas.

Avant ce pilotage, le scénario modifié atteint 24 h en **263 s** d’intégration sur deux CPU.
Sur 302 fins de pas, 114 présentent des sous-pressions, puis 98 des
surpressions. Le stock termine 316 t au-dessus de l’ouverture. Des
pressions conformes au départ et un bon bilan de masse ne suffisent donc
pas à garantir le service sur toute la journée.

![Évolution du stock et nombre de nœuds hors pression sur le 4 197 modifié](docs/science/validation/transient/c05/echelle40/journee.svg)

Sur [cinq nouvelles séries synthétiques](docs/testing/observation-prevision-r12.md),
la protection contre les conflits de capteurs ramène l’erreur maximale
de pression de 377 à 141 Pa. Sur le jour atypique du test de prévision,
la méthode actuelle manque les 24 valeurs. Une [correction expérimentale](docs/testing/forecast-d03/variation-odre.md)
en couvre 21, mais elle aggrave l’erreur en pointe dans 9 des 10 comparaisons
sur données publiques. Les [écarts par usage](docs/plans/ecarts-simone.md)
précisent les conséquences métier de ces résultats.

**Le dernier usage sans témoin physique complet est la simulation d’accidents.**

La [fiche d’exercice](docs/quickstart.md#préparer-un-exercice-de-rupture)
situe l’incident sur un tracé orienté. Elle conserve l’ouverture et la
contre-pression sans créer de scénario hydraulique. Les [retours d’onde
sur cinq bancs d’air](docs/science/validation/transient/e06/retours47/README.md)
montrent encore des désaccords de période et d’amplitude.
GazFlow calcule la décharge d’une cuve isolée. Les [deux expériences sur air](docs/science/validation/transient/e06/cuve/README.md)
illustrent le rôle des échanges de chaleur. Sur un [tube sans frottement](docs/science/validation/transient/e06/detente/amorcage/raffinement-heos.md),
améliorer la pression initiale dégrade certains temps de passage.
Sur un [tube d’azote avec paroi d’acier](docs/science/validation/transient/e06/detente/thermique40/README.md),
l’erreur absolue moyenne sur 42 délais passe de 0,994 à 0,352 ms.
Le [prototype de rupture à deux lèvres](docs/science/validation/transient/e06/rupture40/README.md)
reste sans mesures sur le réseau ramifié. Le moteur refuse ces scénarios.
Sur [deux bancs pneumatiques](docs/science/validation/transient/e06/ondes45/moteur/README.md),
l’amplitude mesurée après deux périodes vaut 51 à 56 % de sa valeur initiale.
Le modèle isotherme simplifié avec frottement en conserve 69 à 101 % sur
la grille la plus fine. Ces essais de faible amplitude laissent ouverte la
question de la rupture à haute pression.

Un [calcul acoustique indépendant](docs/science/validation/transient/e06/ondes46/README.md)
qui tient compte de la viscosité et des échanges thermiques donne **49 à 58 %**.
Une période reste trop courte et le choix des cycles influence le résultat.
Ce calcul exploratoire concerne deux petits réseaux d’air à faibles perturbations.

![Amplitude conservée après deux périodes, mesures et modèles](docs/science/validation/transient/e06/ondes46/amortissement.svg)

Sur les [nominations publiées](docs/science/validation/nominations/README.md),
GasLib-40 donne une solution vérifiée. La recherche reste sans point vérifié
sur GasLib-135 et GasLib-582 `mild_618`. Cela laisse leur faisabilité ouverte.
Le [dossier scientifique](docs/science/README.md) détaille les équations,
les comparaisons aux mesures et les [écarts aux courbes publiées de SIMONE](docs/science/README.md#comparaisons-avec-simone).

### Combien de temps prend une journée de calcul ?

Sur **GasLib-135**, le dernier passage calme avec table prend **3,40 s**.
La [campagne initiale avec table](docs/science/validation/transient/b13/pointes/campagne/cli.md)
donne des médianes de **4,88 s, 8,18 s, 10,34 s et 13,60 s** pour des hausses
de 0,01 %, 1 %, 5 % et 10 %. La cible de 5 à 10 s dépend donc du scénario.
Ces durées incluent l’initialisation et l’écriture du résultat. Aux 24 heures
communes, les deux modes diffèrent de moins de 0,004 Pa sur les pressions
et de 0,16 kg sur le stock.

Le **mode direct** réutilise automatiquement les états GERG strictement
identiques. Les [sept résultats de contrôle](docs/science/validation/transient/b13/pointes/campagne/cli.md#vérifier-le-mode-direct-avec-cache-exact)
restent identiques à leur référence du même mode, hors identifiant de calcul.
La journée calme en mode direct prend 30,68 s en médiane. Le passage à +10 %
a pris 147 s contre 129 auparavant. Ces deux derniers temps sont isolés.

Sur le [banc de 582 nœuds avec compression](docs/science/validation/planning/cache42/README.md),
les deux programmes du lendemain demandent 6,66 s et 6,20 s d’intégration
en médiane avec le cache. Le maximum observé est de 9,06 s. Le chronomètre exclut la
préparation. La répétition des mêmes pressions y est particulièrement forte.
Le [réseau de 4 197 nœuds](docs/science/validation/transient/c05/pilotage42/README.md)
emploie une autre loi de gaz. Le même scénario piloté demande 409,59 s puis
356,91 s après réutilisation de la factorisation des mélanges, sur deux
passages isolés.

**Peut-on vérifier le stock à partir des résultats exportés ?** Sur ces
4 197 nœuds, le défaut de masse recalculé dépasse 10⁻⁷ kg à 77 fins de
pas avec l’ancienne somme. La [somme compensée](docs/science/validation/transient/c05/pilotage42/README.md#stock-publié)
ramène ce nombre à **zéro sur 325**. Les pressions et débits enregistrés
restent identiques. Un passage isolé a alors pris 252,94 s.
Le réseau conserve 39 limites modifiées. Sur le [582](docs/science/validation/planning/cache42/README.md#effet-de-la-sommation-des-stocks),
les archives de minuit restent identiques et l’écart de stock maximal
est inférieur à 3 × 10⁻⁸ kg.

**Quel gain sur une journée complète ?** Sur les 4 197 nœuds modifiés,
le [parcours ordonné des colonnes de gaz](docs/science/validation/transient/c05/colonnes45/README.md#journée-pilotée)
ramène le temps de calcul de **252,09 à 186,34 s** et de **267,78 à 153,08 s**
en inversant l’ordre des essais. Les quatre sorties concordent hors temps
et mémoire. Ces chronos historiques couvrent l’intégration.

**La commande tient-elle en cinq minutes sur grand réseau ?** Oui sur
cette [journée de 4 197 nœuds](docs/science/validation/transient/c05/stabilite46/README.md).
La commande de banc dure en médiane **144,51 s à deux threads** et
**140,95 s à quatre threads**, avec un maximum de 144,97 s sur quatre essais.
Ces durées comprennent la lecture, l’initialisation depuis une amorce
préparée et l’écriture. Les 325 observations restent identiques. Il faut
toujours modifier 39 limites du réseau d’origine. La dernière optimisation
du transport raccourcit les essais à débits fixés, mais allonge les deux
intégrations comparées sur la journée de 1,06 et 8,35 %.

![Temps mesurés sur trois répétitions des deux programmes du 582](docs/science/validation/planning/cache42/temps.svg)

**Peut-on retenir ces journées ?** À la pression de référence de 60 bar abs,
le réseau dépasse la borne de `source_3`. À 53 bar abs, les [quatre variantes](docs/science/validation/transient/b13/pointes/campagne/consigne.md)
vont jusqu’à 24 h sans dépassement nodal observé. La plus forte pointe
prélève 2 619 tonnes sur le stock initial. Les [quatre grilles avec recharge](docs/science/validation/transient/b13/pointes/campagne/stock/grilles.md)
vérifient la restitution sur cette journée. Le pas uniforme de 600 s
respecte les seuils horaires mais manque une variation de débit à 18 h 10.
Avec des pas plus courts après chaque changement de pente, le calcul complet
prend **6,48 s en médiane** et passe les contrôles aux 156 dates calculées.
Le [rejeu sur sept jours](docs/science/validation/transient/b13/pointes/campagne/stock/grilles.md#une-semaine-continue)
prend **37,25 s** sur un passage. Ces résultats supposent la table GERG
isotherme et les 29 stations en dérivation. Ils excluent la recherche
des consignes et ne mesurent aucun rapport de vitesse avec SIMONE.

Sur [GasLib-582 avec compression](docs/science/validation/planning/actif40/README.md),
les trois calculs de 48 h demandent chacun entre 176 et 187 s pour
l’intégration et l’écriture, hors initialisation et audit. Cette mesure
partielle ne suffit pas à vérifier le délai de la commande complète.

![La recharge réduit le déficit de stock mais aussi la marge disponible sous la pression maximale](docs/assets/stock-semaine.svg)

**Sur le banc de calcul**, les mesures isolent la simulation du reste du processus.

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
[Protocole, durées et erreurs](docs/science/validation/transient/b13/pointes/campagne/README.md) · [Contrôle des minima](docs/science/validation/transient/b13/pointes/minima.md).

Le [témoin connecté de 4 197 nœuds](docs/science/validation/transient/replication/interconnexion.md) vérifie séparément
un réseau synthétique sans frottement. Il ne prédit pas le temps de GasLib-4197.

**Séries antérieures à pas inchangé.**

Le 21 décembre, sur **GasLib-135**, la [comparaison du contrôle de Courant](docs/science/validation/benchmarks/d14-full-networks/courant.md)
donne **10,369 s en médiane** pour une journée calme, contre 10,276 s
pour la version précédente mesurée dans les mêmes conditions. Le gain
de temps sur la journée reste incertain. Aucun des
vingt essais du nouveau moteur ne tient la cible interne de 2 s. Les 29
stations sont en dérivation forcée. La vitesse relative à SIMONE reste inconnue.

Les deux mesures du 20 décembre ci-dessous portent sur des périmètres différents.

| Cas de 24 h | Temps médian | Ce que couvre la mesure |
|---|---:|---|
| GasLib-135, demande en hausse de 0,01 % à midi | 9,858 s | Simulation seule, deux fils, pas maximal de 300 s, cinq essais |
| Triangle de trois conduites | 30,287 ms | Processus complet, un fil, pas de 180 s, vingt essais |

[Mesures, conditions et limites](docs/science/validation/benchmarks/d14-full-networks/bilan-20-decembre.md)
· [Comparaison aux courbes de SIMONE](docs/science/validation/transient/osiadacz_triangle/simone.md)

**Contrôle de performance du 20 décembre 2026.** Sur la [vérification GitHub n° 135](https://github.com/Improba/gazflow/actions/runs/50678457844),
les tests Docker et les cas de validation passent. Le contrôle de performance
échoue sur une des 54 comparaisons à chaque tentative. L’opération qui dépasse
le seuil de 20 % change entre les deux passages, à sources de calcul identiques.
La [vérification suivante, n° 136](https://github.com/Improba/gazflow/actions/runs/50687717130/job/156407552038),
passe les 54 comparaisons sur le même moteur. La hausse maximale est de 2,7 %.

<details>
<summary>Quels gains a-t-on mesurés entre versions de GazFlow ?</summary>

![Sur GasLib-135, la médiane passe de 11,026 à 9,766 secondes et le 95e centile de 11,487 à 10,072 secondes. La cible interne est de 2 secondes.](docs/assets/temps-gaslib135.svg)

Sur GasLib-135, lors d’une première campagne, le réemploi des calculs de conduite fait passer la durée
médiane de **11,026 à 9,766 s** pour 24 h simulées, soit une baisse
de **11,4 %** à sorties identiques. Aucun des 20 essais de la nouvelle
version ne passe sous 2 s. Les 29 stations sont en dérivation forcée.
Le graphique compare **deux versions de GazFlow**. Il manque un chronométrage
de SIMONE dans les mêmes conditions pour comparer leur vitesse.

Lors d’une [seconde campagne](docs/science/validation/benchmarks/d14-full-networks/residus-compacts-mesures.md), le moteur évite
de réécrire les dérivées pendant la recherche du pas de Newton. Sur la même
journée, la médiane passe de **10,666 à 10,134 s**. Le nouveau moteur
est plus rapide dans 15 des 20 paires. La charge du poste partagé varie
entre campagnes. Comparer les versions au sein de chaque campagne.

</details>

**Une sortie par heure suffit-elle ?** Sur une [pointe de demande de 1 %](docs/science/validation/transient/b13/pointes/README.md),
le stock simulé à 21 h 38 min 45 s descend **139,64 kg sous le plus bas des deux
relevés horaires**. Pour vérifier une marge de stock, examiner aussi les instants
entre les deux relevés.

![Stock simulé entre 21 h et 22 h sur GasLib-135, relevé toutes les 75 secondes.](docs/assets/stock-horaire.svg)

[Comparaison appariée du réemploi](docs/science/validation/benchmarks/d14-full-networks/reemploi.md) · [Comparaisons publiques](docs/science/validation/benchmarks/reperes-publics.md) · [Limites du modèle](docs/science/limitations.md)

**Quel pas de calcul choisir ?** Sur la [pointe de 10 %](docs/science/validation/transient/b13/pointes/raffinement.md),
avec le minimum demandé ramené à 15 s, le doublement de pas respecte
les critères horaires avec un plafond de 30 minutes. À une heure, l’écart
de stock atteint **11,61 kg** pour une limite de 10 kg face au calcul à
37,5 s. Le maillage influence lui aussi le stock. Ces résultats valent
pour le scénario testé avec les 29 stations en dérivation.

## Documentation

- [Dossier scientifique](docs/science/README.md) et [matrice de validation](docs/science/validation/README.md)
- [Guide des études](docs/parcours.md) et [origine des illustrations](docs/assets/README.md)
- [Architecture et API REST](docs/architecture/api-v2.md) et [contrat OpenAPI](docs/contracts/openapi-v2.yaml)
- [Import cartographique](docs/architecture/cartographic-import.md) et [tables CSV](docs/architecture/import-tables.md)
- [Plan du noyau v2](docs/plans/plan-noyau-v2.md) et [archives du noyau 0.2.x](docs/archive/v1/README.md)

<details>
<summary>Développement et vérification complète</summary>

Le workspace Rust contient `gazflow-core` pour les calculs, `gazflow-io` pour les formats, `gazflow-study` pour préparer et exécuter les études transitoires à commandes fixées et `gazflow-server` pour l’API Axum. L’interface utilise Vue, Quasar et Cesium. Les commandes Cargo et npm se lancent dans les conteneurs. Les mesures de performance, y compris les cas hors budget, font partie de la validation. [Procédures de test](docs/testing/README.md) · [Numérique et performances](docs/science/model/07-numerics.md)

L’image serveur installe IPOPT et active `nlp-ipopt` pour NoVa, la capacité et N-1.

```bash
./scripts/fetch-import-corpus.sh
./scripts/fetch_test_corpus.sh
./scripts/ci.sh
./scripts/validation.sh validation
```

</details>

## Licence

Le code est publié sous la [GazFlow Public License v1.0](LICENSE). Son utilisation non commerciale par les particuliers et le monde académique est gratuite. Toute entreprise ou organisation doit obtenir une licence commerciale. [Licences et conditions](LICENSING.md) · [Licence commerciale](COMMERCIAL-LICENSE.md)
