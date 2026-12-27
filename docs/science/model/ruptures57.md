# S1. Sauts de commande et changements de régime

Cette fiche concerne une conduite intacte. Les références sont une intégrale
analytique, des bilans et des essais numériques construits. Elles ne couvrent
aucune rupture de canalisation et aucune mesure sur réseau instrumenté.

## Pourquoi le bilan pouvait fermer avec 84,85 kg manquants

Une conduite de 1 000 m et de diamètre 1 m contient un gaz parfait au repos
à 3 MPa et 300 K. Le stockage est isotherme, avec `R = 500 J/(kg K)`. À partir
de zéro, le débit imposé en entrée est de 2 kg/s, la sortie est fermée.
Le [témoin](../../../back/crates/gazflow-core/tests/transient_discontinuities.rs)
exige `2 × 120 = 240 kg` d’augmentation du stock à 120 s. Il compare séparément
l’intégrale prescrite, la quadrature hydraulique, les masses des demi-volumes
recalculées à partir des états et, avec transport, le stock des parcelles.
Le seuil absolu est de 10⁻⁷ kg pour ce banc.

Le premier poids de [TR-BDF2](../../../back/crates/gazflow-core/src/transient/integrator.rs)
vaut `w₀ = √2/4`. La primitive `step_tr_bdf2` reçoit le débit mémorisé et les
deux conditions d’étage. Avec un débit initial de 0 et deux étages à 2 kg/s,
elle intègre `120 × (0 × w₀ + 2 × (1 − w₀)) = 155,147186258 kg`.
Le déficit de 84,852813742 kg vient de la trace gauche utilisée dans le
premier terme. Le résidu de continuité compare le stock à cette même somme.
Il peut donc être très petit malgré l’erreur sur la consigne.

Ce témoin montre une erreur de sélection du premier schéma dans une étude
qui impose le palier dès `0+`. Un appel isolé à la primitive sans indication
de discontinuité ne permet pas de déduire la trace droite à `0+`. Pour un
appel direct, prendre Euler à la rupture, puis transmettre l’état accepté à
TR-BDF2. Le test négatif conserve l’appel brut. Une rampe de 0 à 2 kg/s
sur 120 s imposerait 120 kg et changerait l’expérience.

## Convention de calendrier et de reprise

- L’échantillon à une rupture termine l’intervalle avec la valeur à gauche.
  La commande à droite gouverne le suivant. Une rampe peut coïncider avec un
  saut. Son extrémité est la limite gauche, puis le nouveau palier commence.
- Dans [le calendrier](../../../back/crates/gazflow-core/src/transient/schedule.rs),
  la première entrée de `with_left_limits` donne la loi antérieure à zéro.
  La [préparation de l’étude](../../../back/crates/gazflow-study/src/schedule.rs)
  y conserve la base avant toute surcharge de profil. Une injection omise
  à un nœud libre vaut zéro. Une étude dont le premier profil diffère de la
  base peut donc avoir une autre empreinte des conditions aux limites.
- Pour la composition et la température injectées, le permanent utilise les
  valeurs de base. Une surcharge à 0 s qui modifie une de ces valeurs
  déclenche la reprise Euler. Le contrôle hydraulique de départ convertit
  les injections en volume normal avec la composition à droite. Une table
  de surcharges vide à une date ultérieure rétablit les valeurs de base.
- Sans déclaration distincte, le [contrôle de départ](../../../back/crates/gazflow-core/src/transient/study/initial.rs)
  vérifie aussi le bilan nodal aux frontières de débit en contact avec les
  conduites, après contraction des liaisons sans perte. Il considère séparément
  chaque groupe porteur d’une entrée, d’une sortie ou d’une consigne massique.
  Les groupes à pression imposée ont un débit libre. La tolérance et la
  normalisation sont celles de la continuité de Newton. Les déséquilibres
  internes d’une conduite ne suffisent pas à déclarer un saut. Pour un groupe
  relié uniquement à des organes dont l’historique peut être incomplet, déclarer
  la limite gauche explicitement.
