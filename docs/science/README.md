# Modèle scientifique de GazFlow v2

[Lots 61 à 66](../plans/calculs-61-66.md) · [Temps et composition](model/raffinement61.md) · [Parcours thermique](model/demarrage61.md) · [Transport et parallélisme](model/transport63.md) · [Stock à 23 h](validation/transient/c05/reprise62/README.md) · [Comparaisons GasLib](validation/transient/c05/calcul66/README.md) · [Réseau en Y et laboratoire](validation/transient/independant66/README.md)

[Qualification du lot 60](../plans/qualification-60.md) · [Raffinement et stock sur GasLib-4197](validation/transient/c05/pilotage60/README.md) · [Politique de Newton](model/newton60.md) · [Démarrage thermique](model/demarrage60.md) · [Pilote de rejeux externes](model/stock60.md)

[Calcul et pilotage](../plans/calcul-pilotage-59.md) · [Raffinement temporel](model/fenetre59.md) · [Sensibilité des mélanges](model/sensibilite59.md) · [Newton Auto](model/newton59.md) · [Sol multicouche](model/radial59.md) · [Mise en service](model/demarrage59.md) · [Restitution du stock](model/pilotage59.md)

[Calcul et validation du 26 décembre](validation/README.md#calcul-et-validation-du-26-décembre-2026) · [Plan des six chantiers](../plans/calcul-validation-26.md)

[Accueil](../../README.md) · [Première étude](../quickstart.md) · [Matrice de validation](validation/README.md) · [Limites du modèle](limitations.md)

## Résultats du 23 décembre 2026

Les [réglages sur 4 197 nœuds](validation/transient/c05/secteurs54/README.md)
respectent les limites stationnaires sur deux nominations. Avec
[trois ouvrages sans débit fermés](validation/transient/c05/isolement55/README.md),
les deux journées de 24 h les respectent aussi aux fins de pas, y compris
avec des [pas quatre fois plus courts](validation/transient/c05/pas55/README.md).
Débits et composition du gaz sont désormais
[résolus ensemble](validation/transient/couplage56/README.md) par défaut, ce qui
[réduit l'erreur due au pas de temps](validation/transient/c05/composition56/README.md).
Un programme peut être [revu à 6 h](validation/planning/matin55/README.md)
après un report de demande, même [depuis un état estimé](validation/planning/estime56/README.md),
en relaxation thermique comme en isotherme. La
[comparaison avec bascules de régime](validation/planning/regimes54/README.md)
passe tous ses contrôles depuis le [report du défaut de masse](validation/planning/report55/README.md).
Les études de
[rupture ramifiée](validation/transient/e06/ramifie54/README.md),
[reconstruction de mesures](validation/estimation54/README.md),
[mélanges hydratables](validation/hydrates-e08/melanges54/README.md) et
[reprise après perte du primaire](../testing/reprise54/README.md)
détaillent les vérifications et les limites expérimentales.

## Principes

**À quelle question le calcul répond-il ?** Une étude stationnaire recherche
un état compatible avec les entrées, les sorties et les commandes. Une étude
transitoire part d’un état initial et suit l’évolution du réseau. Même si
la pression de départ convient, le gaz disponible dans les conduites peut
diminuer au cours de la journée. Il faut donc vérifier la trajectoire et
le stock final pour savoir si l’on pourrait recommencer le lendemain.

Ce dossier décrit le moteur v2 documenté au **22 décembre 2026**. Chaque
banc conserve sa révision, ses données et son protocole. Les chiffres
ci-dessous proviennent de plusieurs campagnes. Le
[registre des usages](../plans/plan-implementation-simone.md#registre-des-23-usages)
suit les décisions de remplacement de SIMONE séparément. On compte
**22 parcours reproductibles sur 23 usages**. Certains restent limités
à un banc ou concluent à un refus. La [montée en charge sur motifs indépendants](validation/transient/replication/README.md)
et [la prévision sur série périodique](../testing/observation-prevision-r12.md)
sont comprises dans ce total. La [physique des accidents](validation/transient/e06/README.md)
reste sans témoin complet. Voir les [écarts par usage](../plans/ecarts-simone.md).
Aucune des quatre familles ne satisfait tous les critères de remplacement.
Le [plan sur données publiques](../plans/parite-donnees-publiques.md) précise
les essais déjà réalisés et les preuves encore nécessaires pour chaque usage.

## Quels réglages peut-on réutiliser ?

| Question | Épreuve et conclusion |
|---|---|
| La continuité dépend-elle des tolérances ? | Le [raffinement final](validation/planning/newton50/README.md) est conditionnel. Les 24 sorties synthétiques par défaut gardent leurs empreintes. Sur [GasLib-11](validation/transient/b14/precision50/README.md), le défaut de bilan diminue en nominal et augmente légèrement en pointe soutenue. Le manque de pression de 26 544 Pa subsiste en pointe sans soutien de vitesse. |
| Le même pilotage fonctionne-t-il avec une autre demande ? | Sur le [4197 modifié](validation/transient/c05/nomination50/README.md), la continuation des débits permet de calculer les trois points, mais tous enfreignent les limites d’étude. Le point 1590 passe ensuite les contrôles de pression et de bilan après correction de la pression initiale et resserrement des tolérances. Récupérer le stock demande une commande supplémentaire à minuit. |
| Que faire si une boucle de mélange est presque stagnante ? | Le [calcul de la composition à entrée unique](validation/transient/c05/melange50/README.md) rétablit les six points refusés sur seize. Une valeur ancrée par un flux de l’ordre de l’arrondi ne renseigne pas sur le gaz réellement présent. |
| Les données du lendemain confirment-elles le choix annoncé ? | Le [banc J+1](validation/planning/replan50/README.md) conserve les prévisions à 300 s et recalcule les réalisations simulées à 150 s. Le profil initial confirme les trois choix préenregistrés. Avec une pointe décalée, les changements de mode modifient la grille. Le [contrôle des flux](validation/planning/bilan52/README.md) rétablit le bilan du maintien à états identiques. Le classement reste suspendu. |
| Une décharge en réseau est-elle vérifiée ? | Sur le [banc à vingt branches](validation/transient/e06/branches50/README.md), 11 dates sur 24 sont trop précoces en adiabatique. L’[essai de paroi](validation/transient/e06/branches50/thermique.md) change le sens de l’écart à faible ouverture. [Réduire la section effective](validation/transient/e06/branches51/README.md) rend les neuf délais du petit orifice trop longs. |
| Peut-on assimiler un mélange au méthane pur ? | Les [48 équilibres de mélange](validation/hydrates-e08/melanges50/README.md) restent hors du domaine E08. Avec une rosée synthétique et l’hypothèse méthane pur, 27 seraient classés au-dessus de la frontière. |

## Comment vérifier la décision entre deux relevés ?

- **Détente d’azote.** La [solution idéale en tube isolé](validation/transient/e06/tube49/README.md) de la CLI et de l’API conserve la masse de chaque côté. Sa confrontation à [16 capteurs](validation/transient/e06/tube49/mesures/README.md) révèle une surestimation des baisses après le retour théorique. Le [calcul Euler en azote réel](validation/transient/e06/tube49/paroi/README.md) sépare frottement et transfert thermique. Avec l’acier, le biais vaut +0,421 bar et l’erreur absolue moyenne 0,464 bar sur les 189 points concernés. Le navigateur expose quatre séries précalculées, sans étendre le domaine du moteur de réseau.
- **Reprise après perte du journal.** La [copie en service](../testing/reprise49/README.md) contient 24 actions. La [restauration après transfert complémentaire](../testing/reprise50/README.md) en retrouve 62 avec la même tête de journal et les mêmes reçus. Ces opérations supposent les entrées disponibles séparément.
- **Pression de cuve.** Comparer le [temps de passage de la cible](validation/transient/e06/cuve/etude/README.md) sans apport de chaleur, à température constante ou avec une conductance donnée. La CLI et le navigateur interrogent les mêmes équations. Une quadrature distincte vérifie 36 franchissements.
- **Stock et régulation.** Le [calcul continu après réduction de débit](validation/transient/regulation47/README.md) encadre la seconde ouverture de la vanne et le minimum de stock sur deux cas de 16 s. Avec [des retards distincts de mesure et de commande](validation/transient/regulation49/README.md), 22 scénarios sur 28 tiennent 24 s. Le franchissement tardif du minimum dans le cas A illustre le risque d’un horizon trop court.
- **Réflexion.** Sur [cinq réseaux d’air](validation/transient/e06/retours47/README.md), l’amplitude peut s’améliorer tandis que les délais restent en désaccord. L’[exercice corrigé](validation/transient/e06/retours47/exercice.md) montre quand le signal peut parvenir à un capteur. Le refus des accidents en conduite est maintenu.
- **Bilan indisponible.** Les [débits et stocks locaux](../testing/surveillance47/methode.md) peuvent signaler un déficit persistant à vérifier. Les biais partagés limitent son interprétation.
- **Reprise à minuit.** [Deux scénarios sur GasLib-582](validation/planning/replan49/README.md) comparent la persistance du stock de 21 h à une reconstruction depuis 18 h. Deux pressions et un soutirage réduisent l’erreur de stock, à 10,48 et 65,29 kg. Le contrôle utilise 566 pressions non observées. Les mesures de minuit reçues à 0 h 05 sont exclues de la décision.
- **Bilan sur 48 h.** Sur le moteur historique, le maintien dépasse 10⁻⁷ kg malgré des résidus faibles à chaque pas. La [décomposition par conduite](model/07-numerics.md#distinguer-une-erreur-de-somme-et-un-résidu-qui-se-répète) et le [premier rejeu corrigé](validation/planning/replan49/rapport_e.json) isolent un effet numérique. Le [rejeu intégré](validation/planning/replan50/README.md) reprend la même journée en contrôlant les modes et les bilans avant toute comparaison de coût.
- **Prévision en retard.** Distinguer une [mesure ancienne](../testing/prevoir47.md) et [l’absence de livraison à l’échéance](../testing/prevoir47b.md). Les cibles des périodes de coupure sont utilisées pour la notation après émission.

| Pour… | Commencer par… |
|---|---|
| Comprendre les entrées et le calcul | [Unités et frontières](#préparer-les-entrées), [équations et bilan](#du-débit-au-stock-de-gaz) |
| Vérifier une étude | [Résolution numérique](#vérifier-la-résolution-numérique), [critères et contre-exemples](#lire-les-preuves) |
| Situer GazFlow face à SIMONE | [Triangle et hydrogène](#comparaisons-avec-simone), [durée des calculs](#mesurer-les-performances) |
| Auditer un résultat | [Équations et fichiers sources](#des-équations-au-code), [reproduction](#reproduire-un-résultat) |

## Choisir une vérification

| Objet du contrôle | Essais et résultats |
|---|---|
| Que peut-on conclure sur les usages publics ? | [Derniers essais et limites](../plans/essais-reprise.md) · [Six décisions à éprouver](../plans/six-chantiers.md) |
| Les limites et les consignes sont-elles justifiées ? | [Pressions minimales et traçabilité](validation/nominations/gaslib39/README.md) · [Régulation en butée](validation/transient/manoeuvres40/README.md) · [Autonomie avant le premier retour](validation/transient/regulation46/README.md) |
| Le stock permet-il de poursuivre demain ? | [Vérifier le bilan de masse publié](validation/transient/c05/pilotage42/README.md#stock-publié) · [Reconstituer l’état de minuit](validation/planning/replan42/README.md) · [Coûts et stock sur 48 h](validation/planning/actif40/README.md) |
| Que coûte une journée sur le grand réseau ? | [Réseau de 4 197 nœuds](validation/transient/c05/echelle40/README.md) · [Transport des mélanges](validation/transient/c05/colonnes45/README.md) · [Coût du transport sur 4 197 nœuds](validation/transient/c05/profil46/README.md) · [Reproductibilité à deux et quatre threads](validation/transient/c05/stabilite46/README.md) |
| Les débits livrés sont-ils observables ? | [Vérifier une livraison](model/12-offline-estimation.md#vérifier-une-livraison-avec-un-volume-tampon) · [Index de masse](model/12-offline-estimation.md#index-de-masse) · [Disponibilité des bilans](model/12-offline-estimation.md#disponibilité-des-bilans-par-tronçon) · [Alarmes et observations](../testing/surveillance40.md) |
| Peut-on prévoir la demande si les relevés arrivent en retard ? | [Prévisions en cas de panne](../testing/prevoir45.md) · [Prévision en cas de retard](../testing/prevoir46.md) |
| Les ondes réfléchies ont-elles la bonne amplitude ? | [Première onde au raccord](validation/transient/e06/te46/README.md) · [Délais et retours d’onde mesurés](validation/transient/e06/ondes45/README.md) · [Amortissement acoustique et pertes thermiques](validation/transient/e06/ondes46/README.md) · [Confronter les échanges thermiques à des mesures](validation/transient/e06/detente/experience42/README.md) |

## Préparer les entrées

Le domaine de la simulation de réseau couvre des conduites intactes, un gaz
monophasique et un écoulement subsonique. Les essais autonomes sur une
fermeture, une détente rapide ou les hydrates ont leurs propres hypothèses.
Consulter les [exclusions physiques et numériques](limitations.md) avant
de choisir un scénario.

1. **Fixer la révision du réseau.** Contrôler longueurs, diamètres, rugosités,
   altitudes, sens des arcs, connexions, équipements en service et limites.
   Identifier les données importées et les décisions ajoutées à l’étude.
2. **Spécifier les frontières.** Distinguer une pression imposée d’une borne
   admissible, un débit imposé d’un débit à déterminer. Identifier la source
   qui équilibre le réseau. Si elle compense du combustible ou une variation
   de stock, son débit peut s’écarter de la nomination.
3. **Définir le gaz.** Fournir des fractions molaires normalisées et une
   température en kelvins. Dans le noyau, les valeurs par défaut sont
   GERG-2008, Colebrook-White, sans terme convectif, sans thermique couplée
   ni transport de qualité. Vérifier les [options effectives](model/00-conventions.md#options-sérialisées)
   dans le résultat, car les scénarios peuvent les remplacer.
4. **Dater la demande et les mesures.** Distinguer le temps physique écoulé,
   l’heure locale, le fuseau et l’instant de disponibilité de chaque donnée.
   Une [journée gazière](../testing/transient-timeline-b09.md) peut durer
   23, 24 ou 25 h.

| Grandeur | Convention du noyau | Piège courant |
|---|---|---|
| Pression | Pa absolus, 1 bar = 100 000 Pa | Ajouter la pression atmosphérique locale à une valeur relative en barg. |
| Débit | kg/s positifs de l’origine vers l’extrémité, injection nodale positive vers le réseau | Un signe négatif dans une conduite indique un écoulement inverse. |
| Volume de référence | `Q₀ = ṁ / ρ₀`, avec `ρ₀` à la composition et aux conditions déclarées | La référence GasLib est 273,15 K et 101 325 Pa. Un volume à 15 °C demande une conversion. |
| Énergie supérieure | Volume de référence multiplié par le pouvoir calorifique supérieur sur la même base | Intégrer sur les intervalles de mesure en tenant compte des changements de gaz et de conditions. |

[Conventions et conversions](model/00-conventions.md) · [Pouvoir calorifique et indice de Wobbe](model/calorific-iso6976.md) · [Comptage par intervalle](model/comptage-energie-e04.md)

## Du débit au stock de gaz

### Conduite et réseau

La loi d’état relie pression, température et composition à la masse volumique
`ρ`. En stationnaire, la perte de pression dépend entre autres du frottement,
du dénivelé et du sens du débit. La [loi de conduite](model/02-pipe.md)
précise la pression d’évaluation des propriétés et le résidu en Pa².
Aux jonctions, les débits entrants, sortants et les injections extérieures
doivent se compenser.

En transitoire, les deux extrémités d’une conduite peuvent avoir des débits
différents. Pour une [maille isotherme](model/02-pipe.md#maille-transitoire-isotherme)
de section `A`, de longueur `Δx` et de composition fixée, le noyau additionne
les masses de deux demi-volumes. Avec Euler implicite et les deux débits
orientés du port 1 vers le port 2, on obtient

```text
ρ₁ = ρ(p₁, T, composition)          ρ₂ = ρ(p₂, T, composition)
M = A Δx (ρ₁ + ρ₂) / 2                                    [kg]
F_masse = (Mⁿ⁺¹ − Mⁿ) / Δt + ṁ₂ⁿ⁺¹ − ṁ₁ⁿ⁺¹ = 0             [kg/s]
```

Ces relations décrivent la loi `pipe_storage: isothermal`. Par défaut, la
masse volumique de stockage est `ρ(p, T + θ)`, où l’écart de température `θ`
suit la compression puis relaxe vers la paroi : c’est le
[stockage à relaxation thermique](model/02-pipe.md#stockage-à-relaxation-thermique),
adiabatique pour une manœuvre rapide et isotherme pour une variation lente.

**Exemple de bilan.** Si 12 kg/s entrent et 10 kg/s sortent pendant 300 s,
la maille gagne 600 kg. Sur le réseau, les flux internes s’annulent dans
la somme. Pour contrôler le stock de gaz, ou *linepack*, comparer sa
variation aux entrées cumulées moins les livraisons et le combustible
prélevé sur le réseau. Ne compter chaque prélèvement qu’une fois.
Un bilan quotidien signé proche de zéro peut masquer deux défauts opposés.
Vérifier aussi les écarts locaux et le maximum par pas.

### Stations, température et composition

Une dérivation, une machine en service et un arrêt imposent des relations
différentes aux bornes d’une station. Examiner le mode actif, la consigne,
la limite atteinte, la puissance disponible et le combustible. Distinguer
une [enveloppe générique et une machine caractérisée](model/04-station-control.md#niveaux-de-modélisation).
Un réglage admissible dans la première peut être hors carte dans la seconde.

Lorsque le couplage est activé, le [bilan thermique](model/05b-transient-thermal-coupling.md)
et le [transport de composition](model/06a-transient-quality-coupling.md)
suivent aussi les échanges de chaleur et la progression des tranches de gaz.
Vérifier le sens des transferts en cas d’inversion et les bilans par constituant.
Deux programmes qui livrent le même volume peuvent fournir des énergies
différentes si les pouvoirs calorifiques diffèrent.

## Vérifier la résolution numérique

Le [solveur](model/07-numerics.md) assemble des résidus et leurs dérivées,
résout les systèmes linéaires creux et met à jour les inconnues par Newton.
Par défaut, le noyau utilise Euler implicite avec adaptation par doublement
du pas. TR-BDF2 est disponible à deux étages implicites. Les tolérances
numériques s’appliquent aux quantités définies par le solveur. Elles ne
fixent pas la précision des pressions sur le terrain.

| Étape | Contrôle à effectuer | Exemple documenté |
|---|---|---|
| Initialisation | Retrouver l’équilibre avant la première variation de commande. | [B14 et correction du contrôle à zéro](validation/transient/b14/equilibre-initial.md) |
| Intégration | Relever pas acceptés et rejetés, limites de pas et événements. Distinguer fréquence de sortie et pas interne. | [Restitution horaire sur 135 nœuds](validation/transient/b13/README.md) |
| Raffinement | Rejouer les mêmes commandes avec un pas et un maillage plus fins. Comparer aux instants communs et contrôler les extrema. | [Trois journées sur six grilles](validation/transient/b14/maillage11.md) |
| Conservation | Comparer le stock aux flux, les écarts locaux au cumul et chacun aux seuils annoncés. | [Bilan externe du 582](validation/nominations/c12-day582/README.md) |
| Service | Examiner toutes les bornes, la couverture des observations et les commandes permises. | [Une journée achevée avec des pressions hors limites](validation/transient/c05/README.md) |

Sur les 18 calculs de raffinement de GasLib-11, le plus grand écart entre
les deux grilles extrêmes est **13,43 Pa** aux instants communs. Il apparaît
à `entry03` dix minutes après le début de la pointe. La plus faible marge
observée, **5 750 Pa**, appartient à une autre journée, avec indisponibilité.
Ce test de sensibilité ne donne pas une borne d’erreur entre les pas.

## Comparaisons avec SIMONE

### Réseau triangulaire sur 24 h

Les [tracés publiés par Pambour et al.](validation/transient/osiadacz_triangle/protocol.md)
permettent de comparer sept séries à 49 instants, état initial compris.
Le cas de référence emploie Papay, Colebrook-White, une maille par conduite
et un pas imposé de 180 s avec TR-BDF2. Le calcul reçoit les entrées du problème indépendamment
des courbes utilisées pour le noter.

![Sur les 49 instants, les décomptes dans la précision de lecture sont 5 et 4 pour les pressions, 42 pour le débit entrant, 13, 12 et 49 pour les conduites, zéro pour le stock.](../assets/triangle-simone.svg)

[Agrandir le graphique](../assets/triangle-simone.svg)

La précision de lecture retenue vaut 0,01 bar, 0,3 Sm³/s ou 0,002 million
de Sm³ selon la grandeur. Les écarts maximaux atteignent **0,0583 bar** sur
les pressions et **0,787 Sm³/s** à la source. Le stock est plus faible à
chaque date, avec un écart maximal de **1,13 %**. Modifier uniquement les
paramètres pseudo-critiques du gaz ramène ce maximum à 0,24 % et inverse le
signe du biais. Les propriétés du gaz sont donc une source de sensibilité
à examiner avant d’attribuer l’écart au pas de temps.

[Tableau des biais, maxima et variantes](validation/transient/osiadacz_triangle/simone.md) · [Données et hypothèses](validation/transient/osiadacz_triangle/README.md)

### Hydrogène et données imposées

Sur [TransHyDE](validation/transhyde/README.md), les calculs de pression
utilisent le débit imposé et une résistance étalonnée par conduite. Le
contrôle du stock réutilise des conditions terminales. Cette expérience
ne démontre pas la prédiction autonome du réseau complet. Il manque, pour
une comparaison directe, des entrées entièrement spécifiées et des sorties
numériques homologues produites avec les deux moteurs.

## Lire les preuves

La [matrice de validation](validation/README.md) précise pour chaque cas
la référence, les seuils et les données de départ. Trois questions appellent
des preuves différentes.

### Le moteur calcule-t-il la loi annoncée ?

La [grille GERG-2008 du NIST](validation/cases/gerg-nist-grid/README.md)
croise sept compositions, sept pressions de 1 à 250 bar absolus et six
températures de 250 à 350 K. Les dix propriétés sur 294 états sont comparées
au C++ du NIST avec une tolérance relative de 10⁻⁶. Un essai distinct
d’inversion de densité sur 300 états conserve trois inversions locales de
pente. La [vérification du coefficient de Joule-Thomson](validation/cases/gerg-nist-grid/README.md#célérité-et-détente-à-enthalpie-constante)
utilise aussi 1 176 inversions d’enthalpie. L’accord entre implémentations
ne mesure pas l’écart au gaz réel.

### Que disent les mesures indépendantes ?

- Sur les [mélanges méthane-hydrogène](validation/h2-binary-thermophysics/README.md),
  62 masses volumiques sur 391 et 7 célérités sur 9 s’écartent des mesures
  de plus que l’incertitude élargie publiée. Ces incertitudes concernent les mesures.
- Sur [l’hydrogène pur](validation/h2-binary-thermophysics/detente-h2/README.md),
  le coefficient de Joule-Thomson a le signe observé sur les 84 états.
  L’écart absolu moyen vaut 0,00378 K/MPa. Dix-neuf écarts dépassent
  l’incertitude type.
- Sur la [détente d’azote à 5,13 MPa](validation/transient/e06/detente/paroi_reelle/README.md),
  le frottement ramène l’erreur absolue moyenne de 2,339 à 0,994 ms sur
  42 délais avec HEOS. La baisse de 15 bar prévue à PT213 manque dans
  les mesures. Avec [transfert thermique et paroi d’acier](validation/transient/e06/detente/thermique40/README.md),
  cette prévision erronée disparaît. L’erreur tombe à 0,352 ms sur le même
  tube. Le [prototype de rupture](validation/transient/e06/rupture40/README.md)
  étudie les réflexions sur un réseau différent en gaz parfait. Il ne
  bénéficie pas de cette comparaison expérimentale.
- Deux [séries de dissociation](validation/hydrates-e08/validation40/README.md)
  ajoutent 22 mesures compatibles dans le domaine, six dans des bandes
  exclues et neuf hors pression. Sur deux mesures de rosée distinctes,
  le prototype sous-estime la température de plus de 4 K.
- Pour les [hydrates de méthane](model/hydrates-e08.md), le diagnostic
  requiert le point de rosée local et son incertitude. La plage publiée de
  [Bukacek](validation/hydrates-e08/rosee/bukacek/README.md) commence à
  288,706 K, au-dessus du maximum du diagnostic, 284,01 K. Extrapoler cette
  corrélation ne fournirait pas la mesure manquante.

### Peut-on se fier au minimum de pression pendant une détente ?

Dans un tube sans frottement, la solution de référence prévoit une pression
constante à la sortie avant le retour de l’onde. En azote, le calcul
numérique peut créer un creux artificiel de 42 kPa. Une [moyenne de
cellule exacte](validation/transient/e06/detente/amorcage/ideal.md)
ne suffit pas à reconstruire la pression au bord.

![Azote sans frottement à 2 048 cellules. L’erreur initiale diminue avec l’amorce, les faibles baisses de pression sont moins bien datées.](../assets/detente-sonique.svg)

Une [amorce analytique](validation/transient/e06/detente/amorcage/raffinement-heos.md)
réduit ce creux à moins de 0,2 kPa. Sur les dix sondes où le calcul
prévoit une baisse de 2 bar, l’erreur absolue moyenne sur l’instant de
passage augmente de 21,33 à 34,95 µs. Ces erreurs sont mesurées contre
une solution mathématique. L’essai exclut le frottement, le temps réel
d’ouverture et les changements de phase. Le domaine du réseau reste inchangé.

Sur [deux essais au méthane et à l’argon](validation/transient/e06/detente/groves/README.md),
la forme réduite d’une détente idéale est confrontée à 53 lectures graphiques.
La normalisation utilise les sommets observés. Elle n’évalue ni les dates
de passage ni la condition à la rupture.

### Que change la vitesse d’une décharge ?

![Deux cuves d’air. Le modèle sans échange de chaleur suit mieux la décharge rapide. Pour la décharge lente, le calcul à température constante est plus proche des mesures.](../assets/decharge-cuves.svg)

Dans la [petite cuve](validation/transient/e06/cuve/README.md), l’air
se détend rapidement et se refroidit. Dans la grande, le col plus étroit
laisse davantage de temps à la chaleur pour entrer. GazFlow calcule les
deux [limites thermiques](model/blowdown-e06.md) et suit l’énergie
emportée par le gaz. Ce banc autonome ne simule pas de rupture de conduite.

Pour une [paroi à conductance finie](validation/transient/e06/cuve/echange53/README.md),
trois scénarios sont confrontés aux mêmes 96 lectures de pression.
Celui à 100 W/(m²·K) minimise l’erreur moyenne absolue des cinq courbes.
Celui à 10 W/(m²·K) rencontre le plus de rectangles d’incertitude publiés.
Ces observations ne suffisent pas à identifier le coefficient réel.
Sur le [réseau à vingt branches](validation/transient/e06/branches53/README.md),
une autre loi, fonction du débit local, retarde trop les 24 passages.

### Comment la paroi échange-t-elle avec plusieurs lots ?

Le [modèle radial des conduites](model/05b-transient-thermal-coupling.md)
fait évoluer ensemble les températures des lots et des mailles de paroi en
contact. Sur l’[essai de symétrie](validation/transient/paroi53/README.md),
le traitement successif des contacts introduisait un écart de 0,479 K en
600 s malgré un bilan global conservé. Le calcul simultané maintient le lot
à 300 K dans les deux orientations de la conduite.

### Le scénario rend-il le service attendu ?

| Question | Résultat et portée |
|---|---|
| La demande est-elle réalisable ? | [NoVa](model/08-nova.md) distingue un point rejoué, une infaisabilité prouvée et une recherche sans point vérifié. Les [nominations](validation/nominations/README.md) documentent le gaz, les commandes autorisées et la [lecture des marges dans le navigateur et la CLI](validation/nominations/README.md#lire-les-pressions-et-reproduire-le-calcul). |
| Une journée avec compression passe-t-elle sur GasLib-582 ? | Les [deux journées sur `cold_3104`](validation/nominations/c12-day582/README.md) passent avec un défaut cumulé du solveur maximal de 4,7221 × 10⁻⁸ kg. La source 28 équilibre le réseau. Le calcul transitoire porte sur 568 nœuds, les îlots sans stock sont vérifiés séparément. Ces résultats ne tranchent pas `mild_618`. |
| Peut-on retrouver le stock initial sur GasLib-4197 ? | Sur la [nomination 1590 en relaxation](validation/transient/c05/pilotage60/README.md#pression-de-fin-de-journée-à-classes-uniformes), le pilote augmente de 1 027,876 Pa la dernière consigne de pression de la source 11. À 37,5 s, le déficit final vaut 0,760 kg à classes uniformes et 0,809 kg avec 120 conduites affinées. La disponibilité réelle de cette pression reste à vérifier. |
| Quel effet a le regroupement des parcelles ? | À [commandes fixes](validation/transient/c05/pilotage60/README.md#front-de-composition-à-commandes-fixes), le raffinement de 120 conduites ramène l’écart maximal aux classes fines de 10,866 à 1,940 Pa à 37,5 s. Cette comparaison porte sur les pressions horaires. L’erreur entre les observations reste inconnue. |
| Que se passe-t-il sur le cas initial de GasLib-4197 ? | La [journée C05](validation/transient/c05/README.md) sans réduction atteint 24 h avec 701 pressions nodales hors limites à la fin. Le plafonnement à 256 parcelles par conduite interrompt le calcul avant 24 h. |
| Que change le réglage des commandes ? | Sur le [réseau modifié](validation/transient/c05/echelle40/README.md), 38 pressions et un débit restent incompatibles avec les limites d’origine. Même en élargissant ces limites au départ, deux pressions sont trop basses à 4 h 25. |
| Le stock est-il reconduit sur la variante ? | La [journée modifiée](validation/transient/c05/echelle40/journee.svg) finit à +316 t et présente des pressions hors limites à 212 des 302 fins de pas. |
| Une autre nomination du 4 197 suffirait-elle ? | Sous la lecture stricte des dérivations publiées, [2 859 départs stationnaires](../../scripts/r08-4197/nominations.md) sont exclus. En autorisant une baisse du stock local sur 24 h, le [bilan du secteur 110](../../scripts/r08-4197/inventory.md) en exclut 2 843 et en laisse 16 indécis. |
| La conservation tient-elle à grande échelle ? | Le [banc synthétique de 4 224 nœuds](validation/transient/replication/README.md) assemble 2 112 paires indépendantes. Après [correction numérique](model/07-numerics.md#précision-proche-de-larrondi), les 48 cas passent. Le défaut maximal par pas vaut 6,7812 × 10⁻⁹ kg pour une limite de 10⁻⁸ kg. Les [essais antérieurs](validation/transient/replication/echelles.md) sont conservés. |
| Un débit masqué est-il reconstructible ailleurs ? | Sur le [transfert H₂-SimNet](validation/series/h2-simnet-transfert/README.md), l’erreur absolue moyenne vaut 0,04043 kg/s sur 22 223 dates simulées. Le maximum de 1,173 kg/s dépasse le plafond de 0,5 kg/s malgré une couverture de 97,35 %. |

Sur une conduite, le [traitement optionnel des conflits](model/d02-fenetre-conflit.md)
compare les incertitudes de la fenêtre et de l’instantané. Le
[banc sur trois jours](../testing/observation-prevision-r12.md) combine
des capteurs masqués, un défaut de mesure, des interruptions et une
prévision à plusieurs horizons.

Pour l’estimation, séparer les observations utilisées pour le calage,
celles disponibles à l’instant de la décision et celles réservées à la
vérification. Contrôler l’[observabilité](model/estimation-d02-mesh.md)
avant d’interpréter un résidu faible. Dans un réseau passif, une conduite
peut appartenir à plusieurs boucles. L’[essai de reconstruction](../testing/estimation-d02-multiloop.md)
vérifie ensemble les pressions cachées, les débits et les cas où les
mesures ne permettent plus de publier un état. Comparer les protocoles sur
[gazoduc simulé](validation/series/h2-simnet-d02/physique/README.md) et
[réseau d’air comprimé](validation/series/eng2s-d02/README.md).

![Erreur de pression de 246 Pa en instantané contre 1 645 Pa au maintien. Erreur de débit de 0,0314 contre 0,2355 kg/s.](../assets/mesures-masquees.svg)

Dans le [test à deux boucles](validation/series/d02-dynamic/README.md),
le maintien consiste à reprendre l’estimation instantanée précédente.
La fenêtre réutilise jusqu’à dix minutes d’historique de pression.
Elle récupère deux instants de mesure perdus, au prix d’une erreur
légèrement supérieure en pression sur les dates communes. Ce résultat
dépend de la trajectoire simulée et des capteurs disponibles.

### Que montrent les essais de livraison et d’exploitation ?

* Sur le [rapport énergétique de Foothills](validation/comptage-e04/foothills/README.md), un décalage d’un jour des PCS améliore le cumul, mais fait échouer 15 des 16 rapprochements journaliers.
* Sur la [cascade à deux détendeurs](validation/distribution/e05/cascade/README.md), passer de 63 à 90 mm fait passer la marge de −185 à +50 Pa au même soutirage. La solution indépendante vérifie aussi le sens du débit dans la maille.
* En cas de perte de prévision, les [bilans indépendants](../testing/r14-inventaires.md) retrouvent trois pertes supplémentaires sur le banc. Une fausse alerte et un pire délai de 240 s subsistent.
* La vitesse constante du [racleur à air](validation/racleur-e02/README.md) prédit une arrivée tardive de 1,48 s. La [série sur les hydrates](validation/hydrates-e08/semenov/README.md) apporte six comparaisons supplémentaires dans le domaine. Les limites de chaque modèle restent distinctes.

### Le stock retrouvé à minuit suffit-il ?

La variation de masse sur une tranche est la masse finale moins la masse
initiale. Le défaut de conservation retranche encore le bilan intégré des
entrées et des sorties. Un défaut proche de zéro est donc compatible avec
un déstockage important. Le [tableau dans l’interface](../quickstart.md#vérifier-le-stock-du-lendemain)
joint aux variations de masse la différence de pression signée au nœud
où son amplitude est maximale, sur deux champs publiés.

Sur [GasLib-135](validation/transient/b13/pointes/campagne/stock/README.md),
le même profil répété sept fois perd 1 719 t. Le [pilotage journalier](validation/transient/b13/pointes/campagne/stock/pilotage/README.md)
estime la réponse à une impulsion, propage l’effet différé par un système
triangulaire et corrige les écarts après rejeu non linéaire. Les sept stocks
nocturnes restent à moins de 350 kg du départ sur le contrôle adaptatif à
900 s. À la fin, la pression à `sink_95` a pourtant baissé de 5,117 bar.
Le programme préserve la masse à cette tolérance pendant sept jours.
Il ne démontre pas un cycle périodique ni une gestion optimale de l’énergie.
La [deuxième semaine](validation/transient/b13/pointes/campagne/stock/quinzaine.md)
compare trois suites de commandes sans réinitialisation. Seule l’extrapolation
des trois derniers sommets tient les quatorze clôtures sur la demande prévue.
Une erreur de 0,1 point de pourcentage sur une pointe suffit à perdre ce résultat.
Une nouvelle projection et un ajustement des six jours restants restaurent la
masse dans la bande visée à partir de J9. Les huit premiers jours sont inchangés.

Sur [GasLib-582](validation/planning/decision38/README.md), les quantités
livrées à chaque client sont identiques aux dates contrôlées. Modifier
la pression d’aspiration change le combustible et décale une partie des
achats. Le classement économique dépend donc du tarif et de sa chronologie.
La fiche publie les refus de bilan, y compris au raffinement.

### Une meilleure moyenne protège-t-elle des pointes ?

Sur les [séries publiques ODRÉ](../testing/forecast-d03/variation-odre.md),
la correction horaire améliore la moyenne dans cinq des dix comparaisons,
mais aggrave l’erreur en pointe dans neuf. Chaque comparaison conserve
les mêmes heures pour les deux méthodes. La disponibilité des observations
reste une hypothèse. La variante reste expérimentale.

## Mesurer les performances

La [campagne du 27 décembre](validation/README.md#qualification-du-lot-60)
distingue trois mesures. Les [80 paires Newton](model/newton60.md#comparaison-du-27-décembre-2026)
comparent deux méthodes à réglages identiques. Les [journées sur 4 197 nœuds](validation/transient/c05/pilotage60/README.md)
font varier le pas et la finesse des classes de composition. Pour le
[démarrage thermique sur 20 s](model/demarrage60.md#résultats-à-20-s),
le suivi en flux seul réduit le pic de mémoire d’un facteur 54,6.
L’amortissement du pas réduit ensuite les rejets de 311 à 137.
Les durées thermiques proviennent d’un passage par variante.

Le [bilan du 22 décembre](validation/benchmarks/performances-22-decembre.md)
sépare les 54 mesures de la révision `1c341f2` des journées simulées lors
des campagnes antérieures. Le temps d’une résolution stationnaire,
l’intégration transitoire et la commande complète ne couvrent pas les
mêmes opérations. Pour chaque comparaison, relever aussi les conditions
de départ, le stock final et les limites modifiées.

**Reproductibilité sur grand réseau.** Pour une [journée pilotée](validation/transient/c05/stabilite46/README.md)
de 4 197 nœuds avec 39 limites modifiées, les quatre commandes sur
amorce préparée durent au plus 144,97 s. Les pressions, débits et bilans
exportés concordent aux 325 fins de pas avec deux et quatre threads.
Le défaut de masse maximal recomposé vaut 8,500 × 10⁻⁸ kg. La comparaison
sur poste partagé ne permet pas de choisir le nombre de threads pour
les autres réseaux. Les mesures d’intégration de l’optimisation du
transport sont défavorables sur deux paires malgré des gains sur banc.

**Réutilisation des états identiques.** Le [cache du mode direct](model/01-gas.md#réutiliser-une-évaluation-directe)
conserve les valeurs et dérivées de GERG, sans arrondir les pressions. Le
[banc à compression sur 582 nœuds](validation/planning/cache42/README.md)
compare tous les pas et l’état de redémarrage avec les mêmes commandes.
Le gain dépend de la répétition exacte des états.

**Temps utilisateur.** La [comparaison initiale du moteur local](validation/transient/b13/pointes/campagne/cli.md)
distingue GERG direct et table isotherme, à débits prescrits identiques.
Les médianes du processus avec table vont de 4,88 à 13,60 s. Une journée
convergée à 60 bar abs peut dépasser une borne. Les [variantes à 52 et 53 bar](validation/transient/b13/pointes/campagne/consigne.md)
vérifient les injections, la couverture et le stock avant toute décision.

Sur la [journée avec recharge](validation/transient/b13/pointes/campagne/stock/grilles.md),
le processus CLI avec table et pas fixe de 600 s prend 6,178 s en médiane.
Les maxima horaires face à 75 s sont de 14,37 Pa aux nœuds, 0,00263 kg/s
aux extrémités et 5,23 kg en stock. Le maximum de débit atteint cependant
0,0272 kg/s aux dates intermédiaires. Le [resserrement à chaque changement de pente](validation/transient/b13/pointes/campagne/stock/grilles.md#contrôler-aussi-les-intervalles)
le ramène à 0,00353 kg/s sur les 156 dates pour une médiane de 6,478 s.
Le contrôle sur sept jours utilise une référence à 150 s et couvre
1 092 dates communes, sans interpolation.

**Repère d’usage du 21 décembre.** Sur la journée calme GasLib-135 à 300 s,
la plage de 5 à 10 s vise la simulation. Une durée plus courte convient.
Les trois nouveaux essais donnent 9,593 à 10,065 s. Le seuil historique de 2 s
reste affiché dans les relevés. [Comparaison de quatre rampes](validation/transient/b13/pointes/campagne/README.md)
et [recalcul ciblé du minimum de stock](validation/transient/b13/pointes/minima.md) distinguent le temps de simulation,
le processus du banc, l’erreur horaire et l’effet des dates internes. Les critères
numériques restent inchangés. Le [contrôle nodal](model/07-numerics.md#pression-et-stock-en-fin-de-pas)
intervient avant réduction des sorties du service. Le [réseau de 4 197 nœuds](validation/transient/replication/interconnexion.md)
éprouve la conservation de masse avec échanges entre mailles sur un cas construit.

**Journée de référence.** Sur la [révision mesurée le 20 décembre](validation/benchmarks/d14-full-networks/bilan-20-decembre.md),
la simulation de GasLib-135 prend **9,858 s en médiane** sur cinq essais après chauffe,
sans chronométrage par phase. Aucun ne tient la cible interne de 2 s. Sur le
triangle, la médiane de **30,287 ms** couvre le processus entier, y compris
le démarrage et l’export. Ces durées répondent à deux questions différentes.

La [vérification GitHub n° 135](validation/benchmarks/d14-full-networks/bilan-20-decembre.md#contrôle-de-régression-github-du-20-décembre)
compare les versions opération par opération. Les deux passages dépassent le seuil
relatif de 20 % sur des opérations différentes. Les douze essais stationnaires
sur les réseaux GasLib restent sous ce seuil dans les deux séries.

### Comparaisons appariées entre versions

Le [banc à deux fils sur GasLib-135](validation/benchmarks/d14-full-networks/reemploi.md)
compare deux binaires instrumentés de GazFlow sur un poste partagé.
Les 29 stations sont en dérivation forcée. Chaque simulation couvre 24 h,
3 533 cellules et 288 pas acceptés, sans rejet. Les empreintes des sorties
échantillonnées et de l’état terminal concordent.

![Temps médians de simulation de 11,026 et 9,766 s, avec une cible interne de 2 s.](../assets/temps-gaslib135.svg)

Après une paire de chauffe écartée, les vingt paires favorisent le réemploi
des termes spatiaux. Le pic mémoire résident médian augmente de 1 182 Kio.
La médiane du **processus complet** passe de 11,942 à 10,655 s, import
et sérialisation compris. Pour changer de machine ou de scénario, consigner
le matériel, les quotas, le maillage, les commandes, les pas et les sorties,
puis refaire les mesures et contrôler les résultats physiques.

Une [nouvelle comparaison appariée](validation/benchmarks/d14-full-networks/residus-compacts-mesures.md)
mesure l’effet des [résidus compacts](validation/benchmarks/d14-full-networks/residus-compacts.md)
par rapport à `ff83678`. La simulation passe de 10,666 à 10,134 s en
médiane sur vingt paires. L’écart entre ces deux médianes est de −5,0 %.
La médiane des variations calculées paire par paire vaut −2,58 %.
Les empreintes concordent. Les durées absolues des deux campagnes
reflètent aussi la charge du poste.

Le [test de trois pointes de demande](validation/transient/b13/pointes/README.md) distingue le plafond du pas
interne, la fréquence de lecture et la durée du calcul. Sur la pointe de 1 %, les
deux estimateurs passent la comparaison aux heures communes. Une lecture horaire
du calcul fin manque pourtant un creux de stock de 139,64 kg. Sur la pointe de
10 %, les deux méthodes s’arrêtent à midi avec le plancher du banc fixé à 60 s.

Sur la journée calme, le [réemploi de la densité et de la célérité](validation/benchmarks/d14-full-networks/courant.md)
donne une médiane de 10,369 s contre 10,276 s pour la référence appariée du 21 décembre.
Les vingt passages du candidat dépassent 2 s.

Le [contrôle de raffinement](validation/transient/b13/pointes/raffinement.md)
reprend la pointe de 10 % et sépare trois effets. Le pas interne limite
l’erreur d’intégration, la fréquence de lecture détermine les écarts
que l’on observe et la longueur des mailles influe sur le stock. Avec
un minimum demandé de 15 s et le doublement, les plafonds de 300, 900
et 1 800 s passent les critères horaires. À 3 600 s, le bilan de masse
reste sous 1 g alors que le stock s’écarte de 11,61 kg de la référence
à 37,5 s. Les quatre calculs dépassent le budget de 2 s.
Entre mailles de 2 km et de 500 m au maximum, le stock diffère déjà
de 20,61 kg avant le premier pas. Sur la journée à 75 s, la variation
du stock diffère de 1,22 kg. Il faut donc vérifier le profil initial
avant d’attribuer l’écart de stock à l’intégration temporelle.

[Protocole du 135](validation/benchmarks/d14-full-networks/README.md) · [Optimisations antérieures](validation/benchmarks/d14-full-networks/optimisation-600bb6e.md) · [Un ou deux fils](validation/benchmarks/d14-full-networks/parallele.md) · [Banc du 582](validation/benchmarks/temoin-582/README.md) · [Repères publics et limites de comparaison](validation/benchmarks/reperes-publics.md)

## Des équations au code

| Phénomène ou méthode | Équations et conventions | Implantation |
|---|---|---|
| Stock et temps de tenue d’un réservoir isotherme | [Modèle de réservoir](model/11-reservoir.md) | [Calcul et franchissement](../../back/crates/gazflow-core/src/reservoir.rs) |
| Unités, pressions absolues, volumes aux conditions de référence | [Conventions](model/00-conventions.md) | [Types de grandeur et conversions](../../back/crates/gazflow-core/src/units.rs) |
| Composition molaire, densité, enthalpie, dérivées et viscosité | [État du gaz](model/01-gas.md) | [GERG-2008](../../back/crates/gazflow-core/src/gas/eos/gerg.rs), [tables](../../back/crates/gazflow-core/src/gas/table.rs), [viscosité](../../back/crates/gazflow-core/src/gas/transport.rs) |
| PCS, PCI et Wobbe aux conditions de comptage | [ISO 6976](model/calorific-iso6976.md) | [Sommes molaires et conversions](../../back/crates/gazflow-core/src/gas/calorific.rs) |
| Stock de gaz et quantité de mouvement dans une conduite | [Conduites stationnaires et transitoires](model/02-pipe.md) | [Résidu en pression au carré](../../back/crates/gazflow-core/src/elements/pipe.rs), [frottement](../../back/crates/gazflow-core/src/elements/friction.rs), [bilan aux deux ports](../../back/crates/gazflow-core/src/transient/pipe.rs) |
| Vannes, clapets et régulateurs | [Lois algébriques](model/03-elements.md), [vanne à coefficient Cv](model/03-cv.md) | [Complémentarité](../../back/crates/gazflow-core/src/elements/complementarity.rs), [clapet](../../back/crates/gazflow-core/src/elements/check_valve.rs), [régulateur](../../back/crates/gazflow-core/src/elements/regulator.rs), [Cv compressible](../../back/crates/gazflow-core/src/elements/cv_valve.rs) |
| Hauteur, rendement et puissance de compression | [Thermodynamique](model/04-stations.md), [turbocompresseur](model/turbo-gaslib.md), [piston](model/piston-gaslib.md), [entraînement](model/04a-drives.md) | [Fermetures thermodynamiques](../../back/crates/gazflow-core/src/elements/station/thermo.rs), [carte turbo](../../back/crates/gazflow-core/src/elements/station/turbo.rs), [piston](../../back/crates/gazflow-core/src/elements/station/piston.rs), [entraînements et combustible](../../back/crates/gazflow-core/src/elements/station/drive.rs) |
| Consignes et limites de station | [Commandes réseau](model/04-station-control.md), [loi locale](model/station-local-law.md) | [Sélection du mode](../../back/crates/gazflow-core/src/elements/station/state.rs), [équation active](../../back/crates/gazflow-core/src/elements/station/law.rs), [compression et marges](../../back/crates/gazflow-core/src/elements/station/law/compression.rs) |
| Énergie en conduite et aux nœuds | [Température et enthalpie](model/05-thermal.md), [couplage transitoire](model/05b-transient-thermal-coupling.md) | [Profil stationnaire](../../back/crates/gazflow-core/src/thermal/pipe.rs), [mélange nodal](../../back/crates/gazflow-core/src/thermal/mixing.rs), [échange thermique par tranche](../../back/crates/gazflow-core/src/thermal/parcel.rs), [bilan énergétique transitoire](../../back/crates/gazflow-core/src/quality/transport/thermal.rs) |
| Composition locale, livraison d’énergie et fronts de qualité | [Bilans par constituant](model/06-quality-energy.md), [phases du pas hydraulique](model/06a-transient-quality-coupling.md) | [Mélange stationnaire](../../back/crates/gazflow-core/src/quality/mixing.rs), [tranches](../../back/crates/gazflow-core/src/quality/batches.rs), [transferts aux ports](../../back/crates/gazflow-core/src/quality/transport.rs), [prédiction de la composition](../../back/crates/gazflow-core/src/transient/quality/prediction.rs), [couplage avec les débits](../../back/crates/gazflow-core/src/transient/study/coupling.rs) |
| Résidus, dérivées, factorisation et pas de temps | [Numérique et performances](model/07-numerics.md), [différentiation automatique](model/automatic-differentiation.md), [solveur creux](model/sparse-solver.md) | [Scalaires différentiés](../../back/crates/gazflow-core/src/real.rs), [algèbre creuse](../../back/crates/gazflow-core/src/linalg.rs), [Newton](../../back/crates/gazflow-core/src/steady/newton.rs), [intégrateur](../../back/crates/gazflow-core/src/transient/integrator.rs), [contrôle du pas](../../back/crates/gazflow-core/src/transient/step_control.rs), [longueur du pas](../../back/crates/gazflow-core/src/transient/step_control/sizing.rs), [erreur locale](../../back/crates/gazflow-core/src/transient/step_control/error.rs) |
| Faisabilité d’une nomination, capacité d’une sortie, indisponibilité | [Formulation et qualification des verdicts](model/08-nova.md) | [Problème non linéaire](../../back/crates/gazflow-core/src/nova/nlp.rs), [rejeu](../../back/crates/gazflow-core/src/nova/verify.rs), [preuves structurelles](../../back/crates/gazflow-core/src/nova/proof.rs), [capacité](../../back/crates/gazflow-core/src/nova/capacity.rs), [études d’indisponibilité](../../back/crates/gazflow-core/src/nova/contingency.rs) |
| Organes pilotés, consigne, limites, sélection du mode, recyclage, marche et arrêt par rampe | [Organes pilotés](model/10-organes-pilotes.md) | [Régulateur](../../back/crates/gazflow-core/src/elements/regulator.rs), [station](../../back/crates/gazflow-core/src/elements/station/law.rs), [contrôle du pas](../../back/crates/gazflow-core/src/transient/step_control.rs) |
| Ajustement des paramètres, sensibilités et incertitude | [Calibration](model/09-calibration.md) | [Résidus pondérés et estimation](../../back/crates/gazflow-core/src/calibration.rs), [opérateurs de mesure](../../back/crates/gazflow-core/src/calibration/measurements.rs), [sensibilités du système](../../back/crates/gazflow-core/src/assembly/system/calibration.rs) |
| Reconstruction d’un état à partir de mesures | [Conduite](model/12-offline-estimation.md), [réseau passif à plusieurs boucles](model/estimation-d02-mesh.md) | [Estimation hors ligne](../../back/crates/gazflow-study/src/state_estimation.rs), [observabilité](../../back/crates/gazflow-study/src/state_estimation/mesh.rs) |
| Décompte énergétique sur une période | [Comptage par intervalle](model/comptage-energie-e04.md) | [Calcul hors ligne](../../scripts/comptage-e04/comptage.py) |
| Eau libre et hydrates de méthane | [Domaine et incertitudes](model/hydrates-e08.md) | [Équilibre hors ligne](../../scripts/hydrates-e08/equilibrium.py) |
| Position d’un racleur | [Cinématique prescrite](model/pig-tracking-e02.md) | [Suivi du racleur](../../back/crates/gazflow-study/src/pig_tracking.rs) |

## Reproduire un résultat

1. Choisir la ligne de la [matrice de validation](validation/README.md),
   lire le protocole et vérifier la révision, les empreintes des entrées,
   les conditions imposées, les grandeurs évaluées et les seuils.
2. Préparer les données selon les [procédures de test](../testing/README.md).
   Pour le profil général, lancer `./scripts/validation.sh validation` depuis
   la racine. Pour un banc spécialisé, suivre sa commande de rejeu.
3. Comparer les statuts, les écarts signés et absolus, les cas exclus et les
   maxima aux seuils prévus. Conserver les échecs et les arrêts précoces.
4. Vérifier les liens, les tableaux et les graphiques générés avec Python 3.11
   ou plus récent depuis la racine du dépôt.

```bash
python3 -B scripts/test_check_science.py
python3 -B scripts/check_science.py
```

Ces deux commandes travaillent sur les rapports versionnés. Le [test Rust des réglages](../../back/crates/gazflow-core/tests/foundations.rs) et les
rejeux physiques sont distincts. La [procédure de mise à jour](validation/coherence.md)
décrit ces contrôles. La [relecture du 24 décembre 2026](relecture-2026-12-24.md) donne les
contrôles indépendants, les corrections et les constats ouverts. L’[audit de décembre 2026](audit-2026-12.md) conserve
les constats historiques sur le moteur 0.2.
