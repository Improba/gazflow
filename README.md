# GazFlow

**Simuler un réseau de gaz et vérifier si les débits demandés peuvent être livrés.**
GazFlow `1.0.0-rc` calcule les pressions, les débits et la masse de gaz contenue
dans les conduites. On peut étudier un point de fonctionnement, suivre une
journée ou comparer deux stratégies de compression.

[Démarrer](#installation-et-vérification) · [Fonctionnalités](docs/fonctionnalites.md) · [Première étude](docs/quickstart.md) · [Choisir une étude](docs/parcours.md) · [Dossier scientifique](docs/science/README.md) · [Résultats et limites](docs/science/validation/README.md)

[Stockage transitoire](#stockage-transitoire-des-conduites) · [Comparaison avec SIMONE](#comparaison-avec-simone) · [Temps de calcul](#temps-de-calcul-sur-une-journée) · [Ligne de commande](#calculer-sans-navigateur)

## Positionnement

GazFlow sert aux **études hors ligne** sur des conduites intactes, en gaz
monophasique et en régime subsonique. La simulation ne qualifie ni la
conduite en temps réel ni une décision de sécurité. Pour interpréter une
marge, vérifier la référence de pression, la demande réellement servie
et le stock restant en fin de journée.

### Stockage transitoire des conduites

Le transitoire emploie par défaut une seule loi de stockage, sans option à
activer (depuis le 24 décembre 2026, et en thermique couplée depuis le 25). La température du gaz suit la
compression ou la détente, adiabatique sur une manœuvre rapide, puis revient
vers celle de la paroi en un temps d’échange calculé : de l’ordre de la
minute en écoulement et de plusieurs minutes au repos pour un DN500 à
70 bar. Une fermeture brusque se propage donc à la célérité adiabatique,
plus rapide que l’isotherme de 20 % à 40 bar et de 32 % à 100 bar pour le
méthane, et la surpression suit `ρ c Δv`. Une rampe de plusieurs heures
reste à 0,03 % du calcul isotherme. Avec la thermique couplée, la même
relaxation suit l’échange du modèle thermique de l’étude. Les lois
`isothermal` et `isentropic` (hors thermique couplée) restent disponibles
dans `model_options.pipe_storage`, et l’estampille du résultat nomme la loi
employée.

Limites documentées : la capacité thermique de la paroi d’acier n’est
représentée que par le modèle radial de la thermique couplée. Ailleurs, la
paroi reste à la température de référence et le modèle efface, entre la
minute et l’heure, de l’ordre du tiers de l’écart que garderait le gaz réel.
La convection libre du gaz au repos n’est connue qu’à un facteur deux près.
[Équations, essais et coût](docs/science/model/02-pipe.md#stockage-à-relaxation-thermique) · [Limites du modèle](docs/science/limitations.md)

La plupart des résultats transitoires sur réseau cités dans ce document
datent d’avant ce changement et ont été calculés en stockage isotherme.
Chaque fiche indique sa loi ou porte une note datée. Les études isolées (cuve, tube d’azote, réservoir)
ont leurs propres hypothèses thermiques.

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

### Sans Docker, sur un poste

L’[application de bureau](deployment/README.md#application-de-bureau) installe
le même moteur, IPOPT compris, et la même interface sous Linux et Windows. Le
même document décrit le [déploiement sur un serveur](deployment/README.md#serveur-web)
et le réglage du [nombre de threads](deployment/README.md#nombre-de-threads).

## Études et interface

### Quelle étude choisir ?

| Votre question | Parcours | Résultat à examiner |
|---|---|---|
| Que se passe-t-il si un ouvrage manque ? | [Indisponibilités N-1 et capacité](docs/parcours.md#vérifier-une-livraison) | Sorties desservies, limites actives et cas sans solution vérifiée |
| À quelle heure la pression descend-elle le plus bas ? | [Journée avec compression](docs/quickstart.md#contrôler-une-journée-avec-compression) | Courbe du nœud, instant du minimum et pas de temps |
| Quel plan retenir pour demain ? | [Plan de transport J/J+1](docs/quickstart.md#préparer-et-comparer-deux-jours-de-transport) | Demande servie, état de départ, stock final et écart de coût à service et stock comparables |
| Quand une onde atteint-elle un capteur ? | [Tube isolé en azote](docs/quickstart.md#suivre-une-onde-de-détente-en-tube-isolé) | Arrivée directe, écho, baisse de pression et écart à l’expérience |
| Quand la cuve atteint-elle une pression donnée ? | [Décharge de cuve](docs/quickstart.md#comparer-deux-décharges-de-cuve) | Sensibilité au refroidissement et masse évacuée |
| Où placer un incident dans un exercice ? | [Préparation du tracé](docs/quickstart.md#préparer-un-exercice-de-rupture) | Sens, point kilométrique, diamètre et révision du réseau, sans simulation d’accident |
| Un débit suspect signale-t-il une perte ? | [Relève après interruption](docs/quickstart.md#vérifier-une-relève-après-interruption) | Tronçon, disponibilité du bilan, heure de réception et nature du signal |
| Comment conserver une étude reproductible ? | [Import, révisions et archives](docs/quickstart.md#6-importer-modifier-et-archiver) | Révision du réseau, hypothèses, commandes et identifiant du calcul |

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

**Peut-on respecter les limites publiées de GasLib-4197 ?** Le
[nouveau réglage par secteurs](docs/science/validation/transient/c05/secteurs54/README.md)
ramène les écarts de **39 à 0 en stationnaire** pour les nominations
1590 et 2476. Après [fermeture de trois ouvrages sans débit](docs/science/validation/transient/c05/isolement55/README.md),
les deux journées de 24 h respectent pressions et débits aux fins de pas
et restituent leur stock. Les limites tiennent aussi avec des
[pas quatre fois plus courts](docs/science/validation/transient/c05/pas55/README.md),
et l'écart dû au pas baisse à chaque raffinement
[hors des tronçons isolés par une vanne](docs/science/validation/transient/c05/composition56/README.md).
Débits et composition du gaz sont résolus ensemble, avec un contrôle par des
[solutions exactes](docs/science/validation/transient/couplage56/README.md). La demande reste synthétique, sans comparaison
à des mesures ou à SIMONE.

La [planification avec changements de régime](docs/science/validation/planning/regimes54/README.md)
compare les programmes à des dates communes. Un bilan dépassait le seuil
de 100 µg. En [reportant le défaut de chaque pas sur le suivant](docs/science/validation/planning/report55/README.md),
il passe de 103,74 à 0,85 µg avec le même seuil. Les deux programmes sont
désormais classés, avec le même résultat sur les grilles à 100 et 90 s.
Une [décision reprise à 6 h](docs/science/validation/planning/matin55/README.md)
après un report de demande est confirmée par le calcul de la journée, en
relaxation thermique comme en stockage isotherme, et ne change pas
[quand l'état de 6 h est estimé](docs/science/validation/planning/estime56/README.md).
L'écart de stock entre suites à minuit pèse au plus un dixième de la marge
de décision. Les prix et la demande restent fictifs.

**Peut-on garder le réglage de la veille ?** Sur le [réseau modifié à 4 197 nœuds](docs/science/validation/transient/c05/nomination50/README.md),
les trois nouvelles nominations convergent en faisant varier les débits
par étapes. Au départ, elles enfreignent encore **6, 2 et 19 limites**
de l’étude. Pour la plus proche, réduire la pression de 0,15 bar à la
source 11 supprime les six dépassements initiaux. Les 39 limites
modifiées pour construire ce banc restent distinctes des données publiées.

Le [contrôle des mélanges](docs/science/validation/transient/c05/melange50/README.md)
résout désormais 16 points de fonctionnement sur 16, contre 10 auparavant.
Quand une boucle n’a qu’une seule alimentation et aucune injection interne,
la composition peut être déterminée même si l’apport est trop petit pour
être distingué de la recirculation par addition numérique. Sur ces
16 points, 15 respectent les limites d’étude au départ. Le dernier
présente six pressions trop faibles.

Sur les 24 h de la nomination 1590, le calcul renforcé tient le seuil du
bilan de masse en **194 s** sur deux cœurs, mais le réseau cède encore
**2,45 tonnes**. Une correction de la consigne à minuit restitue le stock
à moins de 1 kg près lors d’un [nouveau calcul de 185 s](docs/science/validation/transient/c05/nomination50/README.md#précision-et-reconstitution-du-stock).
Le [rejeu avec somme compensée](docs/science/validation/planning/bilan52/README.md)
prend **196 s** et reproduit le stock et les pressions aux 324 fins de pas.
Ce banc historique conserve 39 limites modifiées. Les durées excluent la
préparation et la recherche de consigne.
Le graphique montre le programme initial avant correction finale.

![Pressions aux sorties et variation du stock sur le 4197 modifié](docs/science/validation/transient/c05/nomination50/pression.svg)

### Calculer sans navigateur

Pour un régime **Stationnaire**, saisir la pression de référence, les
débits et les commandes des stations. Pour une **Nomination**, choisir
la demande à vérifier. Sur un catalogue local compatible, ouvrir
**Calcul en ligne de commande** et télécharger `calcul.json`.

Le [formulaire stationnaire](docs/quickstart.md#calculer-un-régime-stationnaire)
accepte les options explicites de stockage et de couplage des transitoires.
Pour retrouver les choix d’une ancienne étude, utiliser son
[dossier de rejeu](docs/contracts/study-v1/README.md#lecture-des-versions-antérieures).

Depuis `back/`, avec le binaire installé et les données du même réseau,
lancer une étude sans démarrer le serveur.

```bash
gazflow-back run calcul.json > resultat.json
```

[Essayer directement les exemples Docker, compiler le moteur et lire les codes de sortie](docs/quickstart.md#calculer-en-ligne-de-commande).
La commande `run` couvre le stationnaire, les nominations avec IPOPT et le
transitoire par lot. Pour une [cuve isolée](docs/quickstart.md#comparer-deux-décharges-de-cuve),
utiliser `gazflow-back vessel cuve.json`. Pour le [tube d’azote](docs/science/validation/transient/e06/tube49/README.md),
utiliser `gazflow-back tube tube.json`. Pour [reprendre une relève](docs/quickstart.md#vérifier-une-relève-après-interruption),
utiliser `replay-shift` avec son journal SQLite.
Les études protégées et les révisions en base passent par le serveur.

Pour [rétablir automatiquement le stock à l’horizon](docs/quickstart.md#rétablir-le-stock-par-les-consignes-des-sources),
lancer `gazflow-back stock case.json > stock.json` avec le
[fichier autonome à deux sources](docs/science/validation/planning/stock59/case.json).
La commande ajuste les rampes autorisées puis rejoue les consignes sur un
pas plus fin. Elle vise le stock initial ou une masse choisie en kg.
Vérifier `accepted` avant de réutiliser le programme, notamment après une
révision de la demande.

Pour vérifier si une limite résiste aux changements de pas, de température
et de loi de stockage, lancer [l'audit hors ligne des marges de pression](docs/science/validation/planning/fiabilite57/README.md).
Le rapport conserve les scénarios refusés et précise les deux cas qui déterminent l'enveloppe.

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

### Quelle quantité de gaz reste-t-il à minuit ?

Sur [GasLib-582 avec compression](docs/science/validation/planning/replan49/README.md),
la dernière mesure parvient à 0 h 05. Pour décider à minuit, on doit donc
s’en tenir aux données antérieures. Dans le premier scénario, corriger la
pression d’un seul régulateur améliore les pressions cachées mais aggrave
l’erreur de stock. Elle passe de **1 070 à 1 840 kg**.

En utilisant deux pressions et le soutirage, sans arrondir les consignes,
l’erreur descend à **10,5 kg**. Dans un second scénario où les perturbations
sont inversées, elle passe de **742 à 65,3 kg**. Ces deux essais simulés
ne suffisent pas à établir la précision sur un réseau réel.

**Quel programme coûte le moins cher demain ?** Le résultat dépend du
tarif et de l’heure de la pointe. Sur la première journée simulée, la
hausse de consigne économise **37,74 €** à prix fixe. Avec une majoration
de 0,02 €/kg de 3 h à 9 h, le maintien économise **2,81 €**. Le calcul
compare deux programmes, avec des tarifs fictifs.

Le [raffinement de Newton](docs/science/validation/planning/newton50/README.md)
permet de vérifier les bilans de ces deux plans quand on demande une
tolérance de continuité proche de la précision machine. Les réglages
par défaut restent inchangés. Le [contrôle du lendemain](docs/science/validation/planning/replan50/README.md)
sépare le calcul de prévision, par pas de 300 s, et celui des réalisations
simulées, avec un pas visé de 150 s. Sur le premier profil, les trois
tarifs testés à l’avance donnent le même choix qu’en prévision. En décalant
la pointe de 6 h à 9 h sans changer la masse demandée sur la courbe
continue, le régulateur 6 change de mode. La [somme compensée des débits](docs/science/validation/planning/bilan52/README.md)
ramène le défaut de bilan du maintien sous les 100 µg du banc. Les 578 pas
acceptés ne coïncident toujours pas avec les 576 dates attendues. **Le banc
ne recommande aucun des deux plans sur ce second profil.**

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

**Si le support du journal est perdu**, la [sauvegarde](docs/testing/reprise49/README.md)
contient les 24 premières actions. En transférant aussi les 38 suivantes
avant la panne, le [secours](docs/testing/reprise50/README.md) retrouve
les **30 reçus** à l’identique, dans l’ordre et sans doublon. Le banc
utilise une requête simulée complète et plusieurs conteneurs sur un même
hôte. La quatrième alerte reste absente après la reprise. En cas
d’[arrêt pendant le transfert](docs/testing/reprise50/interruption.md),
le secours refuse tout fragment sans marque de fin. Sur trois des quatre
coupures simulées, il faut retrouver le primaire pour terminer le transfert.

[Rejouer les sept scénarios initiaux](docs/testing/surveillance42/README.md) · [Comprendre le bilan de masse](docs/science/model/12-offline-estimation.md#vérifier-une-livraison-avec-un-volume-tampon)

**Si le primaire disparaît définitivement**, la [reprise progressive](docs/testing/reprise54/README.md)
retrouve les 24 actions confirmées sur un volume distinct. Les deux
suivantes, copiées sans confirmation, sont rejouées. À la fin du scénario,
les 30 reçus sont présents une seule fois. L’essai utilise un seul hôte
et une série connue à l’avance. Il reste à le refaire entre deux sites
indépendants alimentés en direct.

### Peut-on remplacer deux débits manquants par des pressions ?

Sur un [maillage simulé](docs/science/validation/estimation54/README.md),
le nouvel estimateur retrouve deux injections simultanément à **8 des 12
instants** auparavant refusés. L’erreur moyenne sur les 16 valeurs retrouvées
est de 0,020 kg/s. Les quatre refus restants signalent une pression tardive,
suspecte, moyennée ou contradictoire. Cette option de la bibliothèque Rust
exige un manomètre utilisable à la référence et sur chaque nœud concerné.

### Que faire si les mesures arrivent en retard ?

**La commande de référence reste inchangée.** Deux essais sur des
périodes distinctes de 2023 ont vérifié au total **204 288 émissions**.
Sur la première période, le recalage réduit l’erreur dans 13 cas avec
interruption sur 14. Il satisfait tous les critères dans 11 cas sur 28, contre 14
pour la méthode précédente.

<details>
<summary>Comparer les méthodes, les périodes et les erreurs aux pointes</summary>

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
pour conclure.

</details>

### Jusqu’à quand le réservoir peut-il fournir 7,5 kg/s ?

Sur un [essai de cuve simulé](docs/science/validation/transient/regulation46/README.md),
la réserve atteint son minimum entre 4,308989 et 4,309231 s. Le dernier
instant servi sur la grille, 4,3125 s, dépasse déjà ce seuil. On peut
étudier le repli prévu à 4 s. La marge calculée suppose une baisse
instantanée du soutirage, sans retard de mesure.

Sur les [deux essais après réduction du débit](docs/science/validation/transient/regulation47/README.md),
le service tient pendant les 16 secondes simulées. La seconde ouverture de
vanne est datée jusqu’à 42,3 ms trop tard par le moteur à 256 mailles.

**Que se passe-t-il si le repli arrive en retard ?** Dans le
[cas A](docs/science/validation/transient/regulation49/README.md), un retard
de 400 ms sur la réduction du soutirage laisse encore du gaz à 16 s.
La cuve atteint pourtant son minimum entre 16,148 et 16,174 s.
La seconde ouverture de la vanne intervient trop tard pour garantir le service.

### Quelle différence fait la température pendant une décharge ?

Dans **Étude transitoire → Décharge de cuve**, lancer l’exemple de 50 L
d’air. La pression de 1,5 bar absolu est atteinte en **19,83 s** sans
apport de chaleur et en **24,17 s** à température constante. À 21 s,
le curseur montre la différence. [Rejouer le fichier avec la CLI](docs/quickstart.md#comparer-deux-décharges-de-cuve) · [Équations et mesures](docs/science/validation/transient/e06/cuve/etude/README.md).

Cocher **Ajouter l’échange thermique fini** et saisir **20 W/K**.
La paroi reste à 298,15 K. Le gaz se refroidit puis se réchauffe.
La cible est atteinte en **24,37 s**, un peu après le cas isotherme.
Les deux premières courbes ne donnent donc pas une fourchette garantie.
[Comparer aux 96 lectures sur deux autres cuves](docs/science/validation/transient/e06/cuve/echange53/README.md).

![Décharge de 50 L avec trois hypothèses thermiques et lecture à 21 secondes](docs/assets/cuve-echange.png)

Dans le réseau, un autre effet compte. Un lot de gaz peut toucher plusieurs
mailles de paroi. GazFlow [calcule ensemble ces échanges](docs/science/validation/transient/paroi53/README.md).
Entre deux parois symétriques à 290 et 310 K, le lot reste à 300 K
quel que soit le sens de description de la conduite.

### Quand l’onde revient-elle à la coupure ?

Dans **Étude transitoire → Onde de détente en tube isolé**, charger les
capteurs SINTEF, puis **Calculer la détente**. Le modèle suppose de
l’azote parfait au repos dans un tube droit à deux fonds fermés.
La coupure instantanée crée deux sorties. Le calcul s’arrête au premier
retour de l’onde à l’une des sorties, à **310,60 ms** sur cet exemple.

![Quatre capteurs de l’essai d’azote, baisse de pression calculée et mesurée au dernier instant](docs/assets/tube-azote.png)

À cet instant, la pression calculée au capteur PT215 a baissé de
**35,56 bar**. La baisse mesurée vaut **20,13 bar**. Cet écart limite
l’usage du modèle idéal à l’étude de la propagation. Le calcul n’est
pas applicable à une rupture sur le réseau du formulaire.

La ligne **Acier** donne **20,82 bar** à PT215. Elle provient d’un
[calcul séparé en azote réel](docs/science/validation/transient/e06/tube49/paroi/README.md).
Sur les 189 points après le retour théorique au capteur, l’erreur absolue
moyenne vaut 10,13 bar avec le modèle idéal, 2,63 bar avec l’azote réel
et le frottement, puis **0,46 bar** en ajoutant les échanges thermiques
avec l’acier. Ces résultats précalculés concernent un seul essai.

[Comparer les 16 capteurs hors ligne et exporter en CSV](docs/science/validation/transient/e06/tube49/mesures/README.md#ouvrir-le-rapport-hors-ligne) · [Reproduire l’étude](docs/quickstart.md#suivre-une-onde-de-détente-en-tube-isolé) · [Équations et bilan de masse](docs/science/validation/transient/e06/tube49/README.md) · [Résultats aux 16 capteurs](docs/science/validation/transient/e06/tube49/mesures/README.md)

### Que peut-on préparer pour un exercice de rupture ?

La [fiche d’exercice](docs/quickstart.md#préparer-un-exercice-de-rupture)
situe l’incident sur un tracé orienté. Elle conserve l’ouverture et la
contre-pression sans créer de scénario hydraulique. Les [retours d’onde
sur cinq bancs d’air](docs/science/validation/transient/e06/retours47/README.md)
montrent encore des désaccords de période et d’amplitude. Le moteur refuse la simulation de rupture en conduite.

Sur un [banc d’air comprimé à vingt branches](docs/science/validation/transient/e06/branches50/README.md),
le calcul indépendant situe **13 franchissements sur 24** dans la marge
de lecture du graphique. Les 11 autres sont trop précoces. À la plus petite
ouverture, la baisse de 17 % atteint la dernière branche à 8,29 s dans le
calcul, contre environ 9,32 s sur le relevé. Avec [une autre hypothèse
sur la section de sortie](docs/science/validation/transient/e06/branches51/README.md),
le délai passe à 9,87 s et seuls 12 des 24 délais sont dans la marge.
En reprenant la section initiale avec un [échange qui dépend du débit](docs/science/validation/transient/e06/branches53/README.md),
le délai atteint 11,08 s. Les 24 passages sont trop tardifs. Cette loi
reste limitée au banc de recherche.

![Fiche d’exercice avec tracé orienté, position de l’ouverture et diamètre local](docs/assets/exercice-rupture.png)

[Exercice corrigé sur les échos de pression](docs/science/validation/transient/e06/retours47/exercice.md) · [Écarts aux mesures et domaine de validité](docs/science/validation/transient/e06/README.md)

### Que changent les dérivations lors d’une rupture ?

Le [banc de recherche à 51,3 bar](docs/science/validation/transient/e06/ramifie54/README.md)
compare deux côtés d’une rupture de méthane à stock initial égal. À
310,6 millisecondes, le côté à trois piquages a rejeté **44,9 g de plus**
que le tube droit, même si son débit est alors inférieur. Le résultat
reste à confronter à un essai ramifié haute pression. Le moteur de réseau
maintient son refus des accidents.

![Débit et masse rejetée à chaque lèvre pour un tube droit et un côté à trois piquages](docs/science/validation/transient/e06/ramifie54/courbes.svg)

### Peut-on prévoir les hydrates dans un mélange ?

Le [modèle expérimental méthane et CO₂](docs/science/validation/hydrates-e08/melanges54/README.md)
réduit certaines erreurs de pression de dissociation, mais les augmente
sur deux séries. L’outil garde donc la réponse **indéterminée** pour
le risque d’hydrates de ces mélanges.

## Comparaison avec SIMONE

Au 22 décembre 2026, le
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
| F2 · Planifier et dimensionner | 5 sur 5 | [Classement sensible au tarif, prix fictifs](docs/science/validation/planning/report55/README.md) |
| F3 · Observer et prévoir | 4 sur 4 | [12 pertes sur 70 sans alarme](docs/testing/surveillance47/README.md) |
| F4 · Étudier des phénomènes particuliers | 7 sur 8 | [Rupture sur réseau ramifié hors domaine](docs/science/validation/transient/e06/README.md) |

Le [plan de travail sur données publiques](docs/plans/parite-donnees-publiques.md)
relie les 23 usages à leurs preuves et aux contrôles manquants.
Les [essais complémentaires](docs/plans/essais-reprise.md) reprennent
les [six décisions d’ingénierie](docs/plans/six-chantiers.md) avec de
nouvelles pannes, commandes et mesures.

## Temps de calcul sur une journée

### Résultats du 27 décembre 2026

Sur [GasLib-135 avec Newton Auto](docs/science/model/newton60.md#comparaison-du-27-décembre-2026),
les 80 paires mesurées reproduisent les trajectoires et les bilans de la
référence. Le gain médian varie de **13,27 à 14,81 %** selon le stockage
et l’estimateur d’erreur. Avec la relaxation thermique et l’estimateur
par doublement, la médiane passe de 13,900 à 12,062 s. L’objectif de 2 s reste
ouvert. Auto s’applique par défaut aux étages TR-BDF2 admissibles à gaz
fixe avec table GERG. Le calcul avec transport des mélanges conserve
la méthode de référence.

Sur [GasLib-4197, nomination 1590](docs/science/validation/transient/c05/pilotage60/README.md#contrôle-croisé-sans-nouvelle-correction),
le pilote règle la pression finale d’une source. Avec la même consigne
et 120 conduites affinées, une journée demande **1 169 s à pas maximal
de 75 s** et **1 556 s à 37,5 s**. Les déficits de stock correspondants
sont de 0,042 et 0,809 kg. Ces durées isolées excluent la recherche
de la consigne. Elles dépassent l’objectif de 300 s par journée.

Le [pilote avec reprise à 23 h](docs/science/validation/transient/c05/reprise62/README.md)
retrouve les huit journées du réglage à classes uniformes. Les deux
contrôles à froid exécutés simultanément ramènent la durée totale observée
à **37 min 38 s** avec le transport révisé. À pas fin, le déficit final
est de 0,760 kg. La [sélection automatique des conduites](docs/science/validation/transient/c05/calcul66/README.md)
est évaluée séparément sur les nominations 1590 et 2476. L'écart maximal
aux pressions horaires à classes fines est de 2,16 Pa sur ces deux essais.

La [matrice de validation](docs/science/validation/README.md#lots-61-à-66)
précise les hypothèses, les seuils et les limites de ces comparaisons numériques.

### Chronométrages antérieurs à Newton Auto

| Réseau et scénario | Temps médian | Périmètre du chronométrage |
|---|---:|---|
| [GasLib-135, pointe de 10 % et recharge](docs/science/validation/transient/b13/pointes/campagne/stock/grilles.md) | 6,48 s | Commande avec table GERG isotherme, 29 stations en dérivation et pas resserrés après les changements de pente |
| [GasLib-582, deux programmes du lendemain](docs/science/validation/planning/cache42/README.md) | 6,66 s et 6,20 s | Intégration de chaque plan avec cache, hors préparation |
| [GasLib-4197, 39 limites modifiées](docs/science/validation/transient/c05/stabilite46/README.md) | 144,51 s à deux threads et 140,95 s à quatre | Commande du banc, amorce déjà préparée, lecture et écriture comprises |

Note du 25 décembre 2026 : ces temps ont été mesurés en stockage isotherme
des conduites et les trois lignes ci-dessus n'ont pas été rechronométrées.
Avec la relaxation thermique, devenue la loi par défaut, la journée D14 de
GasLib-135 passe de 8,1 s à 12,2 s sur le même poste, soit 1,5 fois
([coût mesuré](docs/science/model/02-pipe.md#stockage-à-relaxation-thermique)).
Sur le réseau de 4 197 nœuds (équation d’état directe, sans table), une journée à pas de 300 s a pris 295 s avec la relaxation contre 304 s en stockage isotherme, sur un seul passage le 25 décembre 2026 : aucun surcoût mesuré.

Dans les quatre essais historiques à 39 limites modifiées sur GasLib-4197,
chaque journée se termine en moins de cinq minutes.
Les 325 observations concordent. Les 38 plafonds de pression d’origine
et le minimum de débit du régulateur restent enfreints. Ce temps ne couvre
ni la recherche de consignes ni la préparation de l’amorce.

Les [54 comparaisons de la révision `1c341f2`](docs/science/validation/benchmarks/performances-22-decembre.md)
respectent le seuil de hausse de 20 % alors en vigueur face à `410eb55`.
Sur les douze calculs stationnaires GasLib, la hausse maximale atteint 2,3 %.
Ces essais ne mesurent pas la vitesse relative à SIMONE.
La CI mesure désormais la base et la tête en quatre tours alternés. Elle
bloque une pull request si la hausse médiane d’un banc dépasse 25 %, sur
au moins trois tours sur quatre au-delà de 10 % et de plus de 10 ns, ou si
la moyenne géométrique des rapports de tous les bancs dépasse 1,10. Sur `main`, elle rapporte
sans bloquer ([règle et reproduction](docs/testing/README.md#validation-scientifique-et-performances)).

[Résultats détaillés par campagne](docs/science/validation/benchmarks/performances-22-decembre.md#journées-simulées) · [Comparaison aux courbes de SIMONE](docs/science/validation/transient/osiadacz_triangle/simone.md)

<details>
<summary>Chronométrages historiques du 20 et du 21 décembre 2026</summary>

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

- [Fonctionnalités et modes d’usage](docs/fonctionnalites.md) et [sources des données et des modèles](docs/sources.md)
- [Dossier scientifique](docs/science/README.md) et [matrice de validation](docs/science/validation/README.md)
- [Guide des études](docs/parcours.md) et [origine des illustrations](docs/assets/README.md)
- [Architecture et API REST](docs/architecture/api-v2.md) et [contrat OpenAPI](docs/contracts/openapi-v2.yaml)
- [Import cartographique](docs/architecture/cartographic-import.md) et [tables CSV](docs/architecture/import-tables.md)
- [Plan du noyau v2](docs/plans/plan-noyau-v2.md) et [archives du noyau 0.2.x](docs/archive/v1/README.md)

<details>
<summary>Développement et vérification complète</summary>

Le workspace Rust contient `gazflow-core` pour les calculs, `gazflow-io` pour les formats, `gazflow-study` pour préparer et exécuter les études et `gazflow-server` pour l’API Axum. L’interface utilise Vue, Quasar et Cesium. Les commandes Cargo et npm se lancent dans les conteneurs. Les mesures de performance, y compris les cas hors budget, font partie de la validation. [Procédures de test](docs/testing/README.md) · [Numérique et performances](docs/science/model/07-numerics.md)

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