- Un permanent calculé à tolérance moins stricte peut aussi déclencher ce
  redémarrage, même à consigne continue. Sur les quatre [départs
  GasLib-4197 à 300 s](../validation/transient/c05/relaxation57/README.md#diagnostic-séparé-du-premier-pas-et-des-rejets-c4),
  la continuité relative initiale est proche de 3,94 × 10⁻¹³ pour une
  exigence transitoire de 10⁻¹⁴. La reprise en Euler est numérique. Elle
  ne permet pas de déduire une manœuvre physique à zéro.
- Une discontinuité réinitialise les factorisations et la dérivée de l’estimateur.
  Le [contrôleur](../../../back/crates/gazflow-core/src/transient/step_control.rs)
  repart en Euler implicite. Seul le débit du nouvel étage intervient dans la
  masse du pas. Les densités, l’inventaire et les cumuls de l’état précédent
  sont conservés. Une fois la reprise terminée, les étages TR-BDF2 utilisent
  l’historique reconstruit. La commande elle-même reste discontinue.

Les contrôles couvrent les démarrages à pas imposé et adaptatif, l’inversion
de +2 à −2 kg/s après sérialisation, la poursuite avec la même consigne, deux
sauts de frontières de somme nulle et la fin d’une rampe suivie d’un palier
de signe opposé. Une reprise avec le seul état hydraulique et un nouveau
calendrier vérifie les échanges massiques. Elle ne restaure pas l’historique
du contrôleur ni les actions conditionnelles encore en attente.

Le [témoin de changement de composition](../../../back/crates/gazflow-core/tests/transient_discontinuities.rs)
impose une injection de 2 m³/s aux conditions normales par la sortie `b`.
Le permanent est au méthane pur. La fraction molaire de H₂ passe à 5 % à 0 s
puis revient à zéro à 8 s. Malgré le volume imposé constant, la masse attendue
à chaque pas vaut `2 p_N M(x) Δt / (R T_N)` en kg, avec la masse molaire du
mélange entrant et la constante universelle des gaz parfaits. Le test compare
cette intégrale à la quadrature hydraulique du port et à la masse injectée
dans les parcelles à 10⁻⁷ kg près. Il contrôle aussi la quantité injectée
de H₂ et le résidu de chaque constituant à 10⁻⁷ mol près. Le [rejeu](adaptation57.md)
reconstruit le permanent sur deux puis quatre mailles, avec des plafonds de
pas de 8 puis 4 s. Le témoin calcule directement cette intégrale sans appeler
la fonction de conversion du solveur. Il vérifie la chronologie de la
conversion et la conservation de matière dans le modèle des gaz parfaits.

## Retard et isolement

Sur la même géométrie, une vanne relie la conduite à une pression imposée
`3 000 000 + 500 t` en Pa. Le seuil strict de 3 037 500 Pa a pour frontière
exacte 75 s. Le retard de 60 s court à partir du constat accepté. Le test
exige un encadrement du franchissement de largeur au plus 4 s lorsque le
minimum vaut 2 s. Lorsque le pas est bloqué à 60 s, l’intervalle réel est
[60, 120] s, le constat est à 120 s et l’action à 180 s. Le statut
`unresolved` et la raison `time_tolerance` restent obligatoires.

Le débit de la vanne reste celui de l’ancienne loi à l’instant d’action,
puis tombe à zéro. Une fois les deux extrémités fermées, le test vérifie
à chaque pas le stock et la pression moyenne spatiale `M R T / V` à 10⁻⁴ Pa.
Des ondes internes peuvent subsister. Cette identité porte sur le gaz parfait
isotherme à section constante. Une pression ponctuelle, la détente réelle ou
le maintien d’un nœud sans volume demandent d’autres témoins.

## Pression conservée au seuil de fermeture d’un régulateur

Le [cas de référence sans stockage](../../../back/crates/gazflow-core/tests/regulation_contract.rs)
vérifie la tenue et la réouverture d’une poche sans soutirage en aval d’un
régulateur. Le [témoin temporel](../../../back/crates/gazflow-core/tests/transient_discontinuities.rs)
fait monter la pression d’entrée de 500 Pa/s à partir de 3 MPa et descendre
la consigne de sortie de 500 Pa/s à partir de 3,075 MPa. Il n’y a aucune
date imposée à leur intersection. Une conduite en parallèle est connectée à
l’entrée à pression imposée. Elle ne contribue pas au volume de la poche.

Sans pertes ni soutirage, le débit du régulateur est nul. La pression de la
poche suit le maximum atteint depuis le départ par le minimum de la pression
amont et de la consigne. Cette enveloppe vaut `3 037 500 − 500 |t − 75|` en Pa.
Le maximum exact vaut 3 037 500 Pa à 75 s, puis la poche conserve cette
pression. Un étage qui observe l’enveloppe à 15 s du sommet manque 7 500 Pa.

L’essai symétrique place la poche en amont et impose à l’aval une pression
qui décroît de 500 Pa/s à partir de 3,075 MPa. La consigne amont croît de
500 Pa/s à partir de 3 MPa. Le minimum atteint par le maximum de ces deux
lois donne cette fois la pression conservée. L’enveloppe vaut
`3 037 500 + 500 |t − 75|` en Pa. Les deux orientations ont la même pression
d’isolement exacte et des erreurs d’échantillonnage de signes contraires.
Le témoin compare à chaque pas la pression calculée à l’extrême échantillonné.
Il mesure séparément l’écart final à l’extrême continu.

La [lecture des contraintes](../../../back/crates/gazflow-core/src/transient/mode_change.rs)
associe à la frontière de fermeture à la fois la branche de pression et la
fermeture. Passer de cette frontière à la fermeture seule ne compte pas comme
un changement de mode. Passer directement d’une branche de pression seule à
la fermeture compte et peut faire rejouer le pas en Euler. Les intervalles
des stations ci-dessous ne couvrent pas ces régulateurs.

Sur les deux orientations, Euler implicite et TR-BDF2 imposés donnent les
mêmes écarts à 240 s, arrondis au pascal. Le signe est celui de la pression
exacte moins la pression calculée.

| Pas (s) | Écart aval (Pa) | Écart amont (Pa) | Rejets par calcul |
|---:|---:|---:|---:|
| 60 | 7 500 | −7 500 | 0 |
| 30 | 7 500 | −7 500 | 1 |
| 15 | 0 | 0 | 0 |

À 30 s, le pas qui franchit 75 s est rejoué en Euler, sans pouvoir réduire
sa durée. Les deux dates retenues, 60 et 90 s, sont à 15 s du sommet.
L’étage TR-BDF2 à 77,574 s de l’essai rejeté ne fait pas partie de la
trajectoire acceptée. À 15 s, le sommet appartient à la grille et l’écart
absolu reste sous 2 × 10⁻⁹ Pa. Le plateau des deux premières grilles et
l’alignement de la troisième ne donnent aucun ordre de convergence général.

Ce cas analytique isole un mécanisme possible de persistance d’erreur. Dans
[GasLib-4197](../validation/transient/c05/composition56/README.md), la pression
suivie autour de `controlValve_78` est en amont et le réseau est couplé.
Les témoins sans stockage ne fournissent aucune correction quantitative pour
ce réseau.

### Départ d'un étage avec correction de composition

Pour une poche sans stockage ni transfert, l'historique de pression vient
du début de l'étage hydraulique. Pour Euler et le trapèze, c'est l'état
accepté au début du pas. Pour BDF2, c'est l'état intermédiaire calculé par
le trapèze. Le terme d'historique des cellules de conduite conserve ses
deux états. Une correction de composition réutilise la solution provisoire
comme amorce de Newton et conserve la même référence de pression pendant
toutes les corrections d'un étage.

Le [témoin unitaire](../../../back/crates/gazflow-core/src/transient/study/tests.rs)
place la poche en amont d'un régulateur, sans consigne, avec deux pertes
fixes de 1 bar. À débit nul, la pression absolue amont vaut
`min(p_début, p_aval + 200 000 Pa)`. Pour un départ à 55 bar, une pression
aval de 54 bar laisse 55 bar dans la poche. Une pression aval de 52 bar la
ramène à 54 bar. Si le trapèze atteint cette pression avant une remontée
de l'aval, BDF2 conserve les 54 bar du trapèze.

À débit et marge de pression nuls, la dérivée de la loi de projection
peut relier les deux pressions. Un état à résidu nul peut alors suivre la
remontée de l'aval sans aucun gaz entrant. À la fin de chaque étage, le
[contrôle des frontières](../../../back/crates/gazflow-core/src/assembly/system.rs)
recherche une hausse en amont ou une baisse en aval d'un clapet ou d'un
régulateur sur sa frontière de fermeture. Le flux normalisé doit être
inférieur en valeur absolue ou égal à la tolérance de continuité. Le mode
et l'écart de pression utilisent la tolérance relative de l'étude.

Le [solveur](../../../back/crates/gazflow-core/src/steady/newton.rs)
réexamine la connexité en retirant provisoirement la dépendance de
pression de ces contacts. Une poche rendue libre doit être sans stockage,
sans référence de pression et sans transfert de masse. Si sa pression
s'écarte de la projection de l'état initial de l'étage, cette projection
fournit une nouvelle amorce. Une seule reprise résout les équations
originales, dans le budget d'itérations restant. Une seconde incohérence
fait refuser l'étage. La règle de comptage des bascules reste inchangée.
Le [rejeu sur GasLib-4197](../validation/transient/c05/convergence58/README.md)
contrôle séparément ce que l'on peut observer sur le réseau couplé.

## Fermeture de station

La [règle d’inversion](04-station-control.md#fermeture-sur-inversion-en-transitoire)
lit les pressions en fin d’essai. Quand cet essai demande de modifier l’ensemble
des stations arrêtées, le contrôleur tente d’abord un intervalle plus court
avec l’ensemble précédent. Chaque tentative repart du dernier état accepté.
La réduction vise la moitié du pas en conservant le minimum d’étude, le
plancher inverse de Courant de la méthode et la place pour rejoindre la
prochaine date imposée. Elle s’arrête lorsqu’aucune fin strictement antérieure
ne convient, après une correction de plancher sur l’état candidat ou si le
pas part d’une discontinuité déjà déclarée. Le contrôle de cohérence après
changement d’ensemble reste limité à deux changements pour la même échéance.
Si la fin d’essai change à nouveau, le choix provisoire est abandonné.

La série Rust et les diagnostics d’interruption donnent
`station_switch_intervals`, avec le nom de la station, les deux dates acceptées
et le booléen `logic_stopped`. Sa valeur fausse signifie la levée de la fermeture
logique. Une nouvelle consigne peut aussi retirer la station de cette règle.
Depuis un permanent, l’initialisation inclut toute station marquée
`below_suction`. Le premier retrait de ce marqueur peut correspondre à un
arrêt traité ensuite par la seule loi locale. Pour conclure à une réouverture,
vérifier le mode de fonctionnement et le débit effectif aux deux ports.
Les essais abandonnés ne produisent aucun enregistrement. L’intervalle mesure
la résolution de la décision numérique. Il ne garantit pas la présence d’une
racine physique ni l’absence d’une excursion plus courte entre observations.

Le [cas C10](../../../back/crates/gazflow-core/tests/transient_station_closure.rs)
emploie la relaxation thermique, un maillage de 250 m et un plafond de 60 s.
Il vérifie le sens des deux bascules, le débit nul sous fermeture, la reprise
de la consigne et les pressions aux deux ports sur tous les états acceptés.
Le seuil quasi stationnaire donne un repère de cohérence. L’inventaire et
l’inertie retardent la réponse transitoire.

Le piston a un rendement adiabatique de 0,8 et son moteur électrique un
rendement de 1. À chaque état accepté, le contrôle calcule la puissance
à partir des ports avec `e = 2/7` et
`P = ṁ R T max(0, (p_b/p_a)^e − 1) / (0,8 e)`.
Il vérifie les puissances mécanique et électrique à 1 W, le combustible nul
et l’égalité des débits de part et d’autre de la station à 10⁻⁹ kg/s. Sur les
pas Euler de bascule, l’échange est aussi recalculé avec les débits de bord
multipliés par la durée du pas.
Le [cas C9](../../../back/crates/gazflow-core/tests/transient_station.rs) couvre
séparément un prélèvement positif de combustible en régime maintenu.

Le critère complémentaire de 10⁻⁷ kg s’applique à la valeur absolue du défaut
de bilan par pas et en cumul à chaque date. En rampe, la continuité relative
de Newton à 10⁻¹² ne suffit pas à tenir le cumul sur les deux calendriers.
Le contrôle resserré change seulement cette tolérance en transitoire, à
10⁻¹³. L’état permanent, la loi de stockage et les limites de pas sont
identiques. Ce contrôle reste distinct du contrôle de cohérence entre le
défaut reconstruit par différence de deux stocks et celui publié par le moteur.

| Tolérance de continuité | Minimum (s) | Maximum par pas (kg) | Maximum du cumul (kg) | Maximum sur les reprises Euler (kg) | Critère de 10⁻⁷ kg |
|---:|---:|---:|---:|---:|---|
| 10⁻¹² | 60 | 4,087 × 10⁻⁸ | 3,738 × 10⁻⁷ | 5,043 × 10⁻¹⁰ | Échec sur le cumul |
| 10⁻¹² | 1 | 4,087 × 10⁻⁸ | 3,830 × 10⁻⁷ | 5,019 × 10⁻¹¹ | Échec sur le cumul |
| 10⁻¹³ | 60 | 2,452 × 10⁻⁹ | 6,711 × 10⁻⁹ | 1,201 × 10⁻¹⁰ | Respecté |
| 10⁻¹³ | 1 | 2,448 × 10⁻⁹ | 5,707 × 10⁻⁹ | 1,606 × 10⁻¹¹ | Respecté |

Il faut distinguer le succès du test de bascule et la qualification du bilan.
Les tests vérifient le seuil par pas sur les quatre calculs et exigent son
respect en cumul sur les deux calculs resserrés. Le journal conserve le verdict
`passes_1e-7=false` des deux calculs courants. Le défaut le plus important ne
se situe pas sur les pas Euler de bascule. Réduire le minimum de pas seul ne
corrige pas le cumul. Les deux tolérances donnent les mêmes intervalles de
bascule sur ce cas.

| Minimum d’étude (s) | Fermeture (s) | Réouverture (s) | Largeur du pas (s) |
|---:|---:|---:|---:|
| 60 | de 2 400 à 2 460 | de 6 000 à 6 060 | 60 |
| 1 | de 2 424,375 à 2 425,375 | de 6 005,792 à 6 006,792 | 1 |

Ces intervalles relient deux états acceptés du témoin C10 à plafond identique.
Les repères quasi stationnaires sont 2 276,5 s et 6 000 s. Leur écart à ces
intervalles inclut la dynamique de la conduite. Les largeurs rapportées
ne bornent donc pas l’erreur par rapport à une mesure physique.

### Lecture depuis la CLI

Pour identifier les changements à partir des résultats de la CLI, conserver
`output_mode = all_steps`, vérifier que `accepted_steps` comporte
`accepted_step_count` états et que l’horizon est couvert. Lire
`compressor_stations[id].active_equation` à deux dates `time_s` successives.
Une transition vers `below_suction` signale un arrêt. La [loi locale](../../../back/crates/gazflow-core/src/elements/station/law.rs)
peut également donner cette équation si la consigne ou la pression maximale
de refoulement passe sous l’aspiration. Pour l’attribuer à la [boucle externe](../../../back/crates/gazflow-core/src/steady/station_modes.rs),
vérifier que la station ouverte est en service et pilotée en aspiration, en
débit d’entrée ou en vitesse, et exclure l’arrêt local. Une première bascule
exige aussi le mode initial. En cas d’ambiguïté, garder le changement de
mode observé et laisser sa cause indéterminée. Les sorties filtrées ou les
rapports manquants laissent la couverture incomplète. Les événements
conditionnels conservent leurs propres intervalles dans
`conditional_monitoring.unresolved_intervals`.

### Portée des essais

Les transitions continues entre consigne et limite active gardent leur
[traitement dans Newton](10-organes-pilotes.md#42-reprise-après-un-changement-de-mode).
La reprise Euler n’estime pas l’erreur locale du premier pas de discontinuité.
Les refus sur C1, les budgets de rejets de C4 et C5 et le compromis entre
dépassement et étalement sur les conduites courtes restent des contre-épreuves
distinctes. Voir le [diagnostic C1 et fronts](../validation/transient/b14/regularite.md)
et les [essais couplés B14](../validation/transient/b14/manoeuvres.md).
Le rejeu du [contre-exemple B13](../validation/transient/b13/README.md#résultat-des-bascules-au-17-décembre-2026)
sur fermeture brutale reproduit les cinq trajectoires par doublement.
Le dépassement relatif maximal est de 0,0022 en pas imposé et 0,0176 en
adaptatif. Avec l’estimateur embarqué brut, le premier essai adaptatif ne donne
aucune série exploitable parmi les 64 échéances du test. Chaque calcul
s’arrête à 2,012771749 s avec une erreur locale normalisée de 14,477923 sur
le plus petit pas admissible, 0,073462253 s. Changer la date finale ne résout
pas ce refus.

Une première variante attendait que le pas atteigne son plancher avant
de vérifier l'intervalle par doublement. Elle ramenait le dépassement
à 0,0123 mais exigeait 40 pas contre 30 pour le témoin. Elle échoue au
budget de 5 % et reste écartée. La [variante retenue](07-numerics.md#estimateur-embarqué-option-error_estimator-embedded)
vérifie l'intervalle dès le refus embarqué après redémarrage. Sur les
maillages de 120 et 60 cellules, on retrouve 30 et 20 pas acceptés,
dont quatre Euler après fermeture dans chaque cas. Il faut respectivement
15 et 3 vérifications supplémentaires par doublement. À nombre de pas
acceptés égal, la charge de calcul est donc différente. Les dépassements
sont de 0,0176 et 0,0065 et les variations totales normalisées de
1,0472 et 1,0196. Les mêmes seuils de 0,018 et 1,05 s'appliquent.
Ces deux trajectoires adaptatives ont une tolérance relative de 10
pour isoler la forme du front. Elles ne qualifient aucune pression
à une tolérance d'exploitation.

Une série de mesures synchronisées sur un réseau instrumenté reste nécessaire
pour apprécier l’erreur physique de datation.

## Reproduction

Depuis la racine du dépôt, avec les essais séquentiels du
[budget de calcul](../../testing/cpu-budget.md).

```sh
python3 -B scripts/cpu/budget.py -- cargo test --locked -p gazflow-core \
  --test transient_discontinuities --test transient_station_closure \
  --test transient_events --test transient_restart --test transient_filling_exact \
  --test transient_exit_bypass --test transient_r03_isolation \
  -- --nocapture --test-threads=1
python3 -B scripts/cpu/budget.py -- cargo test --locked -p gazflow-core \
  --lib transient::schedule -- --test-threads=1
python3 -B scripts/cpu/budget.py -- cargo test --locked -p gazflow-study \
  --lib initial_profile_preserves -- --test-threads=1
```

La fermeture B13 est désormais aussi dans les tests ordinaires. La
commande suivante vérifie spécifiquement l'estimateur embarqué.

```sh
python3 -B scripts/cpu/budget.py -- cargo test --locked -p gazflow-core \
  --test transient_restart b13_estimators_euler_restart \
  -- --nocapture --test-threads=1
```
