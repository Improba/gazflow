# Quelles décisions tiennent après une panne ou un changement de consigne ?

Au 22 décembre 2026, GazFlow compte **22 parcours reproductibles sur 23 usages**.
On peut refaire ces essais sur leurs témoins, y compris les refus. Certains
restent limités à un banc. R21, la rupture d’une conduite sur un réseau,
reste ouvert. Sur les 54 lots ayant une première implémentation, **B13, B14,
C10, C12, D02 et E08** restent partiels. Aucune des quatre familles
n’a passé sa recette de remplacement de SIMONE.

[Registre des 23 usages](parite-donnees-publiques.md) · [Première campagne](six-chantiers.md) · [Modèle scientifique](../science/README.md) · [Limites](../science/limitations.md)

[Derniers contrôles de fiabilité](#mesures-pour-la-prochaine-décision) · [Essais précédents](#mesures-complémentaires)

## Preuves encore attendues

| Usage | Essai complémentaire du 22 décembre | Ce qui reste à établir |
|---|---|---|
| R05 | [Deux retards, 24 s](../science/validation/transient/regulation49/README.md). Avec le seul repli retardé de 400 ms, le cas A satisfait la demande à 16 s puis atteint son minimum avant 16,174 s. | Délais réels de mesure et d’action, courbe de la vanne et débit sur le réseau. |
| B14 | [Deux précisions sur le 11](../science/validation/transient/b14/precision50/README.md). Le soutien de pression seul en pointe laisse un déficit de 26 544 Pa aux deux précisions. | Autres conditions initiales et disponibilité du soutien de vitesse. |
| R08 | [Autres nominations du 4197](../science/validation/transient/c05/nomination50/README.md). Les débits sont atteints par continuation, avec 6, 2 et 19 limites encore dépassées au départ. Sur 1590, le réglage de la source 11 et la précision renforcée permettent de satisfaire les critères de pression et de bilan du banc. La dernière consigne restitue le stock. Avec les [bornes publiées](../science/validation/transient/c05/isolement55/README.md), 1590 et 2476 passent sur 24 h aux fins de pas. | Décisions et limites d’origine. Séparer tout réglage consécutif aux résultats du test de transfert. |
| R11 et R13 | [Rejeu du lendemain](../science/validation/planning/replan50/README.md). Les deux reprises sur le moteur intégré reproduisent les choix historiques. La confrontation à 150 s confirme les choix sur le profil initial aux trois tarifs déclarés. La pointe décalée modifie les modes et les horloges malgré le [bilan corrigé](../science/validation/planning/bilan52/README.md). Le classement est refusé. Avec des [dates communes](../science/validation/planning/regimes54/README.md), il le restait pour un défaut de masse de 103,74 µg. Le [report de ce défaut](../science/validation/planning/report55/README.md) le ramène à 0,85 µg et le classement passe sur deux grilles. Une [décision à 6 h](../science/validation/planning/matin55/README.md) après un report de pointe était confirmée par la réalisation simulée en stockage isotherme, y compris [depuis un état estimé](../science/validation/planning/estime56/README.md) ; recalculée en relaxation thermique le 25 décembre 2026, la comparaison est refusée, les suites ne finissant pas avec le même stock ramené à la température de référence. | Demande indépendante, paramètres du gaz, décision en cours de journée avec un état estimé. |
| C12 | Le [raffinement du moteur](../science/validation/planning/newton50/README.md) préserve les modes et les empreintes des 24 pas synthétiques par défaut. | Transfert à d’autres stations et mesures du surcoût à charge identique. |
| R15 | [Perte du support après transfert](../testing/reprise50/README.md). Les 62 actions sont restaurées, dont 38 exportées séparément. [Trois arrêts avant la marque](../testing/reprise50/interruption.md) imposent un nouvel export. | Perte définitive du primaire en cours de transfert, collecte en continu et basculement entre sites. |
| R21 | [Décharge d’air](../science/validation/transient/e06/branches50/README.md). Les neuf dates du petit orifice arrivent trop tôt à 0,80 et [trop tard à 0,62](../science/validation/transient/e06/branches51/README.md). Avec la [loi dépendant du débit](../science/validation/transient/e06/branches53/README.md), les 24 dates arrivent trop tard. | Décharge à deux lèvres, ouverture enregistrée et mesures simultanées aux tés. |
| R23 | [Mélanges de méthane et de CO₂](../science/validation/hydrates-e08/melanges50/README.md). Le modèle simplifié surestime la pression sur 29 des 29 mélanges d’une même isotherme avec les pressions pures mesurées. | Validation sur d’autres compositions et avec rosée réelle. |

## Décisions du 22 décembre

| Question | Ce que l’on peut conclure |
|---|---|
| Le stockage suffit-il après repli ? | [Deux cas synthétiques de 16 s](../science/validation/transient/regulation47/README.md) permettent le service après réduction. L’instant de la seconde ouverture reste trop tardif sur la grille. |
| Peut-on exploiter les débits sans index ? | Sur [35 scénarios](../testing/surveillance47/README.md), les 12 pertes sans alarme produisent un écart à examiner. Un défaut partagé des instruments donne deux faux écarts. |
| Faut-il corriger les prévisions ? | Distinguer les [interruptions simulées](../testing/prevoir47.md) du [retard connu à l’émission](../testing/prevoir47b.md). Le recalage de janvier à mars 2023 satisfait les critères dans 11 cas sur 28. Le déclenchement sur retard d’octobre à décembre 2023 en satisfait 4 sur 28. Aucun remplacement retenu. |
| Quand une cuve atteint-elle la cible ? | Dans l’[exemple de 50 L](../science/validation/transient/e06/cuve/etude/README.md), le cas à 20 W/K atteint la cible en 24,37 s, après les deux références à 19,83 et 24,17 s. |
| Peut-on déjà simuler une rupture ? | On peut [préparer le tracé et l’orifice](../science/validation/transient/e06/README.md#préparer-le-tracé-dun-exercice). Les [réflexions](../science/validation/transient/e06/retours47/README.md) restent imparfaitement reproduites même en air à petite amplitude. |

## 1. Que vaut le plan du lendemain quand la nuit a changé ?

Sur [GasLib-582](../science/validation/planning/replan42/README.md),
conserver l’état de 21 h surestime le stock de minuit de 770 kg. Le rejeu
retrouve les 72 pas en 13,55 s à partir d’une sauvegarde exacte et de trois
pressions simulées. La dernière mesure arrondie aurait suffi ici. Le début
de rampe, la forme de la commande et la grille de consigne sont connus.

Les deux simulations initiales du lendemain prennent 129 et 159 s et livrent la même
masse aux 129 sorties, dont 24 actives. Relever la consigne économise 37,74 €
au tarif fixe. Avec une majoration de 0,02 €/kg de 3 à 9 h, la maintenir
économise 2,81 €. Ces prix fictifs départagent deux programmes. Ils
n’établissent pas un optimum. L’estimation et les deux scénarios en série
prennent 301,85 s, hors initialisation. Une décision soumise à la règle de
fraîcheur de 60 s de D08 exigerait un état actualisé avec ces durées initiales.

**Après optimisation.** Sur le [banc de reprise](../science/validation/planning/cache42/README.md),
les deux intégrations de J2 prennent 6,66 et 6,20 s en médiane avec
les mêmes lignes de résultats. Le temps médian des trois intégrations en série vaut 15,73 s. L’accélération repose sur la répétition
exacte des pressions. Le temps de bout en bout, acquisition et contrôle
inclus, reste à mesurer avant de statuer sur la fraîcheur de la décision.

## 2. Peut-on reprendre la surveillance et faire confiance à la prévision ?

- **Transmission.** Après redémarrage, le [journal local](../testing/surveillance42/README.md)
  conserve 30 messages sur 30. Trois pertes sur quatre sont localisées avec
  les stocks redondants. La quatrième reste masquée par la panne de calcul.
  Sur un scénario distinct un biais partagé provoque encore deux fausses alertes
  consécutives. [Ouvrir les résultats](../quickstart.md#vérifier-une-relève-après-interruption).
- **Prévision.** Les [deux campagnes ODRÉ](../testing/prevoir42.md) totalisent
  40 992 émissions. Le premier modèle ne franchit pas les critères des 28 cas,
  avec deux séries presque dépourvues de cibles. Le choix en ligne entre
  persistance, veille et semaine améliore l’erreur moyenne dans 21 des 28 cas
  d’une période distincte. Seuls trois passent tous les contrôles. Les
  quatorze cas avec perte de mesures échouent. Conserver les références simples
  dans les comparaisons.

## 3. Combien de temps peut-on maintenir la pointe ?

Avec une [vanne à course finie](../science/validation/transient/regulation42/README.md),
chaque grille refuse les deux pointes maintenues. Réduire la
demande permet de livrer respectivement 68 et 66 kg en seize secondes. Dans
l’essai réservé, le minimum est atteint vers 4,31 s si la pointe persiste.
Le dernier pas accepté peut dépasser l’instant de contact de référence.
Il ne constitue pas une garantie d’autonomie.

## 4. Peut-on tenir les pressions sur 4 197 nœuds ?

La [première répartition des apports](../science/validation/transient/c05/pilotage42/README.md)
réduit le déficit maximal de stock de 556 à 267 tonnes. Elle termine avec
179 tonnes de plus qu’au départ. Le calcul demande 620 s et laisse 178 fins
de pas sur 386 hors pression, même avec les limites modifiées. Les 38 plafonds
nodaux et la borne de débit d’origine restent incompatibles avec ce pilotage.

Le meilleur essai active la source 10 et règle la pression de la source 11.
La journée complète dure **409,59 s**. Le calcul passe de 212 fins de pas
hors pression sur 302 dans la référence à **zéro sur 325** dans les limites
de l’étude. Le déficit de stock atteint 170 tonnes en cours de journée.
L’écart final passe de +316 224 kg à **+2,10 kg** sur un stock de départ
de 34 323 546 kg. La reprise isolée depuis 23 h annonçait moins d’un gramme.
Elle commence par un pas de 300 s, contre 229,78 s dans le calcul continu.
Retenir le rejeu continu pour la décision.

Ce stock supplémentaire correspond à la différence entre les entrées et les
sorties. Le défaut de conservation interne vaut 8,12 × 10⁻⁸ kg. La distinction
est importante pour juger de la recharge. La première vérification par les totaux
publiés dépasse 10⁻⁷ kg à 77 fins de pas, dont la dernière. Après
[correction de la somme des stocks](../science/validation/transient/c05/pilotage42/README.md#stock-publié),
il n’y a plus de dépassement sur les 325 fins de pas. Le défaut final
recomposé vaut +8,01 × 10⁻⁸ kg. La variation de stock reste de +2,10 kg.
Les pressions, débits et bilans internes enregistrés restent identiques.
Le rejeu corrigé a pris 252,94 s lors d’une mesure isolée. Aucun résultat n’établit que les
deux sources sont disponibles sur site, que les limites d’origine sont
satisfaites ou que la pression reste admissible entre les instants observés.

**Transport des mélanges.** Sur [deux instantanés de 150 s](../science/validation/transient/c05/lu42/README.md),
les durées médianes de transport diminuent de 16,5 % et 22,8 % sur dix
paires. Le solveur conserve la factorisation du mélange tant que les débits
et les nœuds alimentés restent inchangés. Cette optimisation a été évaluée
séparément après la journée de 409,59 s. Le [rejeu complet](../science/validation/transient/c05/pilotage42/README.md#seconde-mesure-de-la-journée)
prend 356,91 s à résultats identiques sur les sorties enregistrées.
Deux passages sur une machine partagée ne permettent pas d’isoler l’effet
de cette modification sur l’ensemble de la journée.

## 5. Peut-on déduire la rosée et étendre le diagnostic d’hydrates ?

Deux [essais complémentaires](../science/validation/hydrates-e08/rosee42/README.md)
sur le méthane donnent des températures de rosée calculées trop basses de
3,08 et 4,03 K. Dans le premier cas la substitution inverse le diagnostic
de condensation sur une plage simulée de 2,74 K. Les essais de mélanges
montrent également pourquoi la limite du méthane pur ne se transpose pas.
Conserver la rosée fournie et les exclusions du produit.

## 6. Le modèle de détente reproduit-il aussi les températures ?

Avec l’azote à 2 048 cellules, l’[écart moyen absolu de température](../science/validation/transient/e06/detente/experience42/README.md)
après arrivée passe de 27,90 K sans échange à 14,01 K avec une paroi d’acier
de capacité finie. La paroi à température imposée donne 12,31 K. Ces valeurs
supposent une réponse instantanée des capteurs. Le meilleur accord en pression
ne garantit donc pas le meilleur accord thermique. Sur une expérience distincte
en air pulsé, l’échange de chaleur calculé est trop faible sous les hypothèses
de lecture. Cette confrontation ne valide pas les réflexions d’onde dans un
réseau ramifié. Le moteur continue à refuser la rupture.

## Mesures complémentaires

- **Prévoir pendant une panne.** Sur [39 648 prévisions ODRÉ](../testing/prevoir45.md)
  en janvier et février 2022, la méthode de secours passe 12 cas sur 28,
  contre 7 pour le repli précédent. Elle améliore l’erreur absolue moyenne
  pendant les interruptions dans dix comparaisons sur quatorze, mais
  seulement deux des quatorze cas avec interruptions passent tous les
  critères. Conserver cette variante en expérimentation.
- **Comprendre une alerte.** Quand ils sont réellement indépendants,
  les [index de masse](../testing/surveillance45/README.md) écartent
  seize minutes de fausse alerte dans huit scénarios. Ils laissent
  davantage de minutes indéterminées. Sur les six pannes ciblant les
  index, les douze pertes échappent au contrôle.
- **Interpréter une onde réfléchie.** Deux [bancs pneumatiques](../science/validation/transient/e06/ondes45/README.md)
  et un [essai du moteur](../science/validation/transient/e06/ondes45/moteur/README.md)
  permettent de confronter la réponse après plusieurs réflexions.
  Après deux périodes, les excursions mesurées gardent 51 à 56 % de leur
  amplitude initiale. La grille la plus fine avec frottement quasi
  stationnaire en conserve environ 69 à 101 %. Les capteurs, le régime
  et la géométrie diffèrent du réseau de rupture.
- **Accélérer la journée de 4 197 nœuds.** Le [parcours ordonné des colonnes](../science/validation/transient/c05/colonnes45/README.md#journée-pilotée)
  ramène les durées de 252,09 à 186,34 s et de 267,78 à 153,08 s sur deux paires.
  Les 325 fins de pas sont identiques. Les 39 limites d’origine restent
  enfreintes. Ces durées historiques ne couvrent que l’intégration.

## Mesures pour la prochaine décision

- **Relire une décision de pression.** L’[annexe Tables](../architecture/import-tables.md#transmettre-les-minima-de-pression-revus)
  conserve les six interprétations de GasLib-39 après échange du dossier.
  La vérification ne confirme ni l’auteur ni le sens voulu par le fournisseur.
- **Avant quel instant réduire le débit de la cuve ?** Sur le [cas B à 7,5 kg/s](../science/validation/transient/regulation46/README.md),
  le dernier instant servi excède le contact continu d’au moins 3,269 ms.
  Le repli à 4 s précède ce contact d’au moins 308,989 ms. Ce résultat suppose
  un repli instantané et s’arrête avant l’influence de la vanne sur la cuve.
- **Identifier une période sans bilan.** Sur [35 scénarios](../testing/surveillance46/README.md),
  les 700 messages arrivent, dont 70 après 60 s. Les douze pertes manquées sur
  panne ciblée coïncident avec un bilan indisponible. Le premier signal de cette
  indisponibilité arrive 67 ou 127 s après le début physique de la perte.
  La nouvelle vue sépare ces lacunes de la détection des pertes.
- **Anticiper une coupure de mesures.** Sur [mars et avril 2022](../testing/prevoir46.md),
  le secours entraîné sur des retards simulés ne satisfait les critères que
  pour un cas sur 28. Pendant les pertes de données, la couverture progresse
  au prix d’intervalles souvent plus larges.
- **Expliquer l’amortissement.** La [diffusion visqueuse et thermique](../science/validation/transient/e06/ondes46/README.md)
  donne des rapports compatibles avec les quatre plages de lecture des
  oscillogrammes. Le choix du cycle et les conditions d’entrée restent incertains.
  Les calculs portent sur deux réseaux d’air et de faibles perturbations.
- **Tester le raccord.** Les [onze fenêtres de pression](../science/validation/transient/e06/te46/README.md)
  ne permettent pas de choisir entre les deux lois de premier saut.
  Au retour sur le bras court, le signe distingue les terminaisons ouverte et fermée.
- **Vérifier le calcul parallèle.** Sur [quatre commandes](../science/validation/transient/c05/stabilite46/README.md),
  les 325 observations concordent hors durées et mémoire. La commande avec
  amorce préparée prend en médiane 144,51 s à deux threads et 140,95 s à quatre.
  Le maximum vaut 144,97 s. Les deux paires de comparaison du transport complet
  ralentissent de 8,35 % et 1,06 % pendant l’intégration.
- **Trouver le coût dominant.** Sur le [4 197 instrumenté](../science/validation/transient/c05/profil46/README.md),
  le transport consomme 138,18 s sur 183,30 s. Les 20 rejets coûtent 8,62 s,
  transport compris. Les économies possibles sur les rejets seuls sont limitées.
