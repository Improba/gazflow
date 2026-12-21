# Quelles décisions tiennent après une panne ou un changement de consigne ?

Le 21 décembre 2026, GazFlow dispose de **22 témoins reproductibles pour
23 usages publics**. L’usage R21, la rupture d’une conduite sur un réseau,
reste ouvert. Sur les 54 lots ayant une première implémentation, **B13, B14,
C10, C12, D02 et E08** restent partiels. Aucune des quatre familles
n’a passé sa recette de remplacement de SIMONE.

[Registre des 23 usages](parite-donnees-publiques.md) · [Première campagne](six-chantiers.md) · [Modèle scientifique](../science/README.md) · [Limites](../science/limitations.md)

[Derniers résultats sur le transport, le comptage et les ondes](#mesures-complémentaires)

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
  enfreintes et la cible interactive reste hors de portée sur ce cas.
