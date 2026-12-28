# Matrice de validation du noyau v2

## Lots 61 à 66

Le [plan d'essais](../../plans/calculs-61-66.md) précise les critères et les contrôles ajoutés après observation des premiers résultats.

| Épreuve | Preuve et portée | Limite |
|---|---|---|
| [GasLib-4197, classes locales](transient/c05/calcul66/README.md#journées-à-commandes-fixes) | Sensibilité numérique sur deux nominations. À 75 s, écarts horaires aux classes fines de 2,156 et 1,064 Pa. | La règle initiale ne suit pas les changements de sens. Les commandes de ces journées sont fixes. |
| [GasLib-4197, temps et espace](transient/c05/calcul66/README.md) | Avec départ partagé, les maxima horaires atteignent 3,426 et 1,280 Pa. Sur 300 s à 500 m, les deux pas donnent moins de 2,8 Pa d'écart sur tous les nœuds. | Le premier contrôle temporel dépasse 11 Pa aux sondes. Le raffinement spatial dépend de la pression initiale d'une poche sans stockage. Aucune qualification sur 24 h à 500 m. |
| [Reprise du pilote de stock](transient/c05/reprise62/README.md) | Rejeu de 1590 en relaxation. Les cinq reprises évitent 5 630 pas. Les huit trajectoires sont retrouvées et le pas fin donne −0,760 kg. | 4 785 s en série et 2 258 s avec les deux confirmations simultanées et le transport révisé. Un seul programme de réglage. |
| [Bifurcation et inversion](transient/independant66/README.md) | Réponse acoustique analytique. En couvrant la propagation, erreur maximale de 3,594 % et 306 pas contre 336. | Les seules fenêtres aux commandes ou aux arrivées échouent. Une datation de la fermeture à 10 ms reste non résolue. |
| [Décharge d'air sur vingt tés](transient/independant66/laboratoire.md) | Réanalyse expérimentale de 24 délais avec le solveur distinct E06. Les désaccords au petit orifice résistent aux variantes de lecture. | Mesures déjà exploitées. La validation indépendante sur réseau gazier instrumenté reste ouverte. |
| [Démarrage multicouche](../model/demarrage61.md) | Dix trajectoires identiques. À CPU fixe, moyenne de 53,112 s contre 59,451 s sur le cas de 20 s. | La première série ne confirme pas le gain. Les refus à mailles grossières sont conservés. |
| [Transport](../model/transport63.md) et [D14](benchmarks/d14-full-networks/pool66/README.md) | Identité des états sur le témoin 1590. Sur GasLib-135, les 42 trajectoires reproduisent le lot 60. | Aucun passage D14 sous 2 s. Les trois parcours de transport mesurés dépassent 300 s sur la journée 1590. |

## Qualification du lot 60

| Épreuve | Preuve et portée | Limite |
|---|---|---|
| [Pression réglée avec classes locales](transient/c05/pilotage60/README.md#contrôle-croisé-sans-nouvelle-correction) | Compatibilité numérique à commande inchangée. Écarts de stock −0,0418 et −0,8094 kg, écart de pression entre pas de 3,793 Pa. | L'écart aux classes grossières atteint encore 10,844 Pa. Pas de mesure de terrain. |
| [Classes locales sur 1590](transient/c05/pilotage60/README.md) | Comparaison numérique. À 120 conduites affinées, écart maximal aux classes fines de 1,874 Pa à 75 s et 1,940 Pa à 37,5 s. Écart temporel de 3,387 Pa. | Sélection exploratoire sur un seul scénario. Avec 32 conduites, échec à 5,190 Pa. |
| [Restitution sur GasLib-4197](transient/c05/pilotage60/README.md) | Rejeu numérique de la 1590 en relaxation. Après deux corrections, écart de −0,000011 kg à 75 s confirmé à froid, puis −0,760 kg à 37,5 s sans recalage. | Un scénario avec rampe réglable sur une source. Aucune journée sous 300 s. |
| [Démarrage multicouche](../model/demarrage60.md) | Comparaison interne à 477 cellules sur 20 s. À croissance standard, l'observation en flux conserve les indicateurs et divise le pic mémoire par 54,6. En mode amorti, 137 rejets et 9 072 étages contre 311 et 9 792. | L'amortissement modifie la grille de temps. Le temps de calcul reste supérieur à la durée simulée. |
| [Politique de Newton par défaut](../model/newton60.md) | Comparaison interne sur GasLib-135. Pour les quatre configurations, les 80 paires reproduisent les sorties de la référence. Gains médians de 13,27 à 14,81 %. | Aucun passage sous 2 s. Les stations sont en dérivation forcée. Le transport des mélanges reste hors du domaine accéléré. |

## Calcul et pilotage du 27 décembre 2026

| Épreuve | Preuve et portée | Limite |
|---|---|---|
| [Pressions 1590 en relaxation](transient/c05/fenetre59/README.md) | 3,561 Pa entre 75 et 37,5 s sur 100 728 pressions avec classes de largeur 0,001. Quatre reprises et trois largeurs comparées. | Jusqu'à 10,866 Pa en divisant encore la largeur par dix. Les pics entre sorties restent à étudier. |
| [Départ thermique](../model/demarrage59.md) | Réponse acoustique initiale et bilans jusqu'à 20 s. 47 pas depuis le permanent couplé et 1 321 pas depuis l'état isotherme. | Deux états initiaux différents. Le départ brutal exige ici 477 cellules. |
| [Newton Auto](../model/newton59.md) | Identité des trajectoires à estimateur fixé. Gain médian de 12,74 à 16,58 % par paire sur GasLib-135. | Poste partagé, stations en dérivation. Le calcul avec transport est exclu. |
| [Commande de stock](planning/stock59/README.md) | Intégrale analytique et double rejeu. Le contrôle à 5 s rejette l'écart de 1,731 kg du contre-exemple Euler. | Le cas à deux sources ne qualifie pas les réglages GasLib-4197. |
| [Conduction radiale](../model/radial59.md) | Référence indépendante à forçage fixé, ordres observés 2,005 à 2,024. Bilans et reprise avec compression et inversion. | Le repli sur les modes raides est d'ordre un. L'ordre global du réseau reste ouvert. |
| [Répartition et révision](../model/pilotage59.md) | Partage analytique, saturation, stations avec limite de puissance et combustible, préfixe figé | Recherche locale avec contraintes aux instants calculés. Aucune garantie d'optimalité globale. |

[Dossier scientifique](../README.md) · [Limites du modèle](../limitations.md) · [Comparaison graphique avec SIMONE](../README.md#comparaisons-avec-simone)

Voir le [protocole des séries publiques et des cas prédéterminés](series/README.md) pour comparer les pressions, les débits, les stocks et les décisions sur une grille figée.

[Contrôler la cohérence des résultats et du code](coherence.md) · [Portée des comparaisons avec SIMONE](benchmarks/reperes-publics.md)

**Essais du 22 décembre.** La [cuve autonome](transient/e06/cuve/etude/README.md)
ajoute un contrôle des temps de passage à 10⁻⁷ en temps réduit sur 36
comparaisons numériques. Les [retours acoustiques](transient/e06/retours47/README.md)
restent exploratoires. Le [service après repli](transient/regulation47/README.md)
porte sur deux situations synthétiques. Les [bilans secondaires](../../testing/surveillance47/README.md)
et les [essais de prévision](../../testing/prevoir47.md) conservent les
critères antérieurs des alarmes et de la prévision.

**Échanges thermiques.** Le [cas symétrique en conduite](transient/paroi53/README.md)
conserve 300 K et 0 J nets pour le gaz. L’[échange fini en cuve](transient/e06/cuve/echange53/README.md)
est comparé à 96 lectures, avec trois conductances par cuve. La
[convection locale sur vingt branches](transient/e06/branches53/README.md)
donne 24 dates hors marge et ne qualifie pas R21.

**Stockage des conduites, 25 décembre 2026.** La loi par défaut du
transitoire est devenue la [relaxation thermique](../model/02-pipe.md#stockage-à-relaxation-thermique).
Les fiches recalculées avec elle donnent les nouvelles valeurs et rappellent
les anciennes : [C03](transient/c03/README.md),
[C04](transient/c04-delivery/README.md),
[couplage56](transient/couplage56/README.md),
[B02](transient/b02-c5-pressure-slope.md),
[B03](transient/b03-c4-station-restart.md),
[B04](transient/b04-conditional-events.md), ainsi que
[matin55](planning/matin55/README.md) et [estime56](planning/estime56/README.md),
où le stock de clôture est désormais jugé à la température de référence et
par son enjeu économique. Les fiches dont l'essai fixe
`pipe_storage: isothermal` (références analytiques isothermes) ne changent
pas. Les autres résultats transitoires publiés avant cette date, journées de
GasLib-135 et de GasLib-4197, réseaux TRR154, triangle d'Osiadacz,
autres fiches de planification, ont été calculés en stockage isotherme et n'ont pas été
recalculés ; une note datée le signale dans chaque fiche concernée. Autre
écart mesuré : sur la journée 2476 de GasLib-4197 à 300 s, creux de stock aux heures rondes
−163 620 kg au lieu de −164 439 kg, stock final à −1 161 kg du départ au
lieu de −2,5 kg, 316 pas au lieu de 324, sans dépassement
([composition56](transient/c05/composition56/README.md)).

## Calcul et validation du 27 décembre 2026

Le [plan de vérification](../../plans/calcul-validation-27.md) conserve les
seuils des campagnes précédentes.

| Domaine | Nature de la preuve | Portée |
|---|---|---|
| [C4 et C5](transient/b13/README.md#reprise-des-bascules-le-27-décembre-2026) | Raffinement numérique, changements de mode et comparaison de deux estimateurs | Sur C4, les quatre variantes respectent le budget de quatre rejets. L'incertitude sur le moment du changement demeure. |
| [Transport à débits fixes](../model/transport58.md) | Front prédéterminé, bilan molaire, recyclage et inversion | Contrôle du mélange sur les trajectoires imposées, sans mesure de diffusion physique. |
| [Restitution GasLib-4197](transient/c05/stock58/README.md) | Quatre témoins et six réglages à 300 s, comparaison des préfixes, limites et bilans | Les quatre journées ajustées restituent le stock à moins de 25 g. Aucune extrapolation à une autre grille ou à un programme inconnu. |
| [Pressions GasLib-4197](transient/c05/convergence58/README.md) | Poche analytique et seize journées numériques à commandes fixes | Les deux écarts décroissent sur les quatre séries. Le maximum de la dernière paire reste de 20,731 Pa en relaxation sur 1590. |
| [Newton](../model/newton58.md) | Comparaison interne et vingt paires par estimateur sur D14 | Les échantillons concordent par estimateur. La prédiction réduit la durée médiane appariée de 13,37 % en doublement et de 13,03 % en embarqué sur le poste mesuré. |
| [Sol multicouche](../model/radial58.md) | Bilan de chaque couche, cas fermé et réseau couplé synthétique | Les profils restent attachés aux mailles lors du passage des parcelles et d'une inversion de débit. |

## Calcul et validation du 26 décembre 2026

Les résultats complètent le [plan des six chantiers](../../plans/calcul-validation-26.md).
Les critères de réception des usages restent inchangés.

| Domaine | Nature de la preuve | Ce que l'on peut conclure |
|---|---|---|
| [S1, discontinuités](../model/ruptures57.md) | Intégrale exacte du débit imposé, bilans et essais de commutation | Masse injectée vérifiée à la première marche et localisation numérique des bascules sur les cas construits. |
| [S2, journées pilotées](transient/c05/relaxation57/README.md) | Deux révisions, deux nominations GasLib, deux lois et quatre grilles, départs identiques vérifiés | Les 32 journées respectent les limites observées et le bilan de masse. Sur le moteur corrigé, seule la 2476 isotherme passe les deux critères de décroissance. Les cibles de durée et de restitution échouent. |
| [S3, Newton et TR-BDF2](../model/newton57.md) | Témoin local de densité, raffinement et coût sur D14 | Le contexte de la loi de stockage conditionne le réemploi des valeurs calculées. Les mesures sur poste partagé restent exploratoires. |
| [S4, diffusion radiale](transient/radial57/README.md) | Référence continue indépendante et [laboratoire de Leeds](transient/radial57/leeds.md) | Le bilan des couches et les écarts aux températures mesurées sur le banc à eau répondent à deux questions différentes. |
| [S5, adaptation](../model/adaptation57.md) | Front analytique et comparaison entre grilles aux dates communes | Un maillage plus fin peut dégrader le débit si le pas temporel reste inchangé. |
| [S6, marges de pression](planning/fiabilite57/README.md) | Cas prédéterminés et étude hors ligne | L'enveloppe ne couvre que les paramètres, modèles, dates et maillages étudiés. |

## Choisir une vérification

| Objet du contrôle | Essais et résultats |
|---|---|
| Décisions de remplacement | [Résultats et contre-exemples](../../plans/essais-reprise.md) · [Bilan des six chantiers](../../plans/six-chantiers.md) |
| Repli et reprise | [Retards sur 24 s](transient/regulation49/README.md) · [Perte du journal local](../../testing/reprise49/README.md) · [Décider à minuit avec des mesures tardives](planning/replan49/README.md) |
| Onde en tube isolé | [Solution et bilans](transient/e06/tube49/README.md) · [816 mesures](transient/e06/tube49/mesures/README.md) · [Frottement et paroi](transient/e06/tube49/paroi/README.md) |
| Import, régulation et autonomie | [Pressions minimales et traçabilité](nominations/gaslib39/README.md) · [Conduite et réservoir](transient/manoeuvres40/README.md) · [Commande de vanne](transient/regulation42/README.md) · [Autonomie avant le premier retour](transient/regulation46/README.md) |
| Reprise et coût de compression | [Reprise à minuit](planning/replan42/README.md) · [Compression active](planning/actif40/README.md) |
| Temps de calcul et reproductibilité | [GasLib-4197 modifié](transient/c05/echelle40/README.md) · [Vérifier les fronts de mélange](transient/c05/colonnes45/README.md) · [Coût par étape du solveur](transient/c05/profil46/README.md) · [Reproductibilité à deux et quatre threads](transient/c05/stabilite46/README.md) |
| Prévision, mesures et pertes de gaz | [Réserve de mars et avril 2022](../../testing/prevoir46.md) · [Bilan aval](../../testing/surveillance42/README.md) · [Fausses alertes et pertes masquées](../../testing/surveillance45/README.md) · [Interruptions de bilan](../../testing/surveillance46/README.md) |
| Premières ondes et amortissement | [Première onde au raccord](transient/e06/te46/README.md) · [Mesures aux deux fonds après réflexion](transient/e06/ondes45/moteur/README.md) · [Pertes visqueuses et thermiques sur deux réseaux d’air](transient/e06/ondes46/README.md) |
| Décharge, échanges de chaleur et changement de phase | [Décharge ramifiée](transient/e06/rupture40/README.md) · [Convection en régime pulsé](transient/e06/detente/experience42/README.md) · [Paroi en acier](transient/e06/detente/thermique40/README.md) · [Dissociation et rosée](hydrates-e08/validation40/README.md) |

## Nature des preuves et portée des recettes

Utiliser cette grille avec chaque rapport. La provenance du réseau, la sollicitation et la grandeur servant de référence sont trois informations distinctes. Les seuils de chaque essai restent ceux du protocole annoncé.

| Recette | Nature de la preuve | Résultat et domaine | Ce qui reste à établir |
|---|---|---|---|
| B14 · [Précision sur le 11](transient/b14/precision50/README.md) | Trois commandes à deux tolérances, deux passages | Nominal et pointe avec double soutien acceptés. Pression seule insuffisante de 26 544 Pa. | Autres conditions initiales et régimes |
| R08 · [Mélange stationnaire](transient/c05/melange50/README.md) | Seize pressions à nomination fixe, six refus historiques | Le repli à entrée unique permet de calculer les 16 régimes. Quinze respectent les limites d’étude au départ. | Composition réelle dans les zones presque stagnantes |
| R08 · [Journées du 4197 sans débit inverse](transient/c05/isolement55/README.md) | Deux nominations chaudes, bornes publiées, 24 h | Aucun dépassement aux 320 et 317 fins de pas. Avec le couplage d'origine (retard d'un pas), stock restitué à moins de 1 kg et calcul en moins de cinq minutes. Avec le [couplage par défaut](transient/c05/composition56/README.md), le stock s'écarte de 5,3 kg (1590) et 2,5 kg (2476) à 300 s et la journée 2476 passe de 188 à 483 s. Calculs en stockage isotherme ; en relaxation thermique, défaut depuis le 25 décembre 2026, la journée 2476 à 300 s finit à −1 161 kg du départ en 316 pas, sans dépassement ([note](transient/c05/composition56/README.md#ce-que-cela-coûte)). | Demande synthétique, commandes CDF non conformes dans 79 groupes |
| R08 · [Pas de 150 et 75 s sur le 4197](transient/c05/pas55/README.md) | Mêmes journées, critère écrit avant calcul | Aucun dépassement sur les trois grilles. Écart de pression entre grilles de 210 Pa au plus. | Convergence en temps non établie sur 2476, extrema entre deux pas |
| R04 et R08 · [Composition et débits résolus ensemble](transient/couplage56/README.md) | Trois solutions exactes sur une conduite, quatre pas de temps | Ordre deux en thermique, 3 Pa d’écart au plus en isotherme sur 42,9 bar. Aucune oscillation après un passage à 100 % d’hydrogène. | Une conduite, gaz parfait, aucune mesure |
| R08 · [Composition prédite sur le 4197](transient/c05/composition56/README.md) | Quatre grilles, deux couplages, critère écrit avant calcul | Écart quadratique entre grilles de 1,64 à 0,13 Pa et de 0,90 à 0,13 Pa, hors nœuds figés. | Tronçons isolés par une vanne, comparaison incomplète à 37,5 s, thermique |
| R08 · [Transfert au 4197](transient/c05/nomination50/README.md) | Trois nominations choisies avant calcul | Après continuation, 6, 2 et 19 dépassements à réglage constant. Nouvelle consigne sur 1590 et stock rétabli à moins de 1 kg sur le réseau modifié. | Limites d’origine et décisions publiées |
| R11 et R13 · [Report du défaut de masse](planning/report55/README.md) | Deux programmes, grilles à 100 et 90 s, critère écrit avant la modification | Défaut de J2 de 103,74 à 0,85 µg, seuil inchangé. Choix identiques sur les deux grilles. | J1 et décision non recalculés, prix et demande fictifs |
| R11 · [Décision à 6 h](planning/matin55/README.md) | Trois suites, passé figé, choix enregistré avant réalisation ; stock final ramené à la température de référence, enjeu de clôture sous la marge de décision | Relaxation thermique (25 décembre 2026) : « décaler » choisi et confirmé aux trois tarifs ; enjeu de clôture au plus 10,4 % de la marge. Reprise identique à l’octet près. Choix isotherme toujours accepté. | État de 6 h supposé connu, même modèle pour prévoir et réaliser, relaxation non terminée à minuit, critère de clôture amendé après un premier recalcul |
| R11 · [Décision à 6 h depuis un état estimé](planning/estime56/README.md) | Deux estimations, avec et sans relevé du client | Relaxation thermique : choix inchangé aux trois tarifs, regret nul ; erreur de stock à 6 h de +109 kg avec relevé, −4 321 kg sans. | Même modèle pour l’état vrai et l’estimation, réalisations déjà connues |
| R11 et R13 · [Décision et réalisation](planning/replan50/README.md) | Prévisions puis calcul à demi-pas | Sur le premier profil, trois choix confirmés. Sur le second, 578 pas au lieu de 576 même après [correction du bilan](planning/bilan52/README.md). Classement écarté. | Mesures indépendantes, nouvelles décisions en cours de journée |
| C12 · [Correction intégrée](planning/newton50/README.md) | Deux intégrateurs, clapet et régulateur, basculements | Huit parcours resserrés améliorés sur le maximum du cumul, une factorisation de plus sur un parcours | Portée sur d’autres commandes et coût à charge identique |
| R15 · [Secours](../../testing/reprise50/README.md) | 24 actions sauvegardées et 38 exportées | 30 reçus identiques après redémarrage, 9 essais négatifs et [4 coupures](../../testing/reprise50/interruption.md) | Perte du primaire avant la marque et basculement entre sites |
| R21 · [Vingt branches](transient/e06/branches50/README.md) | Seuil de 17 %, trois grilles | 13 délais sur 24 à 0,80 et [12 à 0,62](transient/e06/branches51/README.md) en adiabatique | Ouverture mesurée et séries de pressions et températures |
| R23 · [Dissociation de mélanges](hydrates-e08/melanges50/README.md) | 48 équilibres expérimentaux dont 43 comparables | Écarts absolus moyens de 0,361 et 0,189 K sur les deux séries. 48 refus E08. | Prescription sur d’autres mélanges et rosée réelle |
| R05 · [Retards de mesure et de réduction](transient/regulation49/README.md) | 33 trajectoires et contrôle analytique | Service à 24 s dans 22 scénarios sur 28. Dans A, la marge à 16 s ne suffit pas avec le seul repli retardé de 400 ms. | Actionneur réel et retards entre les valeurs de la grille |
| R15 · [Perte du journal](../../testing/reprise49/README.md) | Copie pendant une relève, restauration et rejeu | Un acquittement en attente parmi 12 reçus. Le rejeu complet retrouve 30 reçus uniques si la suite des entrées reste accessible. | Second site, rétention et coût de rattrapage à échelle réelle |
| R21 · [Tube idéal](transient/e06/tube49/README.md) | Contrôle du stock de chaque côté et [mesures de pression](transient/e06/tube49/mesures/README.md) | 36 bilans. Sur 189 points après retour théorique, erreur absolue moyenne de 10,13 bar. | Friction et thermique absentes de la commande |
| R21 · [Azote réel et acier](transient/e06/tube49/paroi/README.md) | 11 simulations, 16 capteurs, 51 dates par capteur | À 2 048 cellules et 32 couches, erreur absolue moyenne de 0,332 bar sur 816 points et 0,464 bar sur les 189 après retour théorique. | Répétitions indépendantes, ouverture progressive et réseau ramifié |
| R01 · [GasLib-39](nominations/gaslib39/README.md) | Lecture des bornes et dix nominations | Plancher nodal de 25 bar abs dominant pour six ouvrages | Convention du producteur |
| R02, R06 · [Migration](../../testing/passation40/rejeu.md) | Rejeu authentifié avant et après ajout des marges | 864 états publiés conservés, deux refus contrôlés | Passation avec un autre ingénieur |
| R03 · [Fermeture](transient/r03-web/raffinement/README.md) | Solution linéarisée et CLI | L’essai à 64 mailles reste refusé, les trois nouveaux maillages passent les seuils numériques | Pression insuffisante et retour du front |
| R08 · [Secteur 110](transient/c05/repair/README.md) | Graphe et hydraulique locale | Trois corrections de joignabilité, 51 cas locaux | Réseau entier à décisions modifiées |
| R09, R11 · [GasLib-582](planning/decision38/README.md) | Horaire de prix fictif, compression active, contrôle de masse externe | Deux décisions opposées confirmées avec Newton resserré à 150 s | Optimum et coûts réels |
| R11 · [Sept injections](transient/b13/pointes/campagne/stock/pilotage/README.md) | Rejeu continu, contrôle des bornes et [raffinement local](transient/b13/pointes/campagne/stock/grilles.md) | Sept minuits à moins de 350 kg du départ | État non périodique, 29 stations en dérivation |
| R12 · [Stock daté](series/h2-simnet-transfert/stock-horodate/README.md) | Profil synthétique et vérité masquée | 140 intervalles sur 144 en mode dégradé | Débit instantané et transfert à d’autres séries |
| R14 · [Inventaires](../../testing/r14-inventaires.md) | Douze trajectoires de contrôle | 6/9, une fausse alerte, délai maximal 240 s | Seuil de 120 s et précision globale |
| R17 · [Delft](racleur-e02/README.md) | Lecture graphique de passages sur air | Retard de 1,48 s avec densité amont | Frottement et vitesse variable |
| R19 · [Foothills](comptage-e04/foothills/README.md) | Rapport opérateur public | 16 jours compatibles avec les arrondis | Indépendance des appareils |
| R20 · [Détendeurs en cascade](distribution/e05/cascade/README.md) | Maille stationnaire et solution indépendante | Saturation, renforcement et inversion du débit vérifiés | Dynamique d’équipement |
| R21 · [Groves](transient/e06/detente/groves/README.md) | Forme analytique réduite et lecture graphique | 53 points sur méthane et argon | Pressions brutes, chronologie et rupture |
| R23 · [Semenov](hydrates-e08/semenov/README.md) | Comparaison externe sur méthane et eau | Six points encadrés sur douze, maximum de 0,139 K | Rosée indépendante, pression et mélange |
| R01, R02 · [dossiers d’étude](demo/README.md) | Rejeu et comparaison de chemins logiciels | Entrées, commandes, synthèses et livrables à froid | Une réouverture ne renseigne pas sur l’erreur physique |
| R03 · [C5](transient/b02-c5-pressure-slope.md), [C4](transient/b03-c4-station-restart.md), [seuils](transient/b04-conditional-events.md) | Convergence entre discrétisations, cas construits | Dates de bascule, débits et pressions, diagnostics des intervalles non résolus | Les grilles partagent les mêmes lois et le même code |
| R03 · [Conduite isolée](transient/ondes/suivi/commande.md) | Six études sur seuil et seize trajectoires décalées | Écart maximal de pression 5,86 Pa pour une tolérance de 12,5 Pa. Rapports maximaux 0,507 et 0,420 sur les deux bancs. | Un seul front suivi. La recette historique TR-BDF2 reste refusée. |
| R03 · [Triangle et courbes de SIMONE](transient/osiadacz_triangle/simone.md) | Lecture graphique de sept séries | Contrôler 49 dates par série, variations de grille, de loi de frottement et de paramètres du gaz. | V4 partielle. Fermetures exactes et durée SIMONE inconnues. |
| B14 · [Raffinement du 11](transient/b14/maillage11.md) | Trois commandes, six grilles et deux processus | 18 journées admises, écart maximal de pression de 13,43 Pa entre grilles extrêmes | Commandes synthétiques sous gaz parfait, aucune borne entre les instants |
| C01 · [Identités GERG](cases/gerg-nist-grid/README.md#célérité-et-détente-à-enthalpie-constante) | Dérivées et inversions sur 294 états | Écart maximal de 1,26 × 10⁻⁸ K/MPa à ±1 000 Pa | Contrôle interne de la même équation d’état |
| C01 · [Détente de H₂](h2-binary-thermophysics/detente-h2/README.md) | Mesures indépendantes de Zhang et al. | Signe correct dans 84 cas, 19 écarts au-delà de l’incertitude type | Coefficient local sur gaz pur, sans extrapolation aux mélanges |
| E08 · [Rosée selon Bukacek](hydrates-e08/rosee/bukacek/README.md) | Deux publications, 28 mesures | 22 teneurs dans le domaine, 21 inversions encadrées | La limite basse de 288,706 K exclut toute la plage R23 |
| B13 · [Réutilisation des états directs](transient/b13/pointes/campagne/cli.md#vérifier-le-mode-direct-avec-cache-exact) | Quatre cas directs et un contrôle avec table sur 135 nœuds | Comparer chaque sortie JSON à celle du même mode, hors identifiant d’exécution. |
| R08 · [Réemploi de la factorisation](transient/c05/lu42/README.md) | Deux instantanés de transport, dix paires | Même état de sortie, gain médian de 16,5 % et 22,8 % sur le transport seul. |
| R08 · [4 197 nœuds et réalimentation](transient/c05/pilotage42/README.md) | Rejeu continu d’une journée avec limites modifiées | Stock final à +2,10 kg. Les 38 plafonds et une limite de débit d’origine restent en défaut. |
| R11 et R13 · [Mesures tardives](planning/replan49/README.md) | Deux consignes incertaines, soutirage perturbé, archive de 18 h | Deux pressions et un débit donnent 10,48 et 65,29 kg d’erreur de stock à minuit. Les deux références restent simulées. | Paramètres et grille indépendants, mesures en exploitation |
| C12 · [Correction finale de Newton](planning/replan49/README.md) | Copie historique, comparaison des modes et contrôle des bilans | Sur E, 1 512 pas sans changement de mode par rapport à C. Défaut absolu indépendant à 48 h inférieur à 3,30 × 10⁻⁸ kg sur les deux prévisions et leurs réalisations. | Autres réseaux et tolérances, basculements d’organes, surcoût à charge identique |
| R11 et R13 · [Reprise de J2](planning/replan42/README.md) | Trois pressions et une commande reconstituée, deux options pour J2 | [Cache GERG](planning/cache42/README.md), contrôle à l’octet des 72 pas reconstruits et des deux séries de 576 pas. |
| R12 · [ODRÉ](../../testing/prevoir42.md) | Deux périodes, deux modèles, 40 992 émissions | Sur la seconde période, trois cas sur 28 passent tous les critères. Aucun ne passe avec perte de mesures. |
| R14 et R15 · [Transmission et stock](../../testing/surveillance42/README.md) | Sept scénarios et trois lancements par scénario | Trois pertes sur quatre localisées avec inventaires de secours. Biais commun, perte manquée et transmission tardive restent possibles. |
| R03 et R05 · [Régulation de cuve](transient/regulation42/README.md) | Deux essais sur trois grilles avec une référence par caractéristiques | Maintenir la pointe conduit à un refus. Le dernier pas servi ne borne pas le contact. |
| R21 · [Températures et convection](transient/e06/detente/experience42/README.md) | Deux grilles sur azote et confrontation distincte à de l’air pulsé | 14,01 K d’écart absolu moyen sur azote avec acier et sonde instantanée à 2 048 cellules. |
| R23 · [Point de rosée](hydrates-e08/rosee42/README.md) | Deux équilibres eau et méthane puis essais de mélanges | Une substitution peut inverser la décision. Garder la rosée fournie et les exclusions. |
| B13 · [Moteur local avant cache direct](transient/b13/pointes/campagne/cli.md) | 4 passages directs et 16 avec table, même binaire | Écart maximal horaire sous 0,004 Pa et 0,16 kg. [Huit variantes](transient/b13/pointes/campagne/consigne.md) dont une interrompue. |
| B13 · [Quatre rampes, 28 calculs](transient/b13/pointes/campagne/README.md) | 24 dates communes, références à 150 et 75 s | Contrôles horaires satisfaits. Le [minimum de stock](transient/b13/pointes/minima.md) dépend aussi des dates retenues. |
| B13 · [Résidus compacts sur le 135](benchmarks/d14-full-networks/residus-compacts-mesures.md) | 20 paires à deux fils après chauffe, face à `ff83678` | Médianes de 10,666 puis 10,134 s, avantage dans 15 paires | Stations en dérivation forcée, cible de 2 s ouverte |
| B13 · [Pointes sur 135 nœuds](transient/b13/pointes/README.md) | 3 amplitudes, 2 plafonds, 2 estimateurs | À 1 %, creux de 139,64 kg entre relevés. À 10 %, arrêt à midi au plancher de 60 s | Pas de changement de méthode par défaut |
| B04 · [Reprise après saut](transient/b04-conditional-events.md#reprise-après-un-saut) | Franchissement sur 9,5 s après Euler | Fin du calcul avec intervalle non résolu, tolérance de 1 s inaccessible |
| B13 · [Raffinement à 10 %](transient/b13/pointes/raffinement.md) | 24 puis 576 dates communes pour les pas fixes, trois maillages | À grille spatiale fixée, écart de stock de 8,49 kg à 1 800 s et 11,61 kg à 3 600 s face à 37,5 s. Bilan inférieur à 1 g dans les deux cas |
| B13 · [Borne inverse de Courant](benchmarks/d14-full-networks/courant.md) | 20 paires après chauffe, sans chronométrage par phase | Médianes de 10,276 et 10,369 s, empreintes identiques, budget de 2 s dépassé |
| B13 · [Mesures du 20 décembre](benchmarks/d14-full-networks/bilan-20-decembre.md) | 24 h sur le 135 à deux fils, pas maximal de 300 s | Médiane de 9,858 s, 0/5 sous 2 s. Deux échecs du contrôle relatif GitHub n° 135 sur des opérations différentes | Cible absolue et stabilité des durées à vérifier séparément |
| B13 · [Réemploi sur le 135](benchmarks/d14-full-networks/reemploi.md) | 20 paires à deux fils après chauffe | Médianes de 11,026 puis 9,766 s, empreintes inchangées | Poste partagé, cible de 2 s ouverte, pas de temps SIMONE comparable |
| R21 · [Démarrage de la détente](transient/e06/detente/amorcage/raffinement-heos.md) | Comparaison à une solution par similitude sur quatre maillages | À 2 048 cellules, maximum sur états acceptés de 41 879 à 198 Pa, mais erreur moyenne à 2 bar de 21,33 à 34,95 µs | Sans frottement, variante écartée pour les temps de passage |
| R21 · [Deux décharges d’air](transient/e06/cuve/README.md) | Figure 4 de Dutton et Coverdill, deux cuves et deux cols | Rapide, 46/48 rectangles d’incertitude rencontrés en adiabatique. Lente, 34/48 en isotherme | Lectures graphiques. Aucun couplage aux conduites ni qualification d’accident |
| R12 · [Prévision horaire ODRÉ](../../testing/forecast-d03/variation-odre.md) | 72 480 paires, cinq séries et deux délais hypothétiques | MAE réduite dans 5/10 cas, en pointe dans 1/10 | Relecture rétrospective, méthode inchangée |
| R12 · [Trois journées et cinq tirages D02](../../testing/observation-prevision-r12.md) | Pression cachée et prévision périodique | Maximum de 140,91 Pa avec protection contre 376,56 Pa à l’origine. D04 traite 188 fenêtres | Cas synthétique, couverture D03 nulle sur le jour atypique |
| R12 · [Deux boucles dynamiques](series/d02-dynamic/README.md) | Pression et débit cachés, 282 dates communes | Erreur absolue moyenne instantanée de 246 Pa et 0,0314 kg/s contre 1 645 Pa et 0,2355 kg/s au maintien | Réseau synthétique passif, intervalles larges |
| R12 · [Transfert H₂-SimNet](series/h2-simnet-transfert/README.md) | Débit de G3 caché sur une réalisation entière | Erreur moyenne de 0,04043 kg/s sur 22 223 dates, maximum de 1,173 kg/s | Dépasse le plafond de 0,5 kg/s, pas de validation sur réseau réel |
| R03, R05 · [Régulation et cuve](transient/manoeuvres40/README.md) | Trois grilles et référence par caractéristiques | 68 kg servis après réduction à 5 s | Pointe maintenue refusée, composants idéalisés |
| R04, R09, R11 · [Compression sur 48 h](planning/actif40/README.md) | 129 sorties et 1 152 pas par programme | Deux hausses économisent 150,967 kg de combustible | Tarif simulé, pouvoir calorifique fixe |
| R08 · [Réseau modifié](transient/c05/echelle40/README.md) | 4 292 cellules, audit du bilan et des conduites | Secteurs 28 et 110 alimentés avec commandes modifiées | 39 écarts aux valeurs originales après ajustement des commandes. Deux pressions trop basses dès 4 h 25 sous limites modifiées |
| R12 à R15 · [Cycle intégré](../../testing/surveillance40.md) | Trente minutes de conduite synthétique | Deux alertes reçues sur quatre pertes avec miroir et compteur indépendant | Biais commun indiscernable d’une perte dans la contre-épreuve |
| R23 · [Dissociation et rosée](hydrates-e08/validation40/README.md) | 37 couples méthane pur et deux contrôles de rosée | 22 compatibles parmi les 22 dans le domaine | Écarts de rosée de 4,11 et 4,43 K |
| R21 · [Paroi d’acier](transient/e06/detente/thermique40/README.md) | 55 couples capteur et seuil | 42 passages, erreur absolue moyenne de 0,352 ms et 13 absences retrouvées | Premier trajet, même essai |
| R21 · [Deux lèvres](transient/e06/rupture40/README.md) | Réflexion analytique et branche de recherche | Masse rejetée à 449,36 ms sur grille fine de 7,224 kg en négligeant le frottement | Gaz parfait, sans mesure sur le réseau ramifié |
| R21 · [Frottement en gaz réel](transient/e06/detente/paroi_reelle/README.md) | 42 délais comparables à 5,13 MPa | Avec HEOS, erreur moyenne de 2,339 à 0,994 ms | Baisse de 15 bar prévue à PT213 et absente dans la fenêtre mesurée |
| R08 · [Chaîne connectée](transient/replication/interconnexion.md) | 16, 256 et 1 049 mailles en série, sortie finale ou horaire | 6/6 puis rejeu, réseau synthétique sans frottement. |
| R08 · [Réplication](transient/replication/README.md) | Champ analytique sur 2 à 4 224 nœuds | 48/48 après correction, défaut maximal par pas de 6,7812 × 10⁻⁹ kg à seuils et échelles inchangés | Motifs isolés, sans réseau maillé actif |
| R08 · [Commandes N12](../../../scripts/r08-4197/transit.md) et [coupures](../../../scripts/r08-4197/structural.md) | Étude stationnaire sur 4 197 nœuds | Distinguer commandes d’étude et décisions imposées. | Des violations subsistent. Les régulateurs 28 et 110 excluent la sélection stricte. |
| R08 · [Huit secteurs](../../../scripts/r08-4197/sectors.md) | Redémarrages stationnaires sur GasLib-4197 | 428 dépassements de pression corrigés sur les huit secteurs. Il reste 545 nœuds et 1 570 conduites en défaut. | Pas de journée de livraison qualifiée. |
| R08 · [Reprises après coupure](../../../scripts/r08-4197/chain.md) | Commandes stationnaires cumulées | 400 nœuds et 1 201 conduites encore hors pression. Deux exclusions pour changement de références. | Certains débits inverses empirent. Aucune validation sur 24 h. |
| R21 · [Détente idéale](transient/e06/detente/README.md) et [gaz réel](transient/e06/detente/gaz_reel.md) | Premier passage de cinq seuils sur cinq capteurs d’azote | Comparer les temps observés et deux quadratures de la solution isentropique. | Étude autonome. Aucune extension du domaine subsonique. |
| R21 · [Mesures d’azote](transient/e06/azote/README.md) | Inventaire du classeur SINTEF, essai 11 | 52 voies, 15 axes temporels et 400 instants communs aux pressions et températures fluides intérieures. | Métrologie des données, sans validation du calcul de rupture. |
| R03 · [Ondes décalées](transient/ondes/README.md) | Essai séparé par caractéristiques, sans changement du moteur | Seize bilans conformes, convergence trop lente sur deux grandeurs au premier raffinement sans frottement | R03 reste refusé. Pas de validation des jonctions ni de la méthode de production |
| R03 · [B05](transient/b05/README.md) | Second code, discrétisations et solveurs distincts | TRR154 11 passif sur 24 h, maxima de pression entre codes de 62,36, 15,58 puis 3,90 Pa. Le 40 brut sort du domaine, le témoin à pressions relevées est une autre étude | Hypothèses isothermes communes et stations réduites à des jonctions. Aucune pression de terrain |
| R04 · [stations](stations/b06.md) | Identités de bilan et limites locales prédéterminées | Débits entrée et sortie, combustible, faisabilité, minima même hors sortie | Il manque une journée active comparée à des observations indépendantes |
| R05 · [réservoir](transient/b07-reservoir.md) | Solution analytique | Masse et instant de passage à 3 600 s sous débits constants | Loi de stockage, échanges thermiques et couplage réseau à valider séparément |
| R06 · [ODRÉ](../../testing/corpus/synthetic/odre/README.md), [campagnes](../../testing/campaigns-b11.md) | Demande publique transformée, références construites et non-régression | Charge à l’échelle d’une conduite fictive, extrema, bilans et reprise | ODRÉ ne fournit ici ni pression locale ni trajectoire instrumentée |
| R07 · [GERG](h2-binary-thermophysics/README.md) | Autre code pour le même modèle | GazFlow et implémentation du NIST sur 400 états | Un accord numérique peut coexister avec un biais du modèle |
| R03, R04 · [train actif](transient/b14/manoeuvres.md) | Lois locales indépendantes, conservation et raffinement | Sept manœuvres complètes. Action à 113,101934 s sur la maille 125 m, plafond 1 s | Six intervalles non résolus à 0,4 s près. Pas de mesure indépendante de la trajectoire complète |
| R03 · [fronts courts et C1](transient/b14/regularite.md) | Onde analytique linéarisée et paliers stationnaires | Dépassement de pression de 10,26 % à 20 cellules et 0,40 % à 24. C1 adaptatif atteint 14 400 s à 200 et 125 m | Le lissage élargit le front. Préfixes C1 incomplets à 500, 400 et 250 m |
| R07 · [CH₄/H₂](h2-binary-thermophysics/README.md) | Laboratoire | Écart GERG supérieur à l’incertitude élargie de mesure pour 62/391 densités, toutes entre 12,006 et 19,940 MPa, et 7/9 célérités à 300 K | Échantillon déjà analysé. Ces points ne qualifient ni tous les mélanges ni une nouvelle correction ajustée sur eux |
| R07, R08 · [transport C02](transient/c02-quality-memory/README.md) | Solution en coordonnée de masse et calcul indépendant de remappage | Front au 97e intervalle avec et sans fusion. Le remappage à 24 cellules échoue sur la forme et l’instant | Capacité par conduite, sans garantie de temps de calcul sur 4 197 |
| R07 · [thermique C03](transient/c03/README.md) | Circuit indépendant RK4 et convergence en pas | Écart maximal de température sur trois jours de 0,053456 K à 600 s et 0,003544 K à 150 s | Paramètres synthétiques. Le gaz et le sol utilisent des capacités moyennes |
| R07 · [livraisons C04](transient/c04-delivery/README.md) | Mélange analytique puis transport indépendant alimenté par les débits simulés | 138 496 578,095 J pour deux injections, puis inversion et changement de consigne sur 24 pas Euler avec reprise à 24 s. Écart maximal de 9,095 × 10⁻¹³ mol et défaut thermique combiné de 2,620 × 10⁻⁵ J | Le transport peut être contrôlé conditionnellement aux flux. L’hydraulique de la manœuvre n’est pas confrontée à une autre simulation |
| R09 · [choix et rejeu](nominations/c07/README.md) | Énumération exhaustive sur petits cas et vérificateur hydraulique | Coût 12 retrouvé en un essai contre 15 en ordre natif. Rejets de la vanne fermée et d’une limite de puissance. Trois rejeux sur 11 et 40 | Le classement ne certifie pas l’optimalité. Les 76 paires de `mild_618` n’établissent pas l’infaisabilité |
| R09 · [GasLib-582](nominations/c07/README.md#point-vérifié-sur-gaslib-582) | Rejeu hydraulique, solution analytique sur six îlots et contrôle XML indépendant | `cold_3104` à 100 %. 381,40867278 kg/s livrés, débit nul sur les îlots. Bilan vérifié sur 582 nœuds, 609 arcs et 160 frontières | 568 nœuds résolus numériquement. Cinq stations arrêtées. Aucun optimum continu ni validation de compression sur ce cas |
| R10 · [capacité et renforcement](nominations/c08/README.md) | Coupe analytique, rejeu hydraulique et bornes publiques | 8 kg/s puis 11 kg/s au graphe, 5 ou 3 puis 5 ou 6 en N-1. Demande non servie dans le pire cas de l’année 5 de 4 puis 2 kg/s | Une entrée et une sortie passives. La borne supérieure seule ne garantit pas la pression |
| R09 · [coût du transport](transient/c09/README.md) | Feuille de calcul indépendante et contrôle de conservation | 28 valeurs, deux livraisons, deux fournisseurs, combustible et pertes. Total de 169,80 € dont 66,04 € de stock | Règle analytique d’allocation à prix fournis, aucune validation tarifaire |
| R11 · [plan C10](../../testing/transport-plan-c10.md) | Deux journées de 25 h puis 24 h, hypothèses de prix fournies | Réception future refusée, passé gelé, contrôle de 88 200 kg, de 3 € de charges supplémentaires et de la part de coût affectée à la livraison synthétique | Prévision à horizon long hors qualification statistique D03. Coût exclu au départ sur état fourni. |
| R11 · [optimisation multi-périodes](planning/c11.md) | Énumération entière indépendante et rejeu hydraulique synthétique | Six plans admissibles sur 64, coût réduit optimal 5. Deux relectures détaillées à livraison et passé identiques, coût de 960 puis 882 € et stock final supérieur pour le plan guidé | Domaine borné au témoin à deux sources et aux menus déclarés. Une journée sur réseau instrumenté et la montée en charge restent à établir |
| R12 · [EnG2S](series/eng2s-d02/README.md) | Air comprimé industriel, 867 rangs masqués | Erreur absolue moyenne de 0,05849 contre 0,17029 au maintien, dans l’unité du classeur | Aucune pointe, horodatage absent, 720 dernières valeurs identiques |
| R12 · [rejeu D01](series/h2-simnet/README.md) | Témoin analytique et simulation tierce | 148 événements sur le témoin. Journal identique sur 210 000 valeurs de 14 voies de `down` avec reprise à 12 500 s | Aucun contrôle de la thermodynamique ni de la localisation des voies sur ce jeu |
| R12 · [estimation hydraulique](../../testing/estimation-d02-results.md) | Solution analytique quasi stationnaire | MAE en Pa de 110,427 pour le maintien, 38,175 pour Huber et 35,532 pour la fenêtre sur 4 191 dates communes | Une seule conduite. Six dates sans estimation aval pour la fenêtre, huit en instantané |
| R12 · [Relations physiques](series/h2-simnet-d02/physique/README.md) | Contrôle de développement sur deux capteurs masqués | PS2 atteint 99,40 % de couverture. MFS4 reste sous le seuil avec 89,81 %. | Pas de période indépendante. Le bilan seul ne détermine pas MFS4. |
| R12 · [reconstruction statistique](series/h2-simnet-d02/results.md) | Simulation tierce avec vérité masquée | 15 000 points par canal. Échec de précision et de couverture sur PS2, échec de couverture sur MFS4 | Paramètres et seuils maintenus. Réserver un autre jeu avant de faire évoluer le modèle |
| R12 · [prévision D03](../../testing/forecast-d03/README.md) | Consommations horaires publiques, évaluation chronologique | Sélection 2024, test 2025. En scénario principal, 8 616 créneaux communs par distribution et 7 728 pour les centrales | Agrégats définitifs et dates de disponibilité supposées. Les mesures de pression et les prévisions météo à émission manquent |
| R12 · [intervalles D03-26](../../testing/forecast-d03/resultats26.md) | Cinq agrégats ODRÉ de janvier à octobre 2026, deux délais simulés | 72 960 émissions vérifiées et 72 480 paires. Meilleur score moyen de Winkler dans les dix cas | Aucun cas ne satisfait tous les critères. Correction refusée. Le lecteur corrigé après ouverture est documenté séparément |
| R12, R13 · [anticipation D04](../../testing/anticipation-d04.md) | Série périodique, solution analytique et simulation transitoire | Écart maximal aval nominal de 67,412 Pa. Quinze franchissements nominaux au même échantillon de 60 s. Quarante fenêtres complètes, trente-deux avec panne et reprise | Conduite isotherme synthétique. Le délai de reprise à froid atteint 1,225 s, hors budget du cycle courant |
| R14 · [incidents D05](../../testing/incidents-d05.md) | Trois volumes synthétiques, dix trajectoires réservées | 5/7 pertes, 3/3 dérives, 5/5 indisponibilités. Les deux pertes manquées et les deux localisations ambiguës sont conservées. | Diagnostic de bilan sur signaux bornés. Aucun essai terrain. |
| R15 · [accès D06](../../testing/access-and-restore-d06.md) | Matrice des routes et base SQLite jetable | Refus par rôle, indisponibilité du journal, validation concurrente et restauration avec registre | Instance unique. La décision humaine laisse inchangés le statut numérique et les limites physiques. |
| R13, R15 · [connecteurs D07](../../testing/connecteurs-d07.md) | Historique, copie SQLite et flux synthétique | Coupure au paquet 40, 100 événements uniques et cinq retransmissions. Contrôle des droits avant accès. | Aucune intégration SCADA réelle. Le collecteur de sortie est simulé. |
| R11, R13 · [Décision sur état estimé](../../testing/transport-plan-d08.md) | Conduite D04 et horloge simulée | Contrôler la fenêtre de 60 s, le gel du passé, l’archive et la renomination | Un seul état à l’ouverture de J. Aucun coût implicite sur cet état. |
| R13, R15 · [Interruption et reprise](../../testing/continuite-d09.md) | Un consommateur et huit études en attente | Comparer chaque bloc et les 24 sorties au témoin continu. Compter les pertes après capture. | Secours à froid sur copie, sans bascule automatique. |
| R12 à R15 · [Rapport de rejeu](../../testing/recette-d10.md) | Archives scellées D01 à D05 et transports D07, D08, D09 | Vérifier empreintes, trous, refus et marqueurs de fin. Les échecs PS2 et MFS4 sont conservés. | Le rapport sur les archives historiques ne dispense pas de la recette courante. |
| R16 · [Formation hors ligne](../../testing/formation-e01.md) | GasLib-11 et événement synthétique | Acquittement à 40 s, action à 50 s et score attendu de 2/2 au rejeu | Aucune commande réelle. Rôles locaux au scénario. |
| R17 · [Suivi d’un racleur](../../testing/pig-tracking-e02.md) | Chemins prescrits et bifurcations sur GasLib-11 | Contrôler réception à 6 000 s sur le témoin et arrêt sur embranchement ambigu | Ni dynamique du racleur ni étalonnage sur une conduite réelle. |
| R19 · [Énergie par intervalle](../../testing/comptage-e04.md) | Deux heures au même état de référence, rapprochement ODRÉ | 2 200 kWh sur 200 m³. Sans deuxième heure, sous-total de 1 100 kWh et total indisponible. | Aucune habilitation de facturation. |
| R20 · [Distribution basse pression](distribution/e05/README.md) | Arbre, maille, colonne, détente et catalogue discret | Deux branches à 8 g/s, sommet à 103 667,134 Pa absolus pour 38 m de dénivelé | Les mesures de Cracovie ne permettent pas une qualification dynamique. |
| R21 · [Détente sonique](transient/e06/detente/trajet/README.md) | Délais sur onze capteurs plus éloignés du même essai | Sur 55 comparaisons, 42 délais comparables, neuf doubles censures et quatre baisses prédites non observées | Bilans théoriques uniquement, sans mesure de débit au débouché |
| R21 · [Frottement de paroi](transient/e06/detente/paroi/README.md) | Gaz parfait sur trois maillages, mêmes onze capteurs | À 5,13 MPa, l’erreur moyenne sur les 42 délais passe de 2,026 à 0,954 ms. Les baisses de 2 et 5 bar se dégradent. | Facteur de Darcy constant, front diffusé et débit de décharge non mesuré. |
| R21 · [Transitoires rapides](transient/e06/README.md) | Gaz monophasique, conduite intacte | Refuser les champs hors domaine dans les deux parcours de calcul et préserver les opérations prises en charge | Aucune simulation de rupture ou de changement de phase. |
| R22 · [Migration et retour arrière](../../testing/deploiement-e07.md) | Installe deux versions sur copies jetables | Contrôler migration 3 vers 4, deux écritures concurrentes, intégrité des ZIP et restauration séparée | Une seule instance Linux. Aucun déploiement sur site. |
| R23 · [Rosée sur eau liquide](hydrates-e08/rosee/README.md) | 28 points de deux publications ThermoML | Erreurs absolues moyennes de 3,746 et 8,693 K | Le point de rosée fourni reste obligatoire dans le produit |
| R23 · [Risque d’hydrates](hydrates-e08/README.md) | Méthane et eau pure, NIST SRD 156 | 18 témoins dans le domaine sur 23. Deux points en désaccord avec l’encadrement. | Point de rosée fourni. Ni cinétique ni masse d’eau libre calculée. |
| R08 · [Coupures du 4 197](../../../scripts/r08-4197/nominations.md) | Topologie et décisions GasLib v1, 2 859 nominations | Le 110 empêche un équilibre dans tous les cas sous la lecture stricte des dérivations | En autorisant une [baisse de stock](../../../scripts/r08-4197/inventory.md) sous Papay, 2 843 cas exclus en 24 h et 16 indécis |
| R18, R08 · [Hydrogène TransHyDE](transhyde/README.md) | Résultats SIMONE publiés en annexe | Pression masquée sur conduites étalonnées. Stock relatif sous états imposés. | Études rétrospectives, sans résolution globale ni chronométrage concurrent. |
| R18 · [Propriétés des corps purs](special-gas/e03/README.md) | Hydrogène normal et CO₂ purs | 151 densités et 74 célérités mesurées. Grille indépendante de 60 états sur trois propriétés. | Aucune extrapolation à la saturation, au mélange ou aux machines. |
| R03, R12 · [Transport Yamal](transient/yamal/README.md) et [débitmètres masqués](series/yamal-d02/holdout.md) | Conditions initiales complètes puis observation partielle | Séparer comparaison à GasTranSim, réglage sur A et évaluation sur B. | Séries synthétiques, sans qualification sur capteurs industriels. |
| R12 · [Boucles couplées](../../testing/estimation-d02-multiloop.md) | Trois boucles, deux après fermeture, mesures dégradées | Sur 20 pressions communes, erreur absolue moyenne de 15,790 Pa en instantané et de 15,249 Pa en fenêtre contre 885,158 Pa au maintien | Injections exploitables exactes, loi de perte commune au témoin et à l’inversion |
| R12 · [estimation sur une maille](../../testing/estimation-d02-mesh.md) | Banc synthétique sur 864 instants | Deux pressions cachées, biais de capteur, pertes d’observations et refus des îlots | Régimes successifs d’une boucle passive. Pas de comparaison sur réseau réel. |
| R05 · [réservoir couplé](transient/r05/README.md) | Deux nœuds, résistance sans volume et réservoir isotherme | Contrôler le débit, le stock et la pression par raffinement du pas et bilan de masse | Gaz idéal. Aucun stockage souterrain ni volume de conduite. |
| R06, R15 · [charge CPU](../../testing/cpu-budget.md) | Conteneur Linux et cgroup v2 | Vérifier le quota, l’affinité, les bibliothèques natives, le groupe Rayon et la concurrence des clients | Le plafond du service ne réserve pas les ressources des autres processus de la machine. |
| R05, R06 · [Restitution horaire](transient/b13/README.md) | Estimation temporelle sur rampe lente | Comparer les mêmes dates au pas imposé de 75 s. | Les extrema intermédiaires ne sont pas bornés. |
| R08 · [Transport sur 582 nœuds](benchmarks/temoin-582/README.md) | Douze heures, cinq stations en compression | Contrôler les bornes et le raffinement du calcul. | Variante synthétique, sans cartes industrielles des stations. |
| R05, R06 · [Mesures sur 135 nœuds](benchmarks/d14-full-networks/README.md) et [parallélisme](benchmarks/d14-full-networks/parallele.md) | GasLib-135, 3 533 cellules, 86 400 s | Contrôle d’identité des trajectoires et des binaires par paire. Mesures du délai, du CPU et de la mémoire. | Une passe exploratoire sur poste partagé ne vaut pas les 20 paires sur hôte dédié. |
| R08, R11 · [Planification à budget CPU fixe](planning/c12.md) | Huit variantes C11 et quatre politiques de concurrence | Contrôler le passé figé, les 360 kg de service, les stocks et les bilans. Décision identique sur les quatre politiques. | Cas court. Les grandes échelles nécessitent des essais séparés. |
| R07, R08 · [Transport global sur 4 197 nœuds](transient/c05/README.md) | Gaz global de sources multiples et profil synthétique | Comparer le transport de référence et la réduction C02 à horizon égal. Exiger 24 sorties et un bilan absolu à 10⁻⁷ kg. | Les 24 h sans réduction passent le bilan. Arrêt à 81 225 s avec 256 parcelles par conduite. Les deux scénarios présentent des violations de pression. |
| R01 · [révision de GasLib-39](../../testing/corpus/README.md) | Dix nominations, six bornes à zéro | Dix refus stricts et dix imports après arbitrage explicite. Contrôle du lien entre les octets examinés et la révision créée. | Aucune validation implicite des commandes ni de la faisabilité du réseau. |
| R05, R06 · [boucle vectorisée](benchmarks/b13-simd/README.md) | 3 533 cellules synthétiques, dix passages | Contrôler chaque empreinte et attester les instructions du binaire testé | Témoin de calcul local. Aucun gain du solveur établi. |
| R03, R05 · [estimateurs de pas](transient/b13/README.md) | Conduite avec inversion et manœuvres | Conserver les arrêts, comparer pression, débit et stock aux instants communs, mesurer les temps de bascule | L’estimation d’erreur locale ne borne pas la trajectoire. |
| R09, R11 · [transport sur 582](nominations/c12-582/README.md) | Nomination publiée et consignes explicites | Vérifier les marges, le stock et le débit, y compris les refus d’activation | Essai sur commandes imposées, sans garantie d’optimalité. |
| R02, R04 à R06 · [journées actives](transient/b14/journee.md) | Neuf journées nominales, de pointe ou avec indisponibilité | Réexécuter chaque cas à froid. Vérifier 24 sorties, les marges, les bascules, le bilan et le stock final. | Première campagne sur la version de reprise, cinq calculs atteignent l’horizon, aucun ne remplit tous les critères. |
| R02, R04 · [équilibre au départ](transient/b14/interface.md) | Calcul terminé, flux, import et rejeu d’une archive | Confronter les champs à ceux du service Rust. Conserver un diagnostic négatif et distinguer un champ absent. | Convergence finale, stationnarité initiale et respect des limites sont des contrôles distincts. |
| R13, R15 · [admission D09](../../testing/continuite-d09.md) | 13 soumissions et restauration à froid | Maximum de 6,301 s avant, 0,0192 s après. Lecture à 6,866 s et 24 sorties obtenues à 64,048 s après redémarrage. | Une comparaison instrumentée en mode debug. Pas de garantie de disponibilité sur site. |
| R13 à R15, R22 · [attestations et migration](../../testing/deploiement-e07.md) | Copies jetables des schémas 3, 4 et 5 | Contrôler les archives, le journal et les approbations après migration et les refus des versions incompatibles. Rejeter une réécriture coordonnée du dossier de transport. | L’attestation dépend de la copie qui contient son audit. Aucun droit de publication vers une installation. |
| R04, R05 · [station au départ](transient/b14/equilibre-initial.md) | Machines à entraînement gaz et électrique | Confronter les équations à zéro, les pas acceptés et les contre-exemples de commande et de vitesse modifiées | Les anciens états sans inconnues locales peuvent produire un faux refus du diagnostic. |
| R11 · [reprise du préfixe](planning/c12-prefix.md) | Huit cas du témoin C11, six pas imposés en commun | Comparer les trajectoires, les bilans et la décision à la résolution complète, avec des contre-exemples de paramètres et de calendrier modifiés | Hors transport de composition, thermique, rejets et adaptation du pas. |
| R12 · [estimation dynamique](series/d02-dynamic/README.md) | Quatre nœuds, frontière variable, cible réservée | Comparer les erreurs et la couverture des intervalles à la persistance selon les critères préalables. | Banc calculé indépendant, sans capteur de terrain. |
| R08, R09, R11 · [journée de transport](nominations/c12-day582/README.md) | Nominations modifiées par les hypothèses du banc | Maintien et redistribution conformes sur 288 pas chacun. Défaut cumulé de redistribution de 4,72 × 10⁻⁸ kg. | Commandes imposées et [prix fictif](nominations/c12-day582/cout.md), sans optimum. Le refus historique reste documenté. |
| R08 · [réserve de transport](transient/c05/reserve/README.md) | 4 197 nœuds, capacité commune contrôlée à chaque pas accepté | Vérifier les 324 pas comparables, les bilans de transport et la couverture journalière. | Cas tout ouvert, sans garantie de respect des bornes de pression. |
| R08 · [secteurs terminaux régulés](../../../scripts/r08-4197/radial.md) | 12 secteurs déduits des bornes du réseau à 4 197 nœuds | 90 corrections, aucun nouveau dépassement de pression, ancrages conservés | Stationnaire, consignes synthétiques, 669 nœuds et 1 967 conduites hors limites |
| R05 · [réservoir et conduite](transient/r05/pipe/README.md) | Résistance nulle, gaz idéal, sans convection | Vérifier séparément les transferts, les stocks, le bilan du système et le temps de tenue. | Exemple de couplage hors service, conditions idéalisées. |
| R05 · [réalimentation sur 24 h](transient/r05/pipe/day24/README.md) | Caractéristiques discrètes et contrôle séparé au premier retour acoustique | 432 000 kg livrés sur chacune des trois grilles, second passage identique | Réservoir idéal et conduite sans frottement, sans qualification d’un site réel |
| R11 · [comparaison des plans](planning/c11.md) | Rejeu de deux journées et d’une renomination | Refuser un coût déclaré sans relecture, une livraison compensée en retard et la baisse du stock de départ. | La comparaison porte sur les intervalles restitués. Le banc C11 reste distinct. |
| R10 · [capacité avec machines](nominations/c08/active/README.md) | Trois nœuds, coûts et commandes fixés | Confronter la borne du graphe, la pression, le combustible, le service et les investissements actualisés à la référence analytique. | Cas synthétique, sans optimisation continue du parc. |
| R04, R06 · [réglages des stations](transient/b14/calibrage.md) | Cribles indépendants à 11, 40 et [135 nœuds](transient/b14/commandes135.md) | Comparer les départs, les pointes et les indisponibilités au banc de 24 h. | Les hypothèses de rendement d’une copie dérivée du 135 restent exclues des commandes de l’original. |
| R02, R06 · [lecture des journées](../../testing/etude-b14.md) | Fichier de référence et empreinte inconnue | Vérifier les réglages réellement soumis et le rejeu des refus. | L’empreinte porte sur les entrées, sans garantie de convergence. |
| R02, R06 · [rapprochement F1](../../testing/temps-etude-f1.md) | Trois variantes par taille et deux services séparés | Contrôler les durées, le stock, les révisions et la couverture. Écarter une preuve incomplète. | Les seuils de temps sont internes et provisoires. |
| R11 · [service massique par créneau](planning/c11-service.md) | Deux sorties, erreurs initiales opposées, essais sur les deux lois et mesure construite | Exiger 60 kg par client et par minute après reprise et rejeter deux écarts opposés de 35,355 g introduits dans le registre. | Le contrôle massique ne qualifie ni l’énergie ni la composition livrées. |
| R01, R04 · [unités et retraits](transient/b14/nomination135.md) | Profils de demande de trois journées sur 135 nœuds | Rapprocher 7 425 valeurs des volumes XML et déceler un écart local à somme constante. | La demande est indépendante du service réalisé. |
| R16 · [formation guidée](../../testing/formation-e01.md) | Deux participants sur un poste isolé | Comparer les archives issues de la console et du fichier de référence puis rejouer les décisions. | Rôles déclarés pour cet exercice. Aucune commande réelle. |
| R02, R06 · [variante après rejeu](../../testing/etude-b14.md) | Dossier rejoué, y compris sans sortie et sans état accepté | Vérifier le fichier, la révision, le calendrier et les paramètres des trois candidats. Refuser toute attribution incertaine. | Départ stationnaire, jusqu’à 135 nœuds, 512 ouvrages, 24 h et 289 instants hydrauliques distincts par variante. |
| R01, R02, R06, R11 · [lecture des études](../../testing/parcours-etude.md) | Naviguer du calcul à la décision et identifier la sortie proche de sa limite | Contrôler le réseau, la révision du rejeu, la conversion des pressions et les refus sur ordinateur et mobile. | La marge porte sur les sorties documentées. La dernière sortie publiée peut précéder la fin demandée. |
| R03 · [fermeture sur pression calculée](transient/isolation-r03.md) | Conduite acoustique et vanne amont, trois maillages | Vérifier le retard de fermeture, la décroissance des erreurs, le bilan du tronçon isolé et un seuil hors atteinte. | Cas analytique avant retour de l’onde de fermeture. |
| R03 · [bascule de régulateur](transient/b05/regulateur-r03.md) | Conduite acoustique avec limite de débit et pression aval | Deux bascules encadrées chacune sur 31,25 ms au pas le plus fin | Cinq discrétisations sur trois secondes, sans frottement |
| R04 · [puissances importées](stations/entrainements-r04.md) | Turbine et moteur à gaz, lecture des mesures XML | Vérifier les conversions, la puissance mécanique, le combustible et le refus explicite d’une entrée chimique insuffisante. | Points du catalogue, sans validation du transitoire, ni recalage de la loi du 135. |
| R02, R06 · [passation du 40](../../testing/passation40/grille-operateur.md) | Trois variantes, une autre installation, une pièce délibérément modifiée | Confronter les archives, les trois exports et le relevé des pressions et du stock. Consigner séparément les aides et le refus. | Le lecteur de valeurs seul ne conclut ni à l’autonomie ni à la validité physique. |
| R14 · [relecture des pertes](../../testing/incidents-d05-pertes.md) | 627 créneaux réservés | Reconstituer les bilans et les ensembles de sections possibles, en conservant les périodes sans bilan. | 5 pertes sur 7, 3 localisations uniques et 2 ambiguës à la première alarme. |
| R15 · [continuité après restauration](../../testing/recette-d10.md) | Rapport D09 v2 | Rejeter une entrée différente sous le même identifiant et une restauration partielle des correspondances ou de la fraîcheur. | La consolidation ne certifie pas la provenance commune des exécutables. |
| R23 · [intervalles incompatibles](hydrates-e08/inversions/README.md) | Incertitudes archivées de pression et de température | Vérifier les inversions avant interpolation et les bords des deux exclusions. | Conserver une réponse indéterminée dans les deux bandes. Aucun diagnostic de dépôt. |
| R18 · [rapprochement ligne à ligne](special-gas/e03/precision/README.md) | 151 densités H₂ et 74 célérités CO₂ | Reconstruire les propriétés en SI, apparier les 225 lignes Rust et examiner les 14 dépassements d’incertitude H₂. | Corps purs dans les domaines déclarés. La reconstruction réutilise les coefficients de GERG. |
| R06 · [comparaison du nominal et de la pointe](../../testing/etude-b14.md) | Deux dossiers de la même révision | Rapprocher les valeurs affichées et exportées des deux réponses de rejeu. | La comparaison utilise les seules sorties communes, sans interpolation. |
| R11 · [deux vitesses à demande identique](transient/b14/choix40.md) | Méthane pur, 29 clients et 24 h, historique commun jusqu’à midi | Contrôler 696 masses horaires, les débits de fin de pas, le combustible, le stock et le second passage | Aucun classement si le service ou les hypothèses divergent |
| R11 · [J et J+1 sur le 40](planning/plan49.md) | Profils interpolés sur 25 puis 24 h, deux vitesses de station | 300 pas communs, 588 par variante, 29 sorties vérifiées, deux exécutions concordantes | Pas de tarif ni de provenance à l’ancre, aucun classement économique |
| R03, R04, R07, R12 · [données synchronisées](series/README.md#réserver-les-mesures-pour-la-validation) | Réseau instrumenté | Recherche et contrôle de recevabilité disponibles | Aucun résultat de réseau instrumenté complet retenu à ce jour |

## Contrôles de transition du lot L0

Ces sentinelles ont été exécutées sur la branche L0 avant le retrait du moteur 0.2.x. Elles contrôlaient la distinction entre un état exploitable et un calcul inachevé. [Révision testée de L0](https://github.com/Improba/gazflow/tree/18dab6a)

| Cas | Entrée | Résultat attendu | Test |
|---|---|---|---|
| N-1 non convergé | Itéré de Newton retourné avec un résidu supérieur à la tolérance | Cas compté parmi les non résolus | `contingency_does_not_count_an_unconverged_iterate_as_held` (test retiré avec le moteur 0.2.x) |
| Capacité à charge partielle | Continuation plafonnée en dessous de la charge demandée | Fraction de débit indisponible | `study_sink_does_not_report_a_fraction_at_unconverged_nomination` (test retiré avec le moteur 0.2.x) |
| Reconstruction d'un point IPOPT | Même pression aux deux extrémités d'une conduite horizontale, demande de 3 Nm³/s, résidu annoncé de 0,000001 Nm³/s | Le bilan recalculé aux pressions publiées vaut environ 3 Nm³/s. Le résultat est non résolu. | `ipopt_rejects_an_inconsistent_residual_at_the_published_pressures` (test retiré avec le moteur 0.2.x) |
| Comparaison TRR154 | Pressions identiques à la référence | Le test accepte un écart nul | `test_trr154_steady_smoke_accepts_exact_pressure_match` (test retiré avec le moteur 0.2.x) |

Le [protocole historique](../../archive/v1/validation.md) décrit les seuils de non-régression de la version 0.2.x.

## Qualité stationnaire L8a

| Cas synthétique | Contrôle indépendant |
|---|---|
| Deux sources de 500 mol/s chacune, CH₄ et H₂ | 50 % molaire de H₂ à la sortie et PCS molaire égal à la demi-somme des deux PCS purs. |
| Même alimentation sur un petit réseau maillé | Résidu molaire normalisé par constituant au plus 10⁻¹⁰. Sens du débit, composition des branches et masse volumique locale vérifiés. |
| Livraison en énergie, composition des entrées modifiée | Puissance soutirée et conversion du débit aux conditions de comptage. |
| Gaz uniforme ou deux sources à des températures différentes | Rejeu hydraulique homogène bit à bit. Température de mélange vérifiée par bilan enthalpique. |
| Combustible local d’une station | Consommation établie par le PCI massique du mélange à l’aspiration ou de l’H₂ fourni par le nœud externe, d’après les valeurs molaires à 0 °C de l’ISO 6976. Débit de combustible à 10⁻¹⁰ relatif, bilan des deux ports et recette livrée contrôlés. [Essai sur une station](../../../back/crates/gazflow-core/tests/steady_l5c.rs) |
| Table EOS à deux recettes sources | Solution maillée à 50 % molaire d’H₂. Pressions et masse volumique de maille à 10⁻⁶ relatif de GERG direct. Une recette hors du segment CH₄/H₂ rend le problème mal posé. |

[Essais du lot](../../../back/crates/gazflow-core/tests/steady_quality.rs) · [Hypothèses et unités](../model/06-quality-energy.md)

## Lois locales des organes L5a

| Organe | Cas de référence | Portée du test |
|---|---|---|
| Clapet et régulateur | Tables de vérité, chute de 70 à 20 bar, cascade, partage avec ou sans statisme, modes aux frontières | Résidus locaux et contraintes, dérivées et complémentarité. [Tests locaux](../../../back/crates/gazflow-core/tests/complementary_elements_l5a.rs) |
| Vanne à Cv | Calcul manuel CEI 60534 en sous-critique et au blocage sonique, sens direct et inverse | Débit massique, contraintes, domaine et dérivées à la transition. [Tests Cv](../../../back/crates/gazflow-core/tests/cv_valve.rs) |

Les 21 [essais de réseau](../../../back/crates/gazflow-core/tests/steady_l5a.rs) couvrent les bilans massiques, la commutation depuis un départ dans deux modes incorrects, les zones flottantes et les bornes actives. Une dérivation de débit entre deux régulateurs idéaux à même consigne produit un diagnostic nommé. Des plafonds individuels qui imposent le partage produisent une solution. La [fiche de validation](diagnostics/network-regulation-l5a/README.md) donne les valeurs attendues et les références.

## Stations de compression L5b et L5c

| Étude | Observation vérifiée |
|---|---|
| GasLib-11 et 24, stations en service | Huit itérations à froid pour chaque étude. Marges de machine et consommation de carburant contrôlées sur les commandes et débits de frontière publiés. [Études synthétiques sur réseaux complets](stations/service.md) |
| GasLib-40 et 135, comparaison V4 | Écarts sur toutes les pressions et tous les débits signés, vérification indépendante des points GasModels et contrôle des limites aux ports. [Protocole, conditions et maxima](stations/README.md) |
| GasLib-582, nomination mild_618 | Échec structurel nommé, puis échec de convergence après coupures avec le déséquilibre signé au nœud. Stationnaire direct : des stations en parallèle à consigne identique se partagent le débit selon leurs poids ([partage entre stations](../model/04-station-control.md#stations-de-réseau-en-parallèle)). NoVa : `not_found`, l'ancre couvrant le combustible ; chacune des 76 combinaisons de décisions du `.cdf` est écartée avec une raison nommée (voir la [fiche des nominations](nominations/README.md)). [Diagnostic v2 et contre-épreuve historique](diagnostics/compressor-bypass-582/README.md) |
| Rapport et dérivées des stations | Trois témoins historiques rouges et sentinelles v2 du débit, de la consigne effectivement active et de la dérivée en saturation. [A-M13, A-M17 et A-M18](diagnostics/legacy-station-reports/README.md) |

## Import et intégrité des données L3

| Contrôle | Référence | Résultat et sentinelle |
|---|---|---|
| Réseaux et équipements des six instances GasLib | 16 empreintes du corpus, topologies et catalogues publiés | Lecture de 11, 24, 40, 135, 582 et 4197 nœuds, conservation des gaz, ζ et cartes. `published_topologies_and_catalogs_load_without_normalizing_mixed_densities` |
| Nominations et pressions | Bornes GasLib, densités normales déclarées et référence de pression explicite | Une borne reste une borne. Une densité absente demande une valeur explicite. `gaslib4197_needs_declared_outlet_densities` |
| Consigne de régulateur local | Alternative `pressureSet` ou différentiels dans `Gas.xsd` | 20 barg donnent 2 101 325 Pa absolus avec l’atmosphère de référence. `local_regulator_setpoint_and_terminal_losses_survive_network_import` |
| Cartographie | CSV, GeoJSON, Shapefile et corpus d’erreurs topologiques | Identifiants, unités, projection, longueurs géodésiques et erreurs nommées. `projected_shapefile_uses_prj_and_rejects_conflict`, `named_diagnostics_for_mixed_geojson_topology_corpus` |

[Modèle de données](../../architecture/data-model.md) · [Guide cartographique](../../architecture/cartographic-import.md) · [Empreintes des fichiers](../../testing/references/gaslib-import.sha256)

## Contrats de fondation L1

| Cas | Référence | Test ou cible |
|---|---|---|
| Pression absolue et relative, débit orienté, conditions de volume | Valeurs SI explicites et conversions réversibles | `gazflow-core --test foundations` |
| Diagnostic de convergence et provenance | Bornes des options et empreintes des entrées | `gazflow-core --test foundations` |
| Isolement du calcul | Bibliothèque sans accès à l’environnement d’exécution, au stockage et au web | `gazflow-core --test architecture` |
| Dérivation locale et absence d’allocation | Polynômes à gradient et hessien fermés | Tests `real`, `elements` et `ad_no_alloc` |
| LU creuse sur une selle de 100 000 inconnues | Résidu du système, remplissage, médianes de la base Git | Banc Criterion `sparse_saddle` |

## Propriétés du gaz L2

| Cas | Niveau | Référence | Tolérance et écart | Test |
|---|---|---|---|---|
| [Grille GERG](cases/gerg-nist-grid/README.md) | V2 | NIST AGA8 Partie 2 en C++, 294 états et 10 grandeurs | `1e-6` relatif par grandeur et par état, seuil satisfait | `gas_validation::nist_gerg_grid_replaces_legacy_pr78_and_threshold` |
| [Recoupement GERG et HEOS](cases/gerg-nist-grid/recoupement-heos.md) | V2, recoupement | CoolProp HEOS | Diagnostic distinct, 42 états où le flash libre HEOS échoue conservés | Cas NIST et sortie HEOS séparée |
| [Propriétés binaires CH₄/H₂](h2-binary-thermophysics/README.md) | C01, confrontation expérimentale | 391 densités ThermoML et neuf célérités mesurées | Accord GERG Rust/C++ à `1e-6` relatif. Biais et écarts aux mesures décrits par domaine et rapportés aux incertitudes publiées | `scripts/validate-h2-binary.py` |
| Continuité de ρ en H₂ | T2 | Dérivées unilatérales du même GERG, à 70 bar et 288,15 K | Limites gauche et droite en accord sur la grille au pas de 1 % | `gas_validation::gerg_density_has_no_blend_breakpoints_in_hydrogen` |
| [Viscosité des mélanges H₂/CH₄](cases/viscosity-owuna/README.md) | V2 | 15 mesures de viscosimètre capillaire, Owuna et al. (2024) | Incertitude élargie et dispersion de la corrélation, écart maximal 4,04 % | `gas_transport::viscosity_matches_independent_capillary_measurements` |
| Tables pression, pression-température et simplexe | V2, différentiel | GERG évalué directement sur des grilles fines indépendantes | `1e-6` relatif sur Z. Écarts maximaux `3,46e-10`, `1,29e-8`, `4,59e-8` | `gas_tables` |
| Spline locale ternaire isotherme | V2, différentiel | GERG évalué directement sur 27 541 sondes à chacune de huit isothermes du ternaire CH₄/H₂/N₂ | `1e-6` relatif sur Z, écart maximal `8,406e-7`. Raccords, dérivées en bord et hors nœud vérifiés | `local_gas_table` et exemple `simplex_local_validation -- --api` |
| Splines locales pour recettes isothermes générales | V2, différentiel | GERG évalué sur gaz H/H₂ et gaz H/H₂/gaz B à 250, 288,15 et 350 K | Z relatif, maxima de calibration `4,75e-7` et `4,87e-7`, contrôlés sur une seconde grille. Refus CO₂/H₂ à 250 et 288,15 K | `local_isothermal_sources`, exemple `local_source_validation` |
| Tables locales thermiques de mélanges | V2, différentiel | GERG sur CH₄/H₂ et CH₄/H₂/N₂ de 250 à 350 K, pression et fractions variables | Calibration à 31 nœuds de température, maxima relatifs sur Z `4,769e-7` et `8,303e-7`. Grille ternaire indépendante `2,417e-7`. Refus en cas de dépassement mémoire ou d’échec de calibration | `local_thermal_table`, exemple `verify_thermal_local` |
| [Coût thermique des mélanges](../model/01-gas.md#tables-thermiques-locales-à-plusieurs-sources) | TP | Criterion, 64 états variables en pression, température et composition | Bernstein binaire et ternaire `1,659 / 4,883 µs`. Spline locale `0,304 / 0,836 µs` à la répétition pour Z et ses dérivées, cible non confirmée | `gas_eos` et diagnostic `thermal_local` |
| [Propriétés calorifiques](../model/calorific-iso6976.md) | V2 | Classeur de l'annexe D d'ISO 6976:2016, trois recettes | `2e-12` relatif au calcul du classeur, seuil satisfait | `calorific::annex_d_dry_and_wet_gases` |
| [Coût de GERG direct et tabulé](../model/01-gas.md#coût-dévaluation) | TP | Criterion, GERG direct à 1, 5 ou 21 constituants et six configurations tabulées | Z avec gradient et Hessien à 0,111 / 0,088 / 1,236 / 0,130 / 0,058 / 0,123 µs pour une cible de 0,2 µs, écart restant sur Bernstein | `cargo bench -p gazflow-core --bench gas_eos` |

## Thermodynamique des machines L5b

| Cas | Référence | Contrôle |
|---|---|---|
| T_CS2_M4 à 5 200 tr/min et 4 m³/s | Coefficients GasLib-11 et état de méthane NIST à 25 bar et 300 K | 3,131082 MW à l'arbre et 322,0693 K en sortie par le bilan d'enthalpie (322,6620 K avec l'ancienne forme fermée). [Calcul indépendant](../model/04-stations.md) |
| Même point, variante isentropique GERG | C++ NIST à la pression de refoulement, inversion d'entropie et d'enthalpie | 39 219,20530 J/kg et 322,06886 K. [Test](../../../back/crates/gazflow-core/tests/machine_thermo.rs) |
| Carte turbo et enveloppe | Polynômes GasLib-11 à 5 200 tr/min, interpolation entre deux vitesses mesurées | 39,22017056 kJ/kg, rendement 0,84043116736. [Carte et marges](../model/turbo-gaslib.md) |
| Piston nominal | Cylindrée, vitesse, couple et taux, enregistrement GasLib-582 | Quatre cas, dont dérivées et limites dont la convention reste ouverte. [Piston](../model/piston-gaslib.md) |
| Entraînements et carburant | Mesures du moteur gaz GasLib-582 et 16 points de turbine GasLib-4197 | Écart maximal de puissance de 0,865 kW sur la turbine. Essais électriques synthétiques et contrôle d'import à neuf coefficients. [Entraînements](../model/04a-drives.md) |

## Transport transitoire de constituants L8b

| Cas | Niveau | Référence | Tolérance et contrôle |
|---|---|---|---|
| Front dans deux conduites en série | V1 | À débit uniforme de 2 kg/s, les inventaires de 4 et 6 kg donnent des temps de vol de 2 et 3 s. | Composition pure de chaque côté du front jusqu’à l’arrivée à 5 s, largeur de front nulle, 10⁻¹⁰ pour les bilans. |
| Inversion et soutirages simultanés | V1 | Intégrale des débits de port et quantités de matière des tranches pures. | 2 kg d’H₂ restitués après inversion. Deux soutirages partagent la dernière tranche sans la doubler, bilans à 10⁻¹⁰. |
| Jonction maillée et combustible interne ou externe | V1 | Entrées équimolaires CH₄/H₂, recirculation instantanée et partages massiques prescrits. | 50 % molaire d’H₂ en livraison, moles soutirées par les stations et résidus constituants à 10⁻¹⁰. |
| Fusion et reprise | T2 | Somme des quantités de matière avant fusion et journal d’état sérialisé. | Masse et moles conservées, reprise valide à topologie identique, états invalides refusés. |

[Essais du transport de constituants](../../../back/crates/gazflow-core/tests/transient_transport.rs) · [Essais du couplage hydraulique](../../../back/crates/gazflow-core/tests/transient_quality_coupling.rs)

## Thermique transitoire des tranches L7b

| Cas | Niveau | Référence | Tolérance et contrôle |
|---|---|---|---|
| Tranche advectée en conduite horizontale | V1 | À débit et capacité thermique constants, écart au sol atténué par `exp(−π D U L/(ṁ cₚ))` après le temps de vol. | Température moyenne livrée à 10⁻⁶ relatif. Affinement par deux du pas sur une injection en rampe, diminution de l’erreur d’un facteur supérieur à 1,8. |
| Trajectoire matérielle adiabatique avec pression uniforme variable | V1 | Gaz idéal de capacité thermique constante, `T₂/T₁ = (p₂/p₁)^(R/cₚ)`. Volume massique prescrit par l’EOS. | Affinement temporel du travail de pression. Le travail de chaque intervalle égale le volume courant multiplié par la variation de pression, à 10⁻¹² relatif. |
| Mélange sur une jonction, compression refroidie et laminage | V3 | Débits imposés, enthalpies directes GERG des entrées, du combustible et du flux refoulé. | Conservation de l’enthalpie au mélange et dans l’organe adiabatique à 10⁻¹⁰ relatif. Bilan séparé du combustible et de l’apport station. |
| Conduite fermée avec échange au sol | V1 | Gaz idéal horizontal, débit nul, capacité thermique constante. | Relaxation exponentielle à 10⁻⁶ K. À la reprise, la pression suit la nouvelle température au linepack conservé. |
| Mise en pression par TR-BDF2 | V3 | Variation de pression uniforme, volume géométrique connu. | Travail de pression à 10⁻⁶ J, bilan interne à 10⁻¹⁰ de l’échelle énergétique augmenté du défaut hydraulique certifié. |
| Calendrier, sens d’écoulement et état thermique initial | V3 | Surcharges temporaires de température, inversion d’un soutirage, reprise d’un profil stationnaire. | Redémarrage en Euler aux sauts, température exigée pour l’injection après inversion, densités initiales calculées sur chaque côté des mailles. |

[Essais du suivi thermique](../../../back/crates/gazflow-core/tests/transient_thermal_transport.rs) · [Essais du couplage thermique au réseau](../../../back/crates/gazflow-core/tests/transient_thermal_coupling.rs) · [Hypothèses de la thermique](../model/05-thermal.md)

## Sorties transitoires à la demande

Le [test de contrat v2](../../../back/crates/gazflow-server/tests/api_v2/extended.rs) compare les sorties à 20, 80 et 120 s aux mêmes pas de la trajectoire complète à calendrier identique. Il impose l’égalité des objets JSON et vérifie le dernier instant accepté après interruption en HTTP, par WebSocket et au rejeu. Les essais de thermique avec qualité et d’événements conditionnels contrôlent également la sélection de l’état final seul.

Le cas synthétique de 24 h utilise une conduite de 1 km et une pression d’entrée qui décroît linéairement de 50 à 49,9 bar absolus. Les deux calculs imposent un pas de 60 s et les mêmes fins de pas horaires. Le test vérifie l’égalité de l’estampille et des 24 résultats horaires avec les pas correspondants de la série complète. Il contrôle aussi les instants exportés en CSV et la relecture du JSON.

Sur ce cas, le 15 décembre 2026, l’export JSON complet de 1 440 pas occupait 588 534 octets, contre 11 030 octets pour les 24 sorties horaires. Ce gain de 98,1 % concerne la taille du fichier sur ce réseau. Le solveur a accepté 1 440 pas dans les deux modes. Pour reproduire la mesure depuis la racine du dépôt, exécuter la commande suivante.

```bash
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-server --test api_v2 hourly_exports_preserve_the_full_day_at_common_breakpoints -- --nocapture
```

## Comparaisons des cas neutres

Chaque fiche relie la donnée d'entrée, la sortie indépendante et la commande de régénération. V1 désigne une solution analytique, V2 une propriété de gaz, V3 vérifie le schéma numérique par la théorie (solution manufacturée, conservation, ordre de convergence ou propagation d’une onde). V4 compare le calcul à un second logiciel ou aux courbes d’un benchmark publié. Avant la comparaison, vérifier que les lois de frottement, l'équation d'état, les conditions de référence, l'orientation et les unités sont identiques. Une observation calculée avec une autre fermeture doit faire l'objet d'un recoupement distinct.

Le rapport compare chaque champ selon son pointeur JSON. Le rapport écart/seuil vaut zéro si les valeurs coïncident et dépasse un en cas d'échec. La comparaison analytique du réseau pandapipes vérifie l'oracle indépendamment du solveur GazFlow.

Les [références transitoires](transient/README.md) précisent quelles pressions et quels débits existent pour Cha09, TRR154 et le triangle d’Osiadacz. Une valeur initiale seule permet de tester l’initialisation.

| Référence documentaire | Niveau | Statut | Suite au lot L6 |
|---|---|---|---|
| [Triangle d’Osiadacz](transient/osiadacz_triangle/README.md) | V4 | Référence partielle | Pressions graphiques Osiadacz, débits graphiques Pambour et SIMONE, paramètres de fermeture et base massique à documenter avant une comparaison qualifiante. |

Le profil rapide Rust a pris 0,74 s, lancement du conteneur compris, lors d'une mesure unique sur un poste de développement après compilation le 4 décembre 2026, sans contrôle de la charge de la machine : c'est un ordre de grandeur, non une valeur de référence. La CI mesure sa durée avec un plafond de 60 s.

Pour les quatre cas V4 GasLib, la matrice indique les itérations réellement
effectuées par le solveur sans état initial fourni. La CI exige au plus
15 itérations à froid et vérifie aussi les tolérances de pression et de débit.

Les [études de nomination](nominations/) publient les deux scénarios de démonstration, les comparaisons GasModels sur les nominations complètes et le verdict de recherche sur `mild_618`.

La suite `nova_verify` couvre le débit de l’ancre, les bornes, la monotonie et les indisponibilités sur réseaux synthétiques. [Cas et interprétation](../model/08-nova.md)

La suite `calibration_l10` couvre les critères du lot L10, qui évaluent un ajustement sur plusieurs états.

| Essai de calibration | Critère | Résultat dans Docker |
|---|---|---|
| Expérience jumelle à six mesures | Les deux rugosités connues appartiennent à leur intervalle, quatre lignes refusées sont tracées. | Rang 2/2, conditionnement 1,5594, les deux intervalles couvrent les valeurs de référence. |
| Une mesure de pression | Signaler un manque d’information pour estimer deux rugosités. | Rang 1/2, covariance et intervalles absents. |
| Rendement d’une conduite horizontale | Retrouver 0,86 à 10⁻⁶ près et reconnaître une borne supérieure. | Rendement dans la tolérance. La borne à 0,80 est active, covariance et intervalle absents. |

[Cas, données et interprétation](../model/09-calibration.md#validation).

La matrice ci-dessous compte 25 comparaisons : 24 réussies et 1 recoupement entre modèles (CoolProp HEOS, seuil descriptif, non qualifiant). Les durées de calcul et de bancs citées dans cette page et dans la [fiche numérique](../model/07-numerics.md) ont été mesurées sur des postes de développement dont la charge n'était pas toujours contrôlée ; seules celles que la fiche donne pour un poste calme sont comparables entre elles.

<!-- validation-matrix:start -->
| Cas | Niveau | Comparaison | Référence | Tolérances | Écart max / seuil | Statut | Détail |
|---|---|---|---|---|---|---|---|
| [gerg-nist-grid](cases/gerg-nist-grid/README.md) | V2 | GazFlow | NIST AGA8 Part 2 C++ GERG-2008 | voir le cas | 5.577e-8 | Réussi | 2940/2940 conformes |
| [v1_dead_end_open_valve](cases/v1_dead_end_open_valve/README.md) | V1 | GazFlow | closed_form | 1e−8 relatif, absolu si zéro | 1.899e-8 | Réussi | 7/7 conformes |
| [v1_equal_end_pressures](cases/v1_equal_end_pressures/README.md) | V1 | GazFlow | closed_form | 1e−8 relatif, absolu si zéro | 0.000e0 | Réussi | 3/3 conformes |
| [v1_horizontal](cases/v1_horizontal/README.md) | V1 | GazFlow | closed_form | 1e−8 relatif, absolu si zéro | 1.899e-8 | Réussi | 3/3 conformes |
| [v1_hydrostatic_column](cases/v1_hydrostatic_column/README.md) | V1 | GazFlow | closed_form | 1e−8 relatif, absolu si zéro | 0.000e0 | Réussi | 3/3 conformes |
| [v1_incline](cases/v1_incline/README.md) | V1 | GazFlow | closed_form | 1e−8 relatif, absolu si zéro | 0.000e0 | Réussi | 3/3 conformes |
| [v1_laminar](cases/v1_laminar/README.md) | V1 | GazFlow | closed_form | 1e−8 relatif, absolu si zéro | 6.890e-2 | Réussi | 3/3 conformes |
| [v1_loop](cases/v1_loop/README.md) | V1 | GazFlow | closed_form | 1e−8 relatif, absolu si zéro | 3.850e-4 | Réussi | 6/6 conformes |
| [v1_parallel](cases/v1_parallel/README.md) | V1 | GazFlow | closed_form | 1e−8 relatif, absolu si zéro | 2.072e-7 | Réussi | 4/4 conformes |
| [v1_series](cases/v1_series/README.md) | V1 | GazFlow | closed_form | 1e−8 relatif, absolu si zéro | 2.594e-4 | Réussi | 5/5 conformes |
| [v1_zero_branch](cases/v1_zero_branch/README.md) | V1 | GazFlow | closed_form | 1e−8 relatif, absolu si zéro | 1.899e-8 | Réussi | 5/5 conformes |
| [v2_coolprop_heos](cases/v2_coolprop_heos/README.md) | V2 | GazFlow GERG-2008 | NIST AGA8 Part 2 C++ GERG-2008 | voir le cas | 1.898e-9 | Réussi | 189/189 conformes |
| [v2_coolprop_heos](cases/v2_coolprop_heos/README.md) | V2 | GazFlow GERG-2008 | CoolProp HEOS | voir le cas | 6.232e1 | Recoupement entre modèles | 179/189 conformes au seuil descriptif de 0,1 % |
| [v2_isenthalpic_throttle](cases/v2_isenthalpic_throttle/README.md) | V2 | GazFlow | CoolProp HEOS | voir le cas | 8.472e-2 | Réussi | 3/3 conformes |
| [v4_gasmodels_horizontal](cases/v4_gasmodels_horizontal/README.md) | V4 | Contrôle de l’oracle | closed_form | voir le cas | 1.899e-10 | Réussi | 3/3 conformes |
| [v4_gasmodels_horizontal](cases/v4_gasmodels_horizontal/README.md) | V4 | GazFlow | GasModels.jl WPGasModel / Ipopt | voir le cas | 0.000e0 | Réussi | 3/3 conformes |
| [v4_morgen_cha09_period](cases/v4_morgen_cha09_period/README.md) | V4 | GazFlow | morgen ode_end / imex1 | voir le cas | 5.674e-1 | Réussi | 16/16 conformes |
| [v4_pandapipes_gaslib11](cases/v4_pandapipes_gaslib11/README.md) | V4 | GazFlow | pandapipes | voir le cas | 6.265e-8 | Réussi | 20/20 conformes, Newton à froid 3/15 |
| [v4_pandapipes_gaslib135](cases/v4_pandapipes_gaslib135/README.md) | V4 | GazFlow | pandapipes | voir le cas | 3.158e-5 | Réussi | 276/276 conformes, Newton à froid 8/15 |
| [v4_pandapipes_gaslib24](cases/v4_pandapipes_gaslib24/README.md) | V4 | GazFlow | pandapipes | voir le cas | 9.810e-6 | Réussi | 45/45 conformes, Newton à froid 4/15 |
| [v4_pandapipes_gaslib40](cases/v4_pandapipes_gaslib40/README.md) | V4 | GazFlow | pandapipes | voir le cas | 3.884e-6 | Réussi | 79/79 conformes, Newton à froid 5/15 |
| [v4_pandapipes_three_nodes](cases/v4_pandapipes_three_nodes/README.md) | V4 | Contrôle de l’oracle | closed_form | voir le cas | 0.000e0 | Réussi | 5/5 conformes |
| [v4_pandapipes_three_nodes](cases/v4_pandapipes_three_nodes/README.md) | V4 | GazFlow | pandapipes | voir le cas | 3.334e-10 | Réussi | 5/5 conformes |
| [v4_trr154_gaslib11_initial](cases/v4_trr154_gaslib11_initial/README.md) | V4 | GazFlow | Intégrale analytique p² avec entrées TRR154 FAU | voir le cas | 1.599e-8 | Réussi | 14/14 conformes |
| [viscosity-owuna](cases/viscosity-owuna/README.md) | V2 | GazFlow | Owuna et al., capillary viscometer | voir le cas | 7.074e-1 | Réussi | 15/15 conformes |

<!-- validation-matrix:end -->
