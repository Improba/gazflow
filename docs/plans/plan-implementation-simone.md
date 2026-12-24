# GazFlow et SIMONE, plan d’implémentation par agents

[Contrôles du 22 décembre](essais-reprise.md#preuves-encore-attendues) · Tolérances sur réseau actif, changement de nomination sur le 4197, plan de J+1 à deux pas de temps, basculement du journal, décharge à vingt branches et hydrates de mélange.

[Décisions du 22 décembre](essais-reprise.md#décisions-du-22-décembre) · B07, service après réduction. D03, prévision pendant un retard de mesure. D05, écarts persistants de comptage. E06, exercice de rupture et étude thermique de cuve. Les six lots partiels et les quatre recettes de remplacement restent ouverts.

[Essais complémentaires du 21 décembre](essais-reprise.md) · Les contrôles de reprise, de prévision, de pression et de transmission ont été étendus. Les six lots partiels et les quatre recettes de remplacement restent ouverts.

[Bilan des six chantiers du 21 décembre](six-chantiers.md) · Les essais de compression, surveillance, manœuvre, grande échelle, hydrates et rupture précisent les limites des recettes F1 à F4. Les six lots partiels restent ouverts.

[Contre-revue du plan et résultats avec données publiques](parite-donnees-publiques.md) · [Écarts par usage](ecarts-simone.md)

**État du 22 décembre 2026.** Les 54 lots ont une première réalisation,
dont six partielles (B13, B14, C10, C12, D02, E08). On compte
**22 parcours reproductibles sur 23 usages**. Aucun des quatre jalons de
remplacement n’est acquis. R21 reste sans témoin physique complet. Le [registre des usages](#registre-des-23-usages)
définit le périmètre. La [matrice scientifique](../science/validation/README.md)
distingue les comparaisons, les hypothèses et les limites.

Les [scénarios TransHyDE](../science/validation/transhyde/README.md)
testent une pression par conduite étalonnée et un stock sous conditions
imposées. Les [temps de passage sur azote](../science/validation/transient/e06/detente/gaz_reel.md)
comparent trois lois d’état en dehors du solveur de réseau. Le [bilan intermédiaire sur le 135](../science/validation/benchmarks/d14-full-networks/README.md)
compare directement `16bf133` et `fe2a512` sur la même journée. Le
[calcul horaire](../science/validation/transient/b13/README.md) mesure une autre charge.
Les campagnes intermédiaires ci-dessous ne s’additionnent pas.

## Contrôles du 21 décembre 2026

* **Moteur local.** [GERG direct et tabulé](../science/validation/transient/b13/pointes/campagne/cli.md) sur le même binaire. Les deux plus fortes pointes dépassent 10 s en médiane avec table à 60 bar abs. Les [variantes à 53 bar abs](../science/validation/transient/b13/pointes/campagne/consigne.md) tiennent les pressions nodales observées au prix d’un prélèvement sur le stock.

* **R08.** [Six journées sur réseau connecté](../science/validation/transient/replication/interconnexion.md) jusqu’à 4 197 nœuds et 5 245 conduites. Le cas analytique sans frottement complète la réplication. La journée GasLib-4197 reste ouverte.
* **B13.** [Les quatre rampes](../science/validation/transient/b13/pointes/campagne/README.md) satisfont les contrôles horaires à 1 800 s. Le [contrôle du stock minimal](../science/validation/transient/b13/pointes/minima.md) impose une lecture distincte. Un délai de 5 à 10 s convient sur la journée calme à 300 s. Le temps de bout en bout et la répétabilité restent à qualifier.
* **B10.** Le [bilan des bornes nodales](../science/model/07-numerics.md#pression-et-stock-en-fin-de-pas) conserve les marges avant réduction. Un calcul local par lot se relit dans l’interface. Ces vérifications ne remplacent pas la passation F1.

* **B04.** Après un saut, une subdivision impossible pouvait répéter le même
  pas indéfiniment. Le [témoin de reprise](../science/validation/transient/b04-conditional-events.md#reprise-après-un-saut)
  retrouve la fin du calcul et signale l’intervalle non résolu. La
  [vérification de TR-BDF2](../science/model/07-numerics.md#contrôle-analytique-sur-une-décroissance-raide)
  distingue l’ordre en régime régulier de l’estimation d’erreur sur un mode raide.
* **B13.** Sur la [rampe de 10 %](../science/validation/transient/b13/pointes/raffinement.md),
  trois des quatre plafonds essayés avec le doublement et un minimum demandé de 15 s
  respectent les critères temporels. Tous dépassent 2 s. Les écarts spatiaux
  exigent un contrôle séparé avant de fixer une marge de stock.

## Derniers résultats du 20 décembre 2026

**F1 6/6, F2 5/5, F3 4/4 et F4 7/8 sur les témoins.** Les
[écarts par usage](ecarts-simone.md) indiquent les autres conditions
à satisfaire pour remplacer une tâche.

* **B13.** Le [bilan de la journée de référence](../science/validation/benchmarks/d14-full-networks/bilan-20-decembre.md)
  mesure 9,858 s en médiane sans chronométrage par phase. La cible de 2 s
  reste ouverte. Les deux tentatives du contrôle GitHub n° 135 échouent
  sur des opérations différentes malgré des sources de calcul identiques.
  Les [pointes de demande](../science/validation/transient/b13/pointes/README.md)
  montrent les limites d’une restitution horaire pour le suivi du stock.
* **B13.** Les [résidus compacts](../science/validation/benchmarks/d14-full-networks/residus-compacts.md)
  réduisent les écritures à chaque recherche de pas. Sur le 135,
  la [nouvelle comparaison](../science/validation/benchmarks/d14-full-networks/residus-compacts-mesures.md)
  donne 10,666 puis 10,134 s en médiane sur vingt paires à deux fils.
  La cible de 2 s et la comparaison de vitesse avec SIMONE restent ouvertes.
* **R12.** Le [cas de repli prévu au registre](../testing/observation-prevision-r12.md)
  associe le rejeu, la pression aval cachée, le biais et les pertes de
  capteur à la prévision périodique et aux refus d’anticipation. La
  fenêtre avec protection réussit cinq tirages sur cinq contre deux
  pour la fenêtre historique. Le jour atypique reste un contre-exemple.
  Une [correction du niveau](../testing/forecast-d03/variation-odre.md)
  augmente l’erreur de pointe dans neuf confrontations ODRÉ sur dix.
  Le transfert sur H₂-SimNet et l’intégration opérationnelle restent ouverts.
* **R21.** Les [deux essais de décharge de cuve](../science/validation/transient/e06/cuve/README.md)
  confrontent les hypothèses adiabatique et isotherme à 96 lectures sur
  des courbes expérimentales. Sur le [tube en azote sans frottement](../science/validation/transient/e06/detente/amorcage/raffinement-heos.md),
  deux amorces réduisent le défaut initial mais dégradent les premiers
  passages à 2 bar. Ce progrès ne qualifie pas les ruptures.
* **C10.** La [comparaison de plans](../testing/transport-plan-c10.md)
  contrôle le contenu énergétique du stock. Un dossier modifié après
  calcul est signalé avant interprétation ou export des résultats.

### Campagnes précédentes du même jour

* **B13.** Le [réemploi des calculs de conduite](../science/validation/benchmarks/d14-full-networks/reemploi.md)
  abaisse la médiane de 11,026 à 9,766 s à deux fils. Aucun des 20 essais
  ne franchit la cible interne de 2 s. Les sorties restent identiques.
* **B14.** Le [raffinement sur le 11](../science/validation/transient/b14/maillage11.md)
  conserve les trois journées aux six résolutions, sans nouvelle commande.
  Ces 18 calculs ne changent pas les comptes des deux matrices de neuf cas.
* **C01.** Les [quatre contrôles thermodynamiques](../science/validation/cases/gerg-nist-grid/README.md#célérité-et-détente-à-enthalpie-constante)
  passent sur 294 états. Sur les [84 mesures de détente de H₂](../science/validation/h2-binary-thermophysics/detente-h2/README.md),
  19 écarts dépassent une incertitude type.
* **R08.** Le [témoin de repli prévu au registre](../science/validation/transient/replication/README.md)
  passe de 42 à 48 succès sur 48, sans changer les seuils. Un
  [recalcul indépendant du bilan](../science/validation/transient/replication/bilan-16h.md)
  confirme les six journées corrigées. Les 4 224 nœuds se répartissent
  en 2 112 paires indépendantes. Les contraintes du réseau interconnecté
  de 4 197 nœuds restent ouvertes. Ce témoin porte F2 à 5 sur 5, avec
  F1 à 6 sur 6, F3 à 3 sur 4 et F4 à 7 sur 8.
* **D02.** L’[estimation sur plusieurs boucles](../testing/estimation-d02-multiloop.md)
  retrouve des pressions masquées, y compris après perte d’une liaison.
  La [référence dynamique](../science/validation/series/d02-dynamic/README.md)
  distingue l’erreur d’inversion de celle du modèle stationnaire.
* **R12.** Le [transfert entre deux réalisations](../science/validation/series/h2-simnet-transfert/README.md)
  réduit fortement l’erreur moyenne du débit caché. Le maximum dépasse
  0,5 kg/s et 435 dépassements surviennent encore après la première minute.
  Une nouvelle méthode nécessitera une autre réserve pour la notation.
* **R21.** Le [frottement en gaz réel](../science/validation/transient/e06/detente/paroi_reelle/README.md)
  améliore les petites baisses avec HEOS. La baisse de 15 bar à PT213
  est prédite à tort en adiabatique. Elle disparaît avec la
  [paroi en acier](../science/validation/transient/e06/detente/thermique40/README.md).
  Le refus E06 reste actif.
* **E08.** [Bukacek](../science/validation/hydrates-e08/rosee/bukacek/README.md)
  permet 21 inversions sur les 28 points, aucune dans la plage R23.
  Conserver la rosée mesurée à la pression du site avec son incertitude.

## Contrôles supplémentaires du 20 décembre 2026

* **B13.** La [comparaison avec `600bb6e`](../science/validation/benchmarks/d14-full-networks/optimisation-600bb6e.md)
  conserve les 288 pas et les empreintes des échantillons. Le temps de 2 s
  reste à atteindre avec la même charge. Avec la densité affinée, les
  [mesures à un et deux fils](../science/validation/benchmarks/d14-full-networks/parallele.md)
  donnent respectivement 16,935 et 11,150 s de médiane. Le changement de
  conversion des débits interdit une comparaison à sorties identiques entre
  les versions avant et après correction.
* **R08.** Les [2 859 nominations du 4 197](../../scripts/r08-4197/nominations.md)
  sont incompatibles avec un départ stationnaire sous lecture stricte
  des dérivations. En autorisant une [baisse de stock](../../scripts/r08-4197/inventory.md)
  sous Papay isotherme, deux coupures excluent ensemble 2 843 cas sur 24 h.
  Les 16 autres restent indécis. Une nouvelle étude doit documenter le
  traitement des dérivations ou partir d’un autre jeu de commandes.
* **C12.** Le [contrôle de 24 h à 582 nœuds](../science/validation/nominations/c12-day582/README.md)
  accepte désormais maintien et redistribution. Le défaut de masse cumulé
  de la redistribution tombe de 1,75 × 10⁻⁷ à 4,72 × 10⁻⁸ kg. La
  [grille de précision GERG](../science/validation/cases/gerg-nist-grid/README.md)
  distingue les gains moyens des variations locales de dernier rang.
  Le [calcul des achats et du combustible](../science/validation/nominations/c12-day582/cout.md)
  ne fait apparaître aucune économie significative à réglage identique.
* **C10.** Le [lecteur du plan de transport](../testing/transport-plan-c10.md)
  contrôle les trois historiques de chaque témoin, deux événements de vanne
  et la ventilation des charges entre livraison et stock. Le coût par client
  sur le 40 exige encore la provenance du gaz livré.
* **R12.** Le [test EnG2S](../science/validation/series/eng2s-d02/README.md)
  masque 867 valeurs de débit d’air comprimé. L’erreur absolue moyenne du
  modèle dynamique vaut 0,05849 contre 0,17029 au maintien, dans l’unité
  du classeur. Pas de pointe sur la réserve ni d’horloge publiée.
* **R21.** Les [onze capteurs supplémentaires sur azote](../science/validation/transient/e06/detente/trajet/README.md)
  révèlent quatre baisses prédites mais absentes dans la fenêtre. La
  conservation théorique de l’énergie n’établit pas l’exactitude des délais.
  Le [calcul avec frottement](../science/validation/transient/e06/detente/paroi/README.md)
  améliore les fortes baisses en gaz parfait mais dégrade les faibles.
* **E08.** La [comparaison de rosée sur 28 points](../science/validation/hydrates-e08/rosee/README.md)
  conserve des écarts atteignant 13,523 K. Maintenir le point de rosée en
  entrée avec son incertitude et sa pression de mesure.

## Historique des campagnes

La [base du 17 décembre](https://github.com/Improba/gazflow/tree/bf4d662d3e7eeb42fc6d8cf88527ce307e227700)
et les étapes suivantes conservent leurs résultats à la date des essais.

### Triangle de référence et réutilisation des tableaux, 20 décembre 2026

Le [triangle publié](../science/validation/transient/osiadacz_triangle/simone.md)
fournit 343 points par configuration face aux courbes de SIMONE. Les
fermetures et le temps de la référence restent inconnus. La [deuxième
campagne B13](../science/validation/benchmarks/d14-full-networks/README.md)
donne 14,173 puis 12,545 s par journée du 135 sur vingt paires. La cible
de 2 s à pas de 300 s reste ouverte. Ces deux résultats n’ajoutent aucun
usage aux vingt témoins reproductibles et ne ferment aucun jalon.

### Comparaisons publiques et temps de calcul, 20 décembre 2026

**20 des 23 témoins restent reproductibles.** F1 en compte 6 sur 6,
F2 4 sur 5, F3 3 sur 4 et F4 7 sur 8. Aucune décision de remplacement
n’est acquise. Les 54 lots ont une première réalisation, dont six
partielles. Les [repères publics](../science/validation/benchmarks/reperes-publics.md)
distinguent les fonctions décrites, les mesures et les hypothèses.

* **B13, B14 et R08.** À trajectoire identique, la [médiane sur le 135](../science/validation/benchmarks/d14-full-networks/README.md)
  passe de 18,56 à 15,20 s sur vingt paires. Le [pas horaire](../science/validation/transient/b13/README.md)
  est une expérience séparée. Le [582](../science/validation/benchmarks/temoin-582/README.md)
  tient ses bornes en 2,741 s sur 12 h synthétiques. Sur le [4 197](../../scripts/r08-4197/transit.md),
  N12 conserve 173 nœuds, 564 conduites et 12 régulateurs hors limites.
  Les [coupures du 28 et du 110](../../scripts/r08-4197/structural.md)
  excluent toute sélection complète au sens strict des fichiers de ce cas.
  Clarifier les dérivations avant une nouvelle journée C05.
* **C10 et C12.** Le [rejeu sur 49 h](../science/validation/planning/plan49.md)
  compare les achats par entrée à service identique. Le tarif est fictif.
  L’allocation des coûts par client et l’optimalité restent à démontrer.
* **D02 et R12.** Le [calcul direct Yamal](../science/validation/transient/yamal/README.md)
  satisfait les quatre essais. Les [débits masqués](../science/validation/series/yamal-d02/README.md)
  dépassent le plafond initial. Le [test de reprise](../science/validation/series/yamal-d02/holdout.md)
  conserve l’échec après coupure et mesure l’effet de la correction par les pressions.
  [MetroPT2](../science/validation/series/metropt2-d02/README.md)
  et [PRONTO](../science/validation/series/pronto-d02/README.md) ne qualifient
  pas les capteurs. Pour la prévision D03, la persistance bat la médiane
  calendaire aux [deux sorties GTS](../science/validation/series/entsog-d03/README.md).
* **R21 et E08.** La [détente d’azote](../science/validation/transient/e06/detente/README.md)
  dépasse le domaine subsonique. La localisation des [états vis-à-vis des hydrates](../science/validation/hydrates-e08/README.md)
  conserve les diagnostics indéterminés dans les archives. La contradiction de
  mesures à 4,2 MPa interdit de choisir arbitrairement une branche.

## Manœuvre sur conduite isolée, 20 décembre 2026

**Vingt usages sur 23 disposent d’un parcours reproductible sur leur
témoin.** Ces témoins couvrent respectivement 6/6, 4/5, 3/4 et 7/8 des
usages de F1 à F4. Les quatre décisions de remplacement restent ouvertes.
Les 54 lots ont une première réalisation, dont six partielles, B13, B14,
C10, C12, D02 et E08. La passation de l’étude de 24 h à un autre ingénieur,
les journées encore refusées et les délais à ressources comparables
restent à vérifier pour F1.

* **R03.** L’[étude de conduite isolée](../science/validation/transient/ondes/suivi/commande.md)
  permet de charger la manœuvre, modifier le maillage, simuler puis
  télécharger le dossier. Les trois seuils atteints et les trois essais
  sans déclenchement ont été vérifiés dans le navigateur. Les six bilans
  et les écarts aux références passent les critères existants. La pression
  aval reste insuffisante dans les six cas. Le calcul suit un seul front.
  Le [calcul de réseau](../science/validation/transient/r03-web/reproduction.md)
  garde son échec à 64 mailles.
* **R08.** Les [huit secteurs](../../scripts/r08-4197/sectors.md) font
  passer le banc stationnaire de 646 à 545 nœuds et de 1 897 à 1 570
  conduites hors pression. La [coupure de deux vannes](../../scripts/r08-4197/cut.md)
  puis [huit reprises cumulées](../../scripts/r08-4197/chain.md) ramènent
  ces nombres à 400 nœuds et 1 201 conduites. Les essais 2001 et 2716
  sont écartés car les références de pression changent. Les débits inverses
  de plusieurs appareils restent hors limites. La journée initiale termine avec 701 nœuds
  hors pression. Les consignes expérimentales restent séparées de la journée.
* **R12.** Le [modèle physique](../science/validation/series/h2-simnet-d02/physique/README.md)
  respecte les critères de pression de PS2 sur une simulation déjà étudiée.
  Pour MFS4, il manque 29 instants sur 15 000 pour atteindre 90 % de
  couverture. Réserver les nouvelles cibles pour une évaluation indépendante.
* **R21.** L’[audit du classeur d’azote](../science/validation/transient/e06/azote/README.md)
  vérifie les horloges et les ordres de grandeur des mesures. Le domaine
  de la rupture reste à qualifier indépendamment du contrôle de refus.

## Point du 20 décembre 2026 avant la manœuvre

Le périmètre reste de 54 lots, dont six partiels. Le point de départ est
[6e80ed9](https://github.com/Improba/gazflow/commit/6e80ed916ce6bb398b69362b56f492fc621b66ff).
La comparaison J/J+1 vérifie désormais les pas acceptés même si la coupure
tombe au milieu d’un bloc. Le navigateur a vérifié la suspension de l’écart
de coût en cas de preuve absente ou modifiée, puis son rétablissement après
relecture des résultats intacts. Le lien avec une optimisation complète de
la conduite et les données économiques du réseau de 40 nœuds restent ouverts.

Avec la même définition du parcours reproductible que le 19 décembre,
les témoins suivants s’ajoutent aux douze précédents.

* F2 couvre aussi le [mélange et la livraison](../science/validation/transient/c04-delivery/README.md)
  et le [plan et la renomination sur 49 h](../testing/transport-plan-c10.md#rapprochement-des-deux-journées).
* F4 couvre aussi les [racleurs à vitesse prescrite](../testing/pig-tracking-e02.md),
  les [propriétés des gaz purs](../science/validation/special-gas/e03/precision/README.md),
  l’[énergie livrée](../testing/comptage-e04.md),
  la [distribution à basse pression](../science/validation/distribution/e05/rampe.md)
  et le [diagnostic des hydrates](../science/validation/hydrates-e08/README.md).
  Les limites des mesures et les refus documentés restent applicables.

Au 20 décembre 2026 (avant la manœuvre), sur 23 usages, 19 ont un parcours reproductible sur témoins. R03, R08
et R12 restent au stade de démonstration sur banc. Le [contre-essai sur les
ondes décalées](../science/validation/transient/ondes/README.md) écarte une
piste alternative en l’état. Le calcul physique des accidents R21 reste
hors domaine. Les quatre jalons de remplacement restent ouverts.

## Point du 19 décembre 2026

La version [ce23221](https://github.com/Improba/gazflow/commit/ce23221a712ee2b83fd646bb00bbfc35fa62ac32)
publiée sur main a une première réalisation des 54 lots. Six restent
partiels (B13, B14, C10, C12, D02, E08). Les [contrôles distants](https://github.com/Improba/gazflow/actions/runs/50186226446)
de compilation, de validation et de performance sont passés. La première
campagne de transport admet 3 journées sur 9. La seconde en admet 4 avec
des hypothèses différentes. Un essai de reprise par un autre ingénieur
reste nécessaire pour F1.

### Parcours reproductibles sur les témoins

Le décompte ci-dessous inclut les compléments éprouvés localement. Un
parcours reproductible permet de refaire le test à partir de ses entrées
et d’en vérifier la conclusion, y compris un refus ou un délai dépassé.
L’acceptation d’un remplacement exige aussi la précision et la performance
définies pour l’usage. Aucun des quatre jalons complets n’est accepté.

* F1 couvre R01, R02, [R04](../science/validation/transient/b14/r04_station40.md),
  [R05](../science/validation/transient/b07-reservoir.md) et R06.
  [R03](../science/validation/transient/r03-web/reproduction.md) échoue sur
  la pression après fermeture ainsi que sur la convergence avant fermeture.
* F2 couvre [R09](../science/validation/nominations/c07/r09_station_cost.md)
  et [R10](../science/validation/nominations/c08/r10/README.md) sur des
  problèmes bornés. Les trois autres usages sont démontrés sur banc.
* F3 couvre R13, [R14](../testing/r14-horloge.md) et R15. Le délai
  de détection atteint 300 s dans un cas de panne pour un objectif de
  120 s. L’estimation et la prévision R12 restent à consolider.
* F4 couvre [R16](../testing/formation-e01.md) et R22. Cinq autres
  extensions sont sur banc. R21 reste ouvert pour la physique des
  accidents. Le refus des situations hors domaine est vérifié séparément.

Au 19 décembre, le total était de 12 parcours reproductibles sur 23,
10 démonstrations sur banc et un domaine ouvert. Le [bilan courant](parite-donnees-publiques.md)
tient compte des campagnes des jours suivants. La [liste des usages](#registre-des-23-usages)
précise ce que chaque témoin permet d’établir.

## Avancement du 17 décembre 2026

Les lots A01 à A10, B01, B07 et C01 sont intégrés sur `main` par la [fusion bdd13c7](https://github.com/Improba/gazflow/commit/bdd13c70d88f71aea83ec0b661ead08a9c3dd2f7). La [fusion 006eaeb](https://github.com/Improba/gazflow/commit/006eaebc353e92d1fd7e1e4039b0ba5418f7e976) ajoute B02 à B06, B08 à B12 et C06, soit 24 lots dans ces deux publications. La [publication 4d975b4](https://github.com/Improba/gazflow/commit/4d975b4f6d710b151e0230357ac6bf02bbad983b) porte ce total à 37 sur 54 en incluant les 13 réalisations du point de reprise. B14, C10 et D02 sont partiels. Le tableau ci-dessous recense également les extensions étudiées depuis cette reprise. Une ligne atteste le travail sur un lot, y compris si sa recette est partielle ou négative. Elle ne donne aucun pourcentage de parité. Le pilote hors ligne F1 reste ouvert. Aucun résultat SIMONE n’est utilisé. La reproductibilité d’un calcul, sa conformité à une solution analytique et l’accord avec des mesures sont examinés séparément.

### Dossier d’étude et démonstration

| Lot et révision | Réalisation et revue | Preuve locale | Limite |
|---|---|---|---|
| A01 · `77e0f20` | Principal, revue Sol 6.2 | [Contrat et exemples](../contracts/study-v1/README.md), 15 tests dont altération, interruption et lecture v2 | La lecture d’un résultat v2 seul ne permet pas de le rejouer. La persistance des entrées relève d’A08. |
| A02 · `45aafef` | Sol 6.2, revue et intégration par le principal | [Banc public](../testing/corpus/synthetic/odre/README.md), 72 valeurs reconstruites à l’octet près, 9 tests et 28 simulations | Les demandes sont publiques. Les pressions de la conduite fictive sont simulées. |
| A03 · `c1a2cc6` | Sol 6.2 et principal, revue et essai sur réseau maillé par le principal | [Bilan des pas acceptés](../science/validation/transient/README.md), 5 tests unitaires et comparaison complète et réduite à pas imposé et adaptatif | Raccord à l’API effectué en A07. Aucune marge de station déduite. |
| A04 · `edb86f0` | Sol 6.2, revue et intégration par le principal | [Diagnostic GasLib-39](../testing/corpus/README.md), deux cas minimaux et dix nominations examinées avec et sans IPOPT | Six bornes ambiguës. Le mode strict refuse les dix imports. La révision manuelle consigne les six choix avant import, sans changer les bornes publiées. |
| A05 · `a279a7a` et `d94a323` | Principal, tests et revue Sol 6.2 | [Comparateur sur grille exacte](../science/validation/series/README.md), 13 tests, 8 séries de 10 points aux quatre équilibres. Contre-exemples sur copies | Pas d’interpolation ni de qualification physique automatique. |
| A06 · `c7d4af6` | Principal, revue Sol 6.2 | [Service Rust](../../back/crates/gazflow-study/src/transient.rs) et [comparaison avec HTTP](../../back/crates/gazflow-server/tests/study_service.rs) sur GasLib-11 à deux stations actives | Commandes fixées. La recherche d’une configuration reste séparée. |
| A07 · `df9a21e` | Principal, revue Sol 6.2 | Mêmes bilans et extrema sur les cinq paires A02, flux et archives. [Contrôle des interruptions](../science/validation/transient/README.md) | La marge sur tous les pas d’une station active relève de B06. |
| A08 · `dc80e6b` | Principal et Sol 6.2 | [Dossier autonome en six pièces](../contracts/study-v1/README.md), persistance transactionnelle et [redémarrage sur SQLite](../../back/crates/gazflow-server/tests/study_archive.rs) | Compatibilité en lecture des anciens résultats. Recalcul sur le moteur de destination. |
| A09 · `af5fb53` | Principal et Sol 6.2 | [Recette navigateur](../../scripts/test-a09-browser.cjs) sur deux variantes, rejeu, limite de couverture et révision modifiée | Pressions des sorties publiées à instants communs, bornes du réseau séparées des bornes de nomination. |
| A10 · `8f1f1b1` | Principal et Sol 6.2 | [Trois dossiers rejoués sur serveur vierge](../science/validation/demo/README.md), commandes et marges NoVa vérifiées séparément | Deux maintiens GasLib-11 de 30 min et une étude ODRÉ de 24 h. |

La campagne A07 retrouve les quatre équilibres et les 19 trajectoires de 24 h d’A02, totalisant 72 414 pas acceptés. Sur la conduite fictive et le profil des centrales du 14 mars 2025 en paliers, le pic aval à 7 260 s dépasse le maximum des sorties horaires de 7 245,84 Pa. À grille d’intégration inchangée, le résumé avant réduction le conserve. Le rejeu sur le moteur `8742371` retrouve, pour chacune des 19 journées, les mêmes états horaires, extrema, bilans et stocks finaux que `df9a21e`. Les huit séries analytiques de dix points passent sans décision divergente. Les tests locaux ne préjugent pas de la CI distante.

### Études hors ligne et travaux scientifiques

| Lot et révision | État | Preuve et portée |
|---|---|---|
| B01 · `955f174` | Intégré | [Tables de mesures et unités](../architecture/import-tables.md) dans l’API, le front et les tests de réimportation sur GasLib-135. Le rejet de GasLib-39 demeure explicite. |
| B02 · `fd7e25e` | Intégré | [Régulateur C5](../science/validation/transient/b02-c5-pressure-slope.md) à 500 m. La reprise Euler estimée permet de franchir 3 600 s et de retrouver les deux paliers en quatre rejets. L’erreur locale ne borne pas la trajectoire cumulée. |
| B03 · `6f2d583` | Intégré | [Station C4](../science/validation/transient/b03-c4-station-restart.md). Les quatre rejets, la puissance et les paliers sont vérifiés. Les deux bascules sont décelées 9,62 s et 15,28 s après le témoin fin. |
| B04 · `f4d8882` | Intégré | [Événements conditionnels](../science/validation/transient/b04-conditional-events.md). Trois manœuvres, hystérésis, ordre des commandes retardées, excursion brève et mesure initiale manquante. Une localisation à 1 s impossible reste signalée. La surveillance reste échantillonnée. |
| B05 · `606909c` et `a953c06` | Intégré | [Onde analytique et Cha09](../science/validation/transient/b05/README.md), puis [deux codes sur 11 et 40](../science/validation/transient/b05/reseaux-passifs.md) et trois grilles. Journées complètes sur 11 et sur le 40 à pressions relevées. Sur le 40 brut, préfixe commun limité à 21 300 s, dépassement du seuil de pression sur la grille grossière. Les ouvrages actifs restent à valider séparément. |
| B06 · `0ac7c63` et `f92ecf2` | Intégré | [Débit livré, combustible, butées et marges](../science/validation/stations/b06.md) sur tous les pas acceptés. C4 et C9, identité R04 et rejeu des études jour et pointe. Enveloppe générique, travail idéal et redistribution à saturation vérifiés sur cas prédéterminés. Aucune qualification de machine installée. |
| B07 · `1d77d9e` | Intégré | [Réservoir idéal autonome](../science/validation/transient/b07-reservoir.md). Sur R05, stock de 7 200 kg atteint à 3 600 s et manque cumulé de 1 200 kg à 4 000 s. Le service reste autonome. Un [exemple couplé](../science/validation/transient/r05/README.md) relie le réservoir à une résistance stationnaire sans volume. |
| B08 · `4a30f41` | Intégré | [Édition et révisions](../testing/network-editor-b08.md). Brouillon, contrôle topologique, séparation annulable, comparaison et réouverture depuis SQLite. Conflit de mise à jour refusé. |
| B09 · `2359620` | Intégré | [Chronologie datée](../testing/transient-timeline-b09.md). À 5 kg/s, 414 000 kg en 23 h et 450 000 kg en 25 h. Deux commandes à 02 h 30 avec leurs décalages respectifs et une action conditionnelle. Masse prescrite et heure civile déclarée. |
| B10 · `1cef8cf` | Intégré | [Vues liées et rapport comparatif](../testing/transient-analysis-b10.md). Marge de −70 166,68 Pa à 400 s retrouvée dans la vue et le CSV. Le contrôle du déclenchement reste non résolu entre 200 et 201,294 s. Débit de station minimal à 60 s hors de la sortie à 120 s. |
| B11 · `738b888` et `18cbd95` | Intégré | [Stationnaire et NoVa](../../back/crates/gazflow-server/tests/stationary_service.rs). Même service Rust avec et sans IPOPT. Le rejeu à choix imposés reste disponible sans bibliothèque native. [Deux campagnes](../testing/campaigns-b11.md), arrêt forcé après deux blocs et reconstruction vérifiée des 1 463 pas ODRÉ. Recalcul du préfixe, file limitée au transitoire. |
| B12 · `18cbd95` | Décision prise | [Client de campagne](../architecture/adr/b12-campagnes.md) sans deuxième moteur. Les deux campagnes passent sans navigateur et sans accès réseau externe. Maintenir une API locale et le service Rust directement utilisable. |
| B14 · `6c397bd` | Partiel | [Manœuvres couplées](../science/validation/transient/b14/manoeuvres.md) et [fronts courts, C1](../science/validation/transient/b14/regularite.md). Sept trains atteignent 180 s, six franchissements restent non résolus à 0,4 s près. Parmi les neuf [études actives](../science/validation/transient/b14/journee.md), les trois journées à 40 nœuds satisfont les critères du banc après [correction du contrôle initial](../science/validation/transient/b14/equilibre-initial.md). Six études restent refusées. F1 reste ouvert. [Réduction de pointe](../science/validation/transient/manoeuvres40/README.md), butée et reprise vérifiées sur trois grilles avec réservoir. |
| C01 · `9ca5660` | Intégré | [Comparaison CH₄/H₂](../science/validation/h2-binary-thermophysics/README.md). Les deux implémentations GERG concordent. Les écarts dépassent l’incertitude publiée sur 62 densités sur 391 et sept célérités sur neuf. GERG reste le modèle par défaut. La détente réelle est à qualifier. |
| C02 · `bcae8c2` | Publié avec `4d975b4` | [Transport à capacité bornée](../science/validation/transient/c02-quality-memory/README.md). Front au 97e intervalle et inversion. Le remappage alternatif à 24 cellules est écarté. La campagne à grande échelle relève de C05. |
| C03 · `bcae8c2` | Publié avec `4d975b4` | [Deux capacités radiales et conditionnement](../science/validation/transient/c03/README.md). Essais sur trois jours, conduite scellée, inversion et reprise. Les démarrages fortement hors équilibre peuvent rencontrer le plancher du schéma. |
| C04 · `9351daa` | Publié avec `4d975b4` | [Origines, mélange, PCS, Wobbe, énergie et durées hors limites](../science/validation/transient/c04-delivery/README.md). Fermeture par constituant et énergie sur un témoin couplé de 48 s, avec reprise à 24 s. |
| C06 · `beb3ddc` | Intégré | [Classement mixte et rejeu R09](../science/validation/nominations/c06/README.md). Cinq cas, trois modes. La combinaison la moins chère passe de deux rejeux à un en nominal. Au plafond de 1 MW, son rejet impose un deuxième rejeu. Aucun certificat global. |
| C07 · `4d86803` et `0352193` | Publié avec `4d975b4` | [Classement mixte et vérification](../science/validation/nominations/c07/README.md). Petits cas comparés à l’exhaustif et trois cas publics conservés sur 11 et 40. Les trois recherches infructueuses à 582 sont conservées. Le [point `cold_3104`](../science/validation/nominations/c07/README.md#point-vérifié-sur-gaslib-582) satisfait le critère de rejeu de l’étape 6 historique, à commandes continues imposées et cinq stations arrêtées. La recette de transport actif relève de C12. |
| C08 · `1c5df60` | Intégré localement sur le périmètre passif | [Comparaison de variantes](../science/validation/nominations/c08/README.md) aux horizons fixés. Intervalles de demande non servie et valeur actualisée des investissements et charges. Test de pression contraignante, coupe du corridor GasLib-11 et double conduite analytique. |
| C09 · `91285ce` | Publié avec `4d975b4` | [Compte économique](../science/validation/transient/c09/README.md) sur deux fournisseurs et deux livraisons avec stock et pertes. Règle `source_mass_v1` vérifiée sur 28 valeurs indépendantes et en HTTP avec archive. |
| C10 · `c4f9648` et extension | Partiel | [Plan sur deux jours](../testing/transport-plan-c10.md), prévision figée avant J et coût C09 sur départ stationnaire avec suivi de qualité. L’état fourni ne reçoit aucun coût implicite. Le [rejeu continu de 48 h](../science/validation/planning/actif40/README.md) conserve le passé à la révision J2 avec calendrier connu dès le départ. |
| C11 · `8da1f67` | Intégré localement sur témoins | [Recherche multi-périodes](../science/validation/planning/c11.md). Optimum entier 5 puis deux plans hydrauliques détaillés, même passé et même livraison de 360 kg. L’écart entre calendrier et stock limite la comparaison financière. |
| D01 · `455ffa5` | Publié avec `4d975b4` | [Horloge de rejeu](../testing/replay-d01.md) avec doublon, révision, retard et heure répétée. [H₂-SimNet](../science/validation/series/h2-simnet/README.md) fournit 210 000 valeurs rejouées en continu puis avec reprise. |
| D02 · `efa8f78` | Partiel | [Repli sur conflit et comparaison sur cinq tirages](../testing/observation-prevision-r12.md). [Estimation hors ligne](../testing/estimation-d02-results.md) sur conduite, amélioration sur 4 191 points communs. La [reconstruction statistique sur H₂-SimNet](../science/validation/series/h2-simnet-d02/results.md) échoue aux critères sur les deux canaux. Un [essai hydraulique synthétique à une maille](../testing/estimation-d02-mesh.md) étudie l’observabilité et les lacunes sans réutiliser les deux séries réservées. [Cycles d’une minute](../testing/surveillance40.md), 27 estimations disponibles sur 30. |
| D03 · `288164a` | Intégré localement sur agrégats | [Prévision horaire](../testing/forecast-d03/README.md) sur cinq séries publiques. En 2025, la méthode calendaire réduit l’erreur absolue moyenne de 9,6 à 21,3 % sur les quatre distributions. La persistance est conservée pour les centrales. [Janvier à octobre 2026](../testing/forecast-d03/resultats26.md), correction des intervalles refusée pour les dix couples série et délai. |
| D04 · `4f5310a` | Intégré localement sur banc | [Anticipation](../testing/anticipation-d04.md) à 15 et 60 min, deux variantes et reprise. Quarante fenêtres complètes en continu, cinq cycles avec état périmé ou indisponible. Le budget de 500 ms porte sur le banc à une conduite. [Plans révisés chaque minute](../testing/surveillance40.md), proposition réduite ou abstention en cas de difficulté. |
| D05 | Banc synthétique | [Alarmes](../testing/incidents-d05.md) sur 627 créneaux réservés. Cinq pertes sur sept détectées, trois localisations uniques et deux ambiguës. Aucune fausse alerte dans ce corpus. Le [test de biais commun](../testing/surveillance40.md) provoque une fausse alarme malgré un compteur tiers. |
| D06 | Banc local | [Accès et restauration](../testing/access-and-restore-d06.md) avec quatre rôles, audit et approbation par empreinte. La protection activée suit la sauvegarde de la base. |
| D07 | Banc local | [Connecteurs en lecture seule](../testing/connecteurs-d07.md) avec décision D06 avant lecture et contrôle de l’attestation de l’ingestion dans SQLite avant publication vers un collecteur simulé. |
| D08 | Banc synthétique | [Décision sur état estimé](../testing/transport-plan-d08.md). La révision porte les empreintes des observations, du cycle et du plan. La fraîcheur est contrôlée à la décision. |
| D09 | Banc local | [Interruption et reprise](../testing/continuite-d09.md). Sur le banc, la plus lente des 13 soumissions passe de 6,30 s à 19,2 ms en préparant l’empreinte avant ouverture. Le calcul du jour est rétabli en 64,05 s après restauration. |
| D10 | Banc composite | [Rapport de rejeu](../testing/recette-d10.md). Les mesures agrégées, la reconstruction statistique et le banc hydraulique ont des verdicts distincts. |
| E01 | Banc synthétique | [Formation hors ligne](../testing/formation-e01.md). Une horloge virtuelle règle la séance à deux rôles et le débriefing. |
| E02 | Banc cinématique | [Suivi d’un racleur](../testing/pig-tracking-e02.md). Distance et instant de passage découlent du chemin et des vitesses fournis. |
| E04 | Banc de comptage | [Énergie par intervalle](../testing/comptage-e04.md). La couverture et la substitution sont publiées indépendamment de la somme des intervalles connus. |
| E05 | Référence analytique | [Distribution basse pression](../science/validation/distribution/e05/README.md). La référence sépare la pression absolue du gaz et la pression relative à l’air local. |
| E06 | Refus réseau et [calcul de cuve](../science/model/blowdown-e06.md) | [Transitoires rapides](../science/validation/transient/e06/README.md). Les déclarations hors domaine interrompent la demande avant création d’une simulation. [Paroi d’acier](../science/validation/transient/e06/detente/thermique40/README.md) et [réseau de recherche](../science/validation/transient/e06/rupture40/README.md) étudiés séparément. |
| E07 | Banc Linux | [Migration et retour arrière](../testing/deploiement-e07.md). Le retour à la base antérieure exclut les écritures qui suivent la capture. |
| E08 | Partiel | [Risque d’hydrates](../science/validation/hydrates-e08/README.md). Les zones contredites par deux mesures rendent une réponse indéterminée. [Deux séries de dissociation](../science/validation/hydrates-e08/validation40/README.md) confirment 22 points dans le domaine. Les exclusions restent en place. |
| E03 | Banc thermodynamique | [Propriétés des corps purs](../science/validation/special-gas/e03/README.md). Les mesures et la comparaison de modèles restent séparées par fluide, phase et propriété. |
| B13 | Partiel | [Mesures sur 135 nœuds](../science/validation/benchmarks/d14-full-networks/README.md). Chronométrage facultatif sur un, deux et quatre fils. Le défaut d’assemblage reste séquentiel. La [quinzaine](../science/validation/transient/b13/pointes/campagne/stock/quinzaine.md) ajoute une relecture des 14 clôtures et une seconde simulation à 588 sorties comparées. |
| C12 | Partiel | [Planification à budget CPU fixe](../science/validation/planning/c12.md). Sept variantes comparables sur huit. Le contrôle strict exclut l’économie lorsque le rapprochement du calendrier et du stock échoue. [Trois plans avec compression](../science/validation/planning/actif40/README.md) vérifient le coût des achats et les livraisons à chaque sortie. |
| C05 | Banc de grande taille | [Transport global sur 4 197 nœuds](../science/validation/transient/c05/README.md). Le témoin sans réduction passe les 24 h en 808 pas avec un défaut de masse de 3,646 × 10⁻⁸ kg. La comparaison à 256 reste incomplète à 81 225 s. À la fin du calcul sans réduction, 701 nœuds restent hors pression. [Autres commandes et limites déclarées](../science/validation/transient/c05/echelle40/README.md), contrôle des 4 292 cellules sur le réseau complet. |

**Recevabilité des preuves.** La [matrice](../science/validation/README.md#nature-des-preuves-et-portée-des-recettes) précise les références et les lacunes par résultat. Le [contrôle de séparation](../science/validation/series/README.md#réserver-les-mesures-pour-la-validation) exclut tout recouvrement entre réglage et validation avant comparaison sur une grille instrumentée. Aucun jeu de terrain complet n’a été retenu.

**Revue croisée** (`d6ba990`, `1ed37ef`, `8742371`). Le contrôle des tables préserve les identifiants cités et refuse les puissances négatives. La relecture JSON conserve la précision des nombres. Les dates initiales à zéro signé ont une empreinte commune. Une interruption conserve les déclenchements, les reprises et les réductions déjà observés. Les réseaux de rejeu restent consultables après réouverture de la base. La recette A10 sur `8742371` retrouve exactement les trois bilans et les deux empreintes de commandes de `8f1f1b1`. Le réservoir refuse de publier deux masses brutes incompatibles avec la variation de stock à la précision du calcul.

**Vérifications avant la fusion `006eaeb`.** Sur `1cef8cf`, les deux contrôles Clippy passent. Le workspace Rust réussit 522 tests sans IPOPT et 562 avec IPOPT, avec quatre tests ignorés par défaut dans chaque passe. Les 292 tests du front, les parcours Chromium A09 et B08 à B10, les exemples OpenAPI et les trois relectures à froid sur `fa7a408` ont été vérifiés. Les 18 tests de séries incluent la séparation des fenêtres de calibration et de validation.

**Vérifications locales sur le code de `8742371`.** Après interruption des deux processus de test, les cibles inachevées ont été relancées. La liste des 89 cibles de chaque configuration et les noms de tests ont été rapprochés des suites complètes précédant la revue. 494 tests Rust standard et 533 avec IPOPT réussissent, sans double comptage dans chaque suite. Les quatre exclusions par défaut couvrent les deux scénarios adaptatifs C4 et C5, le transitoire global sur 4 197 nœuds et le diagnostic externe GasLib-39. Ce dernier a été vérifié séparément dans les deux configurations. Les 274 tests front, le typage, ESLint, la compilation, les deux recettes Chromium et les contrôles de 25 réponses ou trames du serveur passent également.

La [matrice scientifique](../science/validation/README.md) conserve ses 24 comparaisons réussies et le recoupement entre modèles à 179 valeurs sur 189 dans le seuil descriptif de 0,1 %. L’arrondi JSON à la lecture de la référence TRR154 de `pipe01_entry01_entry03` déplace uniquement le dernier chiffre de ce débit. Le débit simulé et la tolérance de 10⁻⁶ kg/s restent identiques. Les 14 comparaisons TRR154 de l’état initial passent. La recette C01 et son manifeste sont conservés hors des cas JSON du noyau à partir de `0fde2f8`.

**Contrôles du 17 décembre sur `4d975b4`.** Deux contrôles Clippy réussis, 580 tests Rust sans IPOPT et 619 avec IPOPT, quatre essais ignorés par défaut dans chaque configuration. Les essais de durée, de performance et de convergence sont distincts. Les résultats des nouvelles études sont à lire avec leurs domaines, leurs critères et leurs refus. Le navigateur couvre six parcours. Les 296 tests d’interface, 34 exemples HTTP et 16 tests du contrat d’archive passent. Le [budget de calcul](#calcul-multicœur-et-vectorisation) s’applique à l’ensemble des travaux du poste.

## 1. Décision et périmètre

**Viser d’abord le remplacement d’une étude de transport de 24 h.** Un ingénieur importe un réseau, part d’un état initial explicite, prépare le jour nominal, une pointe et une indisponibilité, règle ses ouvrages, explique la première limite atteinte et compare deux plans à service et stock final comparables. Un collègue rejoue le dossier après redémarrage sans assistance du développeur.

**Règle générale de validation.** SIMONE est une référence de fonctions décrites publiquement. Les courbes et sorties de SIMONE publiées par les chercheurs servent aux comparaisons documentées. Indiquer quelles données servent au réglage, lesquelles sont imposées au calcul et lesquelles restent réservées à la notation. Pour chaque lot, chercher d’abord des données publiques qui contiennent la grandeur à prédire. Si elles manquent ou ne sont pas comparables, construire dans le même lot un essai à résultat déterminé avant exécution. La section 7 relie les 54 lots à 23 usages, à leurs sources et aux cas de repli.

### Ce que la revue change

- **Première démonstration.** A06 fournit le rejeu d’une configuration de stations déjà déterminée. La recherche d’une nouvelle configuration reste séparée. L’outil de campagne et une éventuelle CLI s’appuient sur le service complet en B11. B01 fournit l’API d’import des tables nécessaire à la recette graphique.
- **Résultats réduits.** Hors grille, certains pas n’ont aucune hydraulique détaillée. A03 et A07 utilisent l’état accepté et déclarent la couverture. B06 complète ce bilan à partir des rapports locaux des stations. Une donnée absente ne vaut jamais zéro.
- **Possibilité de faire un essai tôt.** Dès A10 et B05, présenter un cas hors ligne à commandes figées et pas imposé, sur les domaines qualifiés. Le confronter aux cas analytiques puis aux trajectoires publiques comparables. Si cet essai échoue, traiter la première divergence avant de multiplier les scénarios. La recette complète B14 et F1 reste obligatoire pour le périmètre d’études visé.
- **Planification.** Le plan J et J+1 alimenté par fichiers en C10 ne couvre pas l’initialisation par un état estimé. Tester ce second parcours en D08 et F3, avec une horloge simulée et des états de référence reconstruits indépendamment.

Le [plan de décembre](plan-parite-simone.md) a déjà livré une grande partie de la physique et les imports initiaux. Conserver ses acquis. Remplacer son étape 5B par le protocole public A05 et F1, reprendre son étape 6 dans C06 et C07, la journée sur 4 197 nœuds dans C02 et C05, le contrôle adaptatif dans B02 à B04. Les chiffres historiques figurent dans le [suivi du noyau](plan-noyau-v2-lots.md), les hypothèses dans les [limites scientifiques](../science/limitations.md).

Le périmètre provient du catalogue public de l’éditeur. Pour chaque usage, distinguer la couverture fonctionnelle, la vérification numérique et la validation physique. Une fonctionnalité présente dans les deux produits ne garantit pas des sorties identiques.

| Travail de l’utilisateur | Référence publique | Lots concernés | Preuve à produire |
|---|---|---|---|
| Préparer un réseau et ses scénarios, comparer et publier | [Édition, profils, graphiques et contrôles](https://www.simone.eu/simone-simonesoftware-userenvironment.asp) | A01 à A10, B01, B08 à B12 | Rejeu à froid et étude complète sans modification manuelle du JSON |
| Simuler un réseau avec stations, régulation et stockage | [Simulation](https://www.simone.eu/simone-simonesoftware-simulation.asp) | B02 à B07, B13 et B14 | Modes, marges, timing, puissance, stock et contraintes confrontés à des chroniques indépendantes |
| Calculer température, composition, mélange, énergie et domaine de formation des hydrates | [Chaleur et mélange](https://www.simone.eu/simone-simonesoftware-simulation.asp), [gaz spéciaux](https://www.simone.eu/simone-simonesoftware-special.asp) | C01 à C05, E03, E04, E08 | Domaine qualifié par fluide, données thermodynamiques et livraisons vérifiées |
| Déterminer capacité, consignes économiques et investissements | [Optimisation et coûts](https://www.simone.eu/simone-simonesoftware-optimisation.asp) | C06 à C09, C11, E05 | Contraintes rejouées et coût comparé à service égal, y compris combustible et stock |
| Construire le plan du jour et du lendemain | [Net Schedule Management](https://www.simone.eu/simone-simonesoftware-nsm.asp) | C10 à C12, D08 | Renomination, variantes comparées et export approuvé avec passé gelé |
| Prévoir la demande, estimer l’état et surveiller | [Simulation en ligne](https://www.simone.eu/simone-simonesoftware-onlinesimulation.asp) | D01 à D10 | Rejeu isolé sur séries publiques et états synthétiques connus, avec données masquées |
| Former, suivre des racleurs, fournir les outils à plusieurs équipes | [LIWACOM](https://www.liwacom.de/simone-software/), [retour d’expérience de formation](https://www.liwacom.com/fileadmin/user_upload/09_Nuno_Rebelo_Pedro_Vasconcelos_Gas_Network_Operation_Testing_and_Training_System.pdf) | D06, E01, E02, E06, E07 | Recette distincte par module, plateforme et rôle |

**Périmètre de livraison.** Après B et F1, publier les cas d’étude vérifiés avec leurs domaines. Après C et F2, ajouter les décisions de planification rejouées. Préparer D sur fichiers en parallèle. Traiter les modules E au cas par cas. Distinguer ce périmètre de la mise en service ou de la certification.

### Remplacement d’une tâche et limites de la parité

Les 54 lots organisent le travail. Les [23 scénarios](#registre-des-23-usages) servent à décider si un utilisateur peut remplacer une tâche. Pour chaque scénario, relever la tâche effectivement accomplie, son domaine, la preuve, le budget de calcul et le premier manque constaté. Le verdict « remplaçable » demande un parcours complet reproductible, un résultat conforme aux critères scientifiques définis avant l’essai et un délai mesuré compatible avec l’usage. Un calcul refusé à bon escient reste une limite de couverture.

| Périmètre | Ce que la réussite du programme permettrait de proposer | Ce qu’elle laisserait à qualifier |
|---|---|---|
| F1, R01 à R06 | Étude de transport sur 24 h, de l’import au rapport et au rejeu par un collègue. Comparer nominal, pointe et indisponibilité avec stations actives. | Réseaux et modes en dehors des cas validés, courbes réelles des machines, interaction d’un stockage avec le réseau. |
| F2, R07 à R11 | Aide au choix d’un plan, de la capacité et des investissements. Rejouer les décisions à service, historique et stock comparables. | Robustesse sur le parc de l’utilisateur, qualité des solutions sous contrainte de temps, optimalité au-delà des problèmes bornés. |
| F3, R12 à R15 | Estimation, prévision, diagnostics et reprise sur une horloge de test avec données cachées. | Centre de conduite réel, intégrations SCADA et SIG sur site, délais garantis et qualification terrain. |
| F4, R16 à R23 | Extensions dont chacune dispose d’une recette et d’un domaine identifiables. | Une cinématique prescrite ne qualifie pas le mouvement réel d’un racleur. R19 exclut l’habilitation de facturation. R21 peut conclure à un refus. R23 peut rester indéterminé. |

La priorité métier est d’autoriser un premier remplacement en bureau d’études lorsque F1 et les scénarios F2 nécessaires à la décision sont acceptés. Une qualification industrielle générale requerrait des preuves supplémentaires. Obtenir d’abord des séries publiques synchronisées avec géométrie et commandes. À défaut, publier la lacune ainsi que les résultats des témoins indépendants.

## 2. Commencer dès la première session

Prendre quatre agents de réalisation comme hypothèse initiale, avec une coordination et une relecture indépendantes. Si l’équipe disponible comprend quatre personnes ou sessions au total dont une dédiée aux revues, planifier avec trois exécutants. La coordination lit [AGENTS.md](../../AGENTS.md), relève le SHA de départ, définit les interfaces que les lots peuvent modifier et consigne les tests rouges avant toute modification. Lancer en parallèle les quatre missions suivantes sur des périmètres séparés. Dès cette première vague, A02 lance l’inventaire F0 des sources et documente les cas analytiques de repli avec A03. Chaque responsable de lot poursuit la recherche pour ses observables.

| Mission | Propriété des fichiers au départ | Premier test à écrire | Piège à éviter |
|---|---|---|---|
| A01, contrat | Nouveau dossier docs/contracts/study-v1 et exemples de validation | Un dossier minimal passe, le même avec unité indéfinie est refusé. Un validateur séparé vérifie les empreintes des fichiers. | Ne pas toucher OpenAPI avant accord sur le format ni exiger le fichier d’origine pour lire une archive v2 |
| A02, données | Nouveau dossier docs/testing/corpus/synthetic/odre et script de campagne dédié | À calendrier identique, la série horaire égale l’extraction des pas complets mais ne contient pas leur pic | Le profil ODRÉ est réel, le réseau d’essai est fictif. Ne pas confondre pression simulée et pression mesurée |
| A03, calcul | Nouveau module de bilan et test unitaire dans gazflow-core, raccord minimal dans le module parent | Produire le bon maximum sur une suite de pas avec un rejet plus élevé, deux maxima égaux et une fin anticipée | Aucun accès à SQLite ou aux structures de réponse HTTP. Ne pas modifier le contrôleur de pas |
| A04, import | Nouveau test gazflow-io/tests sur le réseau 39, puis v2/gaslib/network.rs si nécessaire | Les dix imports reproduisent le diagnostic de la borne. Une pression d’état nulle reste refusée | Ne pas assouplir le type Pressure ni réécrire les unités des fichiers bruts |

**Au retour de la première vague**, intégrer le contrat A01, relire les cas A02 et A04, poursuivre A03, ouvrir A05 et A06. Avancer B01 sur les tables sans deviner le sens de la pression nulle. En présence d’un cinquième et d’un sixième agent, A05 et B02 sont indépendants dès le départ. C06 peut aussi commencer tôt, sans réserver les fichiers du solveur.

### Dossier attendu et décisions d’architecture

1. **Conserver le monolithe modulaire Rust.** Introduire gazflow-study entre le serveur et les bibliothèques existantes. gazflow-core reste indépendant des fichiers et des transports. gazflow-io normalise les entrées. L’API et un éventuel exécutable local appellent le même service. Les décisions discrètes proposent des candidats, le vérificateur garde le dernier mot.
2. **Versionner les entrées avant les sorties.** Un dossier contient un manifeste, le réseau normalisé, les révisions d’ouvrages, l’état initial, les séries et manœuvres, les options du solveur et les empreintes. Enregistrer unité, base normale, fuseau, source et hypothèse par transformation. Lier une exécution au SHA, aux dépendances, aux options de compilation et au modèle. Distinguer identité du scénario et identité du calcul. Relire les [exports historiques](../architecture/export-contract.md).
3. **Séparer résolution des études et calcul.** Extraire d’abord la préparation et l’intégration transitoires de [transient.rs](../../back/crates/gazflow-server/src/api/v2/transient.rs). Utiliser un consommateur de pas typés. Calculer les indicateurs avant réduction des sorties. Une archive de courbes seule ne garantit ni le rejeu ni la visibilité des contraintes.
4. **Privilégier la CLI seulement quand elle supprime un obstacle.** Le banc API pilote déjà des campagnes. Au lot B12, mesurer le besoin d’un poste sans serveur et le coût de démarrage pour les régressions. Si le besoin est prouvé, limiter la première CLI à `gazflow check`, `gazflow run` et `gazflow compare`. Sinon conserver l’API et le lanceur de campagne. Aucune duplication des lois ou du parseur.
5. **Isoler les évolutions à risque.** Ajouter une option de modèle versionnée si les résultats physiques changent. Conserver le mode antérieur pour relire les études, le chemin sans IPOPT et un retour de migration testé. C06 vérifie notamment la licence du solveur, la distribution des binaires et la solution de repli avant C07.

## 3. Capacité de l’équipe et dépendances

Le 6 décembre 2026, 33 fusions figurent dans l’historique de main en suivant le premier parent des commits. Cette cadence motive le travail parallèle. Les fusions incluent des relectures et des corrections. Leur nombre ne mesure ni les heures réellement engagées ni la difficulté d’un nouveau modèle.

Un **cycle** représente une passe d’un agent avec un objectif testable, l’exécution des contrôles ciblés et la remise à la relecture. Le planning suppose la revue et l’intégration réalisées avant le début du cycle suivant. Si cette hypothèse échoue, suspendre uniquement les travaux qui dépendent de la livraison. Le coût affiché est une hypothèse de découpage. Pour un lot de plusieurs cycles, séparer la reproduction, la mise en œuvre, puis la confrontation indépendante selon son ampleur. Un lot de recherche peut épuiser le budget sans satisfaire son critère. Il reste alors ouvert.

| Périmètre cumulé | Lots | Charge en cycles-agent | 2 agents | 4 agents | 6 agents | Minimum théorique |
|---|---:|---:|---:|---:|---:|---:|
| A · Dossier rejouable | 10 | 16 | 13 | 11 | 11 | 11 |
| B · Études hors ligne | 24 | 54 | 28 | 17 | 17 | 17 |
| C · Planification et grands réseaux | 36 | 90 | 49 | 30 | 25 | 25 |
| D · Exploitation sur archives | 46 | 121 | 63 | 34 | 27 | 25 |
| E · Modules spécialisés | 54 | 151 | 77 | 40 | 30 | 27 |

**Lecture.** Les chiffres sont cumulatifs et supposent des expériences concluantes dès la première tentative. Le dernier scénario inclut tous les modules facultatifs. Pour reproduire la projection, parcourir les identifiants dans l’ordre et réserver le premier intervalle contigu assez long après tous les prédécesseurs. À chaque cycle, limiter le nombre de travaux à la capacité choisie et réserver toutes les zones de chaque lot. Deux lots qui ont une seule zone en commun ne peuvent pas se chevaucher. Évaluer les effectifs de un jusqu’au maximum disponible et retenir le calendrier le plus court, puis l’effectif le plus faible en cas d’égalité. Le minimum théorique ne tient compte que des dépendances. Les travaux des paliers ultérieurs remplissent les créneaux libres, si bien que deux paliers peuvent finir dans le même cycle. L’ordre choisi privilégie les premières livraisons et ne garantit pas la durée minimale. Les temps de revue et les ressources matérielles peuvent rallonger le calendrier. La recherche d’une référence et la préparation du cas de repli font partie du budget de chaque lot. Réestimer si les données exigent une étude supplémentaire. Cette simulation d’ordonnancement ne garantit pas la durée réelle.

### Onze premiers cycles avec quatre agents

| Cycle | Travaux réservés dans le scénario complet |
|---|---|
| 1 | A01, A02, A03, A04 |
| 2 | A03, A05, A06, B01 |
| 3 | A06, B01, B02, B05 |
| 4 | A06, B01, B02, B05 |
| 5 | A07, B02, B05, B07 |
| 6 | A07, B03, B07, C06 |
| 7 | A08, B03, B06, B07 |
| 8 | A08, B03, B06 |
| 9 | A09, B04, B06, B08 |
| 10 | A09, B04, B08, B11 |
| 11 | A10, B08, B09, B11 |

Le chemin **A01 → A06 → A07 → A08 → A09 → A10** impose au moins 11 cycles pour le dossier de démonstration dans ce découpage. Le résumé A07 doit être stabilisé avant son archivage A08. Sur le périmètre hors ligne, avec les charges retenues, quatre comme six agents demandent 17 cycles. Passer à six apporte davantage sur les grands réseaux et la planification. Réserver les agents supplémentaires en priorité aux contre-calculs indépendants et aux revues si le nombre de branches actives est déjà suffisant.

**Incertitude.** Les charges ne sont pas déduites des 33 fusions. Aucune conversion fiable en jours avant un essai de cadence. Après deux cycles, relever par lot l’attente de revue, la durée de CI, les réouvertures, les retards de données et les écarts de charge. Réestimer après A10. En particulier, il s’agit de budgets d’expérimentation pour B02 à B05, C02, C03, C07, D02, D05, E03, E06 et E08. Un résultat négatif ne débloque pas les lots qui exigent un succès.

**Arbitrage en cas de blocage.** Un zéro GasLib-39 ambigu bloque la déclaration de prise en charge de ce corpus, sans empêcher les tables dont les conventions sont attestées. Un blocage du pas adaptatif maintient le pilote dans le domaine qualifié à pas imposé. Un échec du premier étage mixte n’empêche pas C10 à configurations manuelles. Aucun de ces parcours limités ne permet de déclarer terminée la fonction manquante.

## 4. Règles d’exécution

- Un agent par lot, une branche `feat/simone-<identifiant>` en minuscules, un périmètre de fichiers et un relecteur distinct. Les zones de chaque lot sont réservées ensemble. Vérifier également l’absence de conflit réel de fichiers avant lancement. Réserver les fichiers communs Cargo, OpenAPI, types générés, routeur, matrice et suivi des lots à un seul intégrateur à la fois. Chaque agent propose sa partie du changement.
- Les dépendances désignent des contrats ou des résultats acceptés. Une mission peut préparer ses cas de test sur une interface figée. Elle ne s’intègre pas sur un prédécesseur rouge. Un prototype qui échoue rend un contre-exemple et un diagnostic. Ouvrir un lot de recherche ou limiter explicitement le domaine annoncé. Ne jamais relever une tolérance pour clore un ticket.
- Réserver un environnement et un cache de compilation compatibles par branche. Dans les campagnes de vitesse, dédier la machine au banc et fixer les fils de calcul. Ne pas exécuter cargo, npm ou npx sur l’hôte. Suivre le [guide des tests](../testing/README.md).
- À chaque lot, test qui met d’abord le manque en évidence, code, tests ciblés, documentation et preuve relue. À chaque intégration de palier, lancer [scripts/ci.sh](../../scripts/ci.sh), [scripts/validation.sh validation](../../scripts/validation.sh), les contrôles du corpus et la campagne longue pertinente. Contrôler les deux configurations IPOPT, les types, les essais de l’interface et la compatibilité des exports. Les tests ignorés ont un propriétaire et un verdict explicite.
- Pour toute loi modifiée, fournir référence, unités, hypothèses, domaine, conservation, cas limite et comparaison indépendante. Actualiser le modèle scientifique, ses limites, la matrice et le suivi du noyau. Pour les changements d’interface, respecter les quatre documents d’AGENTS.md. Aucun fichier de réseau privé ou brut sous back/dat dans Git.
- Le retour d’un agent contient identifiant, SHA de départ et de sortie, fichiers, commandes, verdict des tests, métriques avant et après, limites, migration et procédure de retour arrière. Suivre chaque lot avec les états « à faire », « en cours », « en revue », « accepté » ou « bloqué ». Associer à chaque acceptation un relecteur et une preuve conservée.

### Performance et architecture dès la conception

La performance fait partie de la recette de chaque changement du moteur, de la planification, de la collecte et de l’interface. B13 coordonne les mesures. Les autres lots gardent leurs propres critères scientifiques. Les [moteurs décrits par LIWACOM](https://www.liwacom.de/simone-software/) partagent les mêmes données. La présentation actuelle parle d’intégration explicite propriétaire. Une [notice antérieure d’Eustream](https://www.eustream.sk/files/en/transparency/gas-legislation/regulation-715/2009/eus_calculation_metodology.pdf#page=2) parle d’intégration implicite. Ces sources ne donnent ni l’algorithme complet de la version actuelle ni un chronométrage comparable. Garder un service de calcul commun, une entrée et un journal versionnés, des stratégies numériques interchangeables et des contrôles de validité explicites.

**Campagne exploratoire du 16 décembre.** Sur le [banc D14](../science/validation/benchmarks/d14-full-networks/README.md), 135 nœuds, 29 stations en by-pass, 3 533 cellules, 24 h, 288 pas adaptatifs et 1 728 étages. Deux chauffes puis 20 paires alternées sur huit processeurs logiques d’un poste partagé. Les 395 054 373 octets d’échantillons ont la même empreinte sur les 42 passages. Les builds instrumentés précèdent les intégrations de C02 à D04. Aucune conclusion sur la vitesse relative à SIMONE.

| Variante | Intégration médiane | p95 | Temps CPU médian | Pic résident médian du processus |
|---|---:|---:|---:|---:|
| Référence instrumentée | 27,665 s | 50,512 s | 85,5 s | 585 168 Kio |
| Densité isotherme simplifiée et lots de travail de 64 cellules | 29,901 s | 58,445 s | 81,7 s | 585 054 Kio |

Aucun passage chronométré sous 2 s. Les mesures partagées ne justifient pas de changer le moteur par défaut. Les médianes de référence sont de 9,162 s pour l’assemblage, 4,002 s pour l’historique, 3,927 s pour les résultats, 0,738 s pour les résolutions linéaires et 0,006 s pour les deux factorisations. Certaines durées sont imbriquées. La sérialisation des échantillons, 0,932 s en médiane, suit l’intégration. Le pic mémoire inclut cette opération.

**Ordre des expériences.** Conserver une référence exécutable et ne changer qu’un facteur à la fois.

1. **Mesurer avant de modifier.** Séparer import, tables, état initial, intégration, matérialisation des sorties, sérialisation, archivage et ouverture dans l’interface. Distinguer réponse à froid, à chaud et débit de variantes. Fixer la charge, les ressources et les budgets avant l’essai. Tester la non-régression fonctionnelle en CI et réserver les décisions de performance à un hôte dédié. Aucun autre agent ne compile ou ne mesure sur cet hôte pendant la campagne.
2. **Éliminer le travail répété à algorithme constant.** Tester séparément la réutilisation des tampons de Newton, les accès par conduite à l’historique, puis la préparation du réseau et la production des états intermédiaires. Invalider les structures à chaque changement pertinent de topologie, de commande, de gaz ou de maillage. Vérifier la réinitialisation des zones inactives. Exiger l’identité des sorties, diagnostics, décisions et refus pour une optimisation déclarée exacte.
3. **Réduire le nombre d’étages sous contrôle scientifique.** L’[essai de l’estimateur embarqué](../science/model/07-numerics.md) sur trois passages à 135 nœuds a donné 3,982 s et 580 étages contre 12,217 s et 1 728 étages pour le doublement. Comparer séparément les estimateurs à grille de restitution commune et à référence raffinée sur les régimes calmes, rampes, événements, inversions et reprises. Mesurer pression, débit, bilan, stock, énergie, combustible, rejets, temps de bascule et incertitude sur le front. Le doublement reste la référence. Étudier une commutation seulement après qualification des deux régimes et de leur transition.
4. **Réutiliser les études et maîtriser la mémoire.** Comparer le recalcul complet et la reprise au dernier état commun vérifié de plusieurs variantes. Contrôler que les révisions d’entrées, l’historique, les seuils et le préfixe concordent. Suivre la mémoire par pas, par conduite et pour l’archive. Les versions réduites doivent conserver les extrema, les bilans et les décisions. Sur C05, mesurer les deux politiques aux mêmes instants simulés. Séparer dépassements hydrauliques, défauts de bilan, saturation des parcelles et interruption externe.
5. **Comparer des architectures si les gains restent insuffisants.** Isoler un prototype explicite ou hybride sur les mêmes cas. Chiffrer ses contraintes de stabilité, son coût sur conduites courtes et son comportement aux manœuvres. Garder le solveur détaillé comme arbitre pour toute réduction employée dans une recherche de plans. Tester les variantes indépendantes en parallèle avec une enveloppe totale de CPU et de mémoire.

**Décision à chaque jalon.** Sur grand réseau, viser moins de cinq minutes
par commande de simulation, sur entrées préparées, lecture et écriture
comprises. Refuser un résultat hors tolérance quelle que soit sa durée.
Le [banc à deux et quatre threads](../science/validation/transient/c05/stabilite46/README.md)
mesure ce délai séparément de la recherche d’un plan. B13 retient 5 à 10 s ou moins pour la simulation de la journée calme D14-135 à pas de 300 s. Les 2 s restent un objectif d’optimisation. Définir séparément le délai acceptable d’une étude F1 complète avant sa recette. Pour F2, publier temps, mémoire, nombre de candidats par budget et qualité des plans rejoués. Pour F3, distinguer temps de cycle, redémarrage, files, observations périmées et pertes. Le budget de 500 ms du témoin D04 concerne une seule conduite. Pour F4, fixer une enveloppe par module. Après chauffe, réaliser au moins 20 paires sur hôte dédié pour D14 avec affinité et nombre de fils fixés, versions, entrées et empreintes comparables. Rapporter médiane, p95, maximum, CPU et mémoire. Conserver les contre-exemples et les régressions.

#### Calcul multicœur et vectorisation

Rayon intervient déjà dans [l’assemblage par cellule](../../back/crates/gazflow-core/src/assembly/system.rs) et [l’évaluation des indisponibilités](../../back/crates/gazflow-core/src/nova/contingency.rs). Les essais à huit threads ne mesurent pas le gain par rapport à un seul thread. B13 établit d’abord cette référence. Pour F1, choisir le nombre de threads qui réduit le délai d’une étude interactive. Pour F2, chercher à terminer plus de scénarios valides par heure à ressources fixes.

**Garder le poste disponible.** Avant chaque exécution, calculer la capacité CPU effective `C` de la machine en prenant le minimum entre les processeurs logiques accessibles par affinité et les quotas CPU applicables, y compris ceux des groupes parents. Pour les travaux GazFlow, retenir par défaut **au plus quatre threads de calcul et au plus la moitié de cette capacité**. Pour `C ≥ 2`, le budget global est `B = min(4, ⌊C/2⌋)`. Pour `0 < C < 2`, autoriser un seul travailleur sous un quota de temps CPU de `C/2`. Si la limite ne peut être assurée, différer le calcul lourd. Un réglage local peut réduire ce budget. Une demande excessive ne doit jamais lever la réserve. Depuis le 23 décembre 2026, cette règle s’applique aux campagnes passées par le [lanceur](../testing/cpu-budget.md). Un serveur déployé ou l’application de bureau utilise [tous les threads sauf deux](../../deployment/README.md#nombre-de-threads), ou le maximum choisi.

Partager le budget entre simulations, agents qui lancent des calculs, tests et compilations sur un même hôte. Fixer la taille des groupes de calcul et imposer aussi une [limite de ressources](https://docs.docker.com/engine/containers/resource_constraints/#cpu) commune aux processus. Sans enveloppe commune, répartir les quotas ou sérialiser les travaux. Ne pas déduire la consommation CPU du nombre de threads système, qui inclut les tâches en attente.

**Contrôle préalable B13.** L’[assemblage par défaut](../../back/crates/gazflow-core/src/steady/mod.rs) est séquentiel. Les chemins parallèles peuvent utiliser tout le parallélisme disponible avec [Rayon sans limite explicite](https://docs.rs/rayon-core/1.13.0/src/rayon_core/lib.rs.html#459-483). Dans [Compose](../../docker-compose.yml), `OMP_NUM_THREADS=1` ne borne ni Rayon ni le conteneur. Le [serveur](../../back/crates/gazflow-server/src/api/mod.rs) limite les simulations simultanées, pas le budget CPU total. Vérifier les limites avant la première tâche, les consigner et contrôler le temps CPU cumulé sous charge concurrente. Tester notamment 1, 2, 4 et 22 processeurs accessibles, un quota fractionnaire, deux clients simultanés et une demande de 32 threads sur 22. Attendre au plus quatre travailleurs de calcul au total dans ce dernier cas.

| Ordre | Travail prévu | Critère de décision |
|---|---|---|
| 1. Une simulation | Mesurer séparément assemblage, propriétés du gaz et historique. Découper les calculs indépendants par blocs de cellules ou de conduites. Déterminer le seuil sous lequel rester séquentiel. Préserver les dépendances entre pas et l’ordre des réductions. | Sur un petit réseau, D14 et un cas à stations actives, publier le seuil, la courbe de temps et le point de saturation. Vérifier les bilans, les bascules et la reprise avec chaque configuration. |
| 2. Mémoire et SIMD | Regrouper les données lues ensemble, réutiliser les tampons par thread et limiter les écritures concurrentes sur une même ligne de cache. Tester ensuite la vectorisation SIMD des boucles dominantes avec une voie scalaire portable. | Isoler chaque gain, d’abord sur un thread puis à plusieurs. Tester aussi les blocs incomplets. Confirmer le gain sur l’étude entière et contrôler les arrondis par rapport à la référence scalaire. |
| 3. Plusieurs scénarios | Prévoir un ordonnanceur commun à la CLI, au serveur et aux campagnes. À partir du quota CPU, de l’affinité et de la mémoire disponible, borner ensemble le nombre de scénarios actifs et les threads par scénario, y compris les bibliothèques natives. Journaliser les choix et permettre de les fixer pour un rejeu. | Sur un lot figé de variantes C10 à C12, comparer le choix automatique aux répartitions fixes. Relever débit, attente, p95 interactif et pic mémoire global sous charge mixte. Tester l’annulation et la libération des ressources. |
| 4. Plusieurs machines | Si une campagne dépasse encore le budget F2, distribuer les scénarios indépendants avec entrées et versions identifiées, reprise après interruption et dédoublonnage des résultats. | Comparer au même lot sur un hôte, transferts et collecte inclus. Vérifier les résultats par scénario après perte d’un exécutant. Étudier le GPU uniquement si le profil CPU après SIMD montre un calcul dominant qui en justifie le coût de transfert. |

**Protocole B13.** Tester **1, 2 et 4 threads** dans la limite du budget partagé. Sauter tout palier qui le dépasse et distinguer les anciennes mesures à huit threads. Le [banc D14](../../back/crates/gazflow-io/benches/d14_full_networks.rs) doit contrôler le plafond en plus de la positivité de `RAYON_NUM_THREADS`. Distinguer cœurs physiques et threads matériels, consigner les paliers indisponibles et fixer `OMP_NUM_THREADS=1` pour isoler Rayon. À charge identique, publier le temps médian `T(n)`, l’accélération `T(1)/T(n)` et l’efficacité `T(1)/(n × T(n))`. Pour les décisions sur D14, appliquer le protocole de 20 paires ci-dessus avec un seul paramètre modifié par comparaison. Conserver les mesures brutes et les empreintes des résultats.

**Recette C12.** Si le budget disponible est de quatre threads de calcul et si la mémoire le permet, comparer **1 × 4, 2 × 2 et 4 × 1** (scénarios simultanés × threads par scénario) sur la même liste complète de variantes. Adapter les répartitions aux machines plus petites. Mesurer séparément l’effet de la reprise au dernier état commun. Retenir la politique la plus rapide pour l’usage visé parmi celles qui respectent les budgets de délai et de mémoire ainsi que les critères scientifiques. Une modification de l’ordre des opérations qui change les résultats sort du cadre des optimisations exactes et exige une qualification numérique distincte.

### Contrats de sortie à ne pas confondre

- Dans [TimedSample](../../back/crates/gazflow-core/src/transient/step_control.rs), le drapeau `detailed` peut être faux. Le [serveur](../../back/crates/gazflow-server/src/api/v2/transient.rs) filtre ensuite les pas publiés. L’observation doit précéder ce filtre. Les données de transport sont traitées sur un chemin différent. Un maximum sur les pas acceptés ne garantit aucun maximum continu entre les pas.
- Ne pas reconstituer le débit de sortie d’une station par simple copie du débit entrant. Distinguer les extrémités, le combustible, les grandeurs nodales et les points intérieurs. Associer à chaque série d’indicateurs un nombre de pas couverts et un état complet, partiel ou indisponible. État initial séparé. À valeur égale, retenir le premier instant puis l’identifiant stable. Une exécution interrompue ne couvre jamais la journée entière.
- Vérifier les bilans signé et absolu sur les pas acceptés une seule fois, y compris après reprise. Une reprise conserve les extrema antérieurs et ne recompte pas la frontière commune. La [trame terminale](../../back/crates/gazflow-server/src/api/v2/transient/stream.rs), la réponse HTTP et l’archive doivent exposer la même couverture. Les archives antérieures ne reçoivent aucun résumé fictif.
- Pour chaque essai long, exiger un témoin positif d’exécution, empreinte du corpus, nombre de cas effectivement traités, statut et dernier instant. Le [test 4 197](../../back/crates/gazflow-io/tests/transient_day_4197_global.rs) peut retourner sans calcul si les données manquent hors CI. Un test ignoré, vide ou non exécuté ne compte pas comme un succès scientifique.

**Consigne à donner à un agent.** « Prends le lot indiqué dans le tableau et lis ses dépendances et la documentation associée. Déclare les fichiers avant de commencer. Cherche d’abord la référence publique et contrôle le fichier. Si elle manque, crée un cas calculable indépendamment, fige les résultats attendus et les seuils avant le test. Montre le cas qui manque, puis réalise la plus petite modification qui satisfait le critère. Vérifie sous Docker, conserve les fonctions historiques et publie le résultat selon le format ci-dessus. Si l’expérience invalide l’hypothèse, rends le cas reproductible sans assouplir la règle. »

## 5. Lots d’implémentation

Le chiffre de charge est en cycles d’un agent. Une ligne marquée « libre » n’a pas de dépendance logicielle. Tout lot relève du registre de validation publique de la section 7, y compris les lots libres. Les preuves attendues décrivent des objectifs, pas des résultats acquis.

### A. Dossier rejouable

Rejouer les dossiers jour et pointe à commandes figées, puis vérifier sur la conduite fictive un pic absent des heures de sortie.

| Lot et mission | Prérequis | Cycles | Zone | Réalisation | Vérification attendue |
|---|---|---:|---|---|---|
| **A01** · Contrat d’étude versionné (R02) | libre | 1 | contrats | Définir gazflow-study/v1 dans docs/contracts. Exemples nominal et interrompu. Distinguer empreintes des données normalisées, du calendrier réellement intégré, du moteur et de la restitution. Versionner unités, fuseau, conditions aux limites, états fournis et commandes retenues. | Rejeter empreinte modifiée, unité ambiguë ou version inconnue. Une autre cadence de calcul peut changer le résultat. La seule réduction des sorties à calendrier constant préserve l’identité du calcul. Lire encore les archives v2 sans supposer qu’elles sont rejouables. |
| **A02** · Corpus public et campagne ODRÉ (R03, R06) | libre | 1 | données | Tenir le manifeste des sources et recettes publiques. Reprendre les 72 valeurs ODRÉ, les quatre régimes analytiques, les conversions et les empreintes. Séparer contrôle rapide et campagne nocturne. | Les quatre pressions calculées séparément sont retrouvées. Sur ODRÉ, 19 trajectoires et 5 restitutions réduites coïncident à instants identiques. Le comparateur détecte une unité faussée. |
| **A03** · Extrema aux pas acceptés (R03, R06) | libre | 2 | bilan | Construire un accumulateur borné dans gazflow-core, alimenté même lorsque TimedSample.detailed est faux. Utiliser state.pressure_pa_abs, state.element_inlet_flow_kg_s, profils de conduite et stock. Ne pas déduire une sortie de station ou une marge indisponible de l’entrée. | Avec un rejet, des ex æquo et un arrêt, retrouver le balayage exhaustif des pas acceptés. Rapporter séparément état initial, bilans signé et absolu, heure, objet et couverture par grandeur. Toute marge indisponible reste indéterminée. |
| **A04** · Diagnostic des imports GasLib-39 (R01) | libre | 1 | import | Ajouter un test gazflow-io sur les 10 scénarios et les 6 bornes à zéro. Distinguer borne de commande, absence et pression physique. Documenter les options d’interprétation du fournisseur. | Erreur contextualisée pour CV_E et inventaire des six bornes. Tests bar et barg sur un cas minimal. Conserver intact le corpus, aucune conversion implicite. |
| **A05** · Comparateur de références publiques 5B (R03) | libre | 1 | recette | Porter F0 dans docs/science/validation. Vérifier provenance, licence, nature des grandeurs et comparabilité des fichiers. Accepter une série mesurée, un calcul tiers ou un cas prédéterminé, avec justification du choix. | Sur des séries construites indépendamment, détecter biais, inversion de décision, décalage d’une heure et lacunes. Une entrée imposée ne peut pas valider une sortie. Une mesure et une série synthétique restent identifiables. |
| **A06** · Service de calcul partagé (R02) | A01 | 3 | service | Créer gazflow-study dans back/crates. Extraire de Job::prepare et Job::integrate le calcul transitoire et son initialisation stationnaire à commandes fixées. Adapter API et consommateur de pas typés sans introduire HTTP ou SQLite dans la bibliothèque. | À commandes identiques, les chemins Rust et HTTP GasLib-11 donnent les mêmes statuts, états, estampilles et instants. Distinguer le rejeu hydraulique d’une configuration et la recherche NoVa qui reste dans B11. |
| **A07** · Résumé intégral dans l’API (R02) | A02, A03, A06 | 2 | api | Intégrer A03 à simulate_observed avant publishable, sans réactiver le détail partout. Couvrir les modes hydraulique, thermique et qualité. Mettre à jour HTTP, fin du flux direct et rejoué, contrat OpenAPI, types et export. | Résumés identiques des cinq paires A02 à calendrier fixé, plus cas à station active, qualité, thermique et arrêt avant la première sortie. Si aucun pas n’a été accepté, aucune valeur fabriquée. Ne pas conserver une trajectoire complète en mode réduit. |
| **A08** · Persistance et rejeu à froid (R02) | A01, A06, A07 | 2 | stockage,api | Persister réseau, scénario, commandes, synthèse et identité du binaire via migrations SQLite versionnées. Exporter un dossier autonome avec les pièces redistribuables. Identifier et vérifier chaque référence externe manquante. | Réimporter à froid en base vide avec identifiants locaux distincts et retrouver les indicateurs. Refuser données altérées et chemins hors dossier, borner la décompression. Tester une migration depuis une ancienne archive v2, lecture sans promesse de rejeu. |
| **A09** · Comparaison de deux variantes (R06) | A07, A08 | 2 | interface | Dans le front, dupliquer une journée, modifier le profil, afficher différences de données, courbes synchronisées, marge minimale et origine de la contrainte. Rendre visible une sortie partielle. | Un test de bout en bout montre un pic hors grille horaire, une variante lissée et une interruption. L’utilisateur retrouve l’objet, l’heure et le périmètre calculé sans éditer de JSON. |
| **A10** · Démonstration reproductible (R02) | A04, A05, A09 | 1 | recette | Fournir deux dossiers GasLib-11 jour et pointe à commandes explicitement enregistrées et le cas ODRÉ fictif. Rejouer l’hydraulique à froid. Tester séparément la démo NoVa existante. Aucune nouvelle recherche de configuration n’est requise pour le rejeu. | Deux installations retrouvent les mêmes contraintes actives, marges qualifiées et statuts. Vérifier la station en service sur la pointe. Citer l’empreinte des commandes figées et les valeurs non disponibles. Rapporter séparément le diagnostic GasLib-39. |

### B. Études hors ligne

Faire préparer une journée avec des ouvrages actifs par un ingénieur indépendant. Confronter les marges, les bascules et les bilans au protocole F1.

| Lot et mission | Prérequis | Cycles | Zone | Réalisation | Vérification attendue |
|---|---|---:|---|---|---|
| **B01** · Tables, unités et cartographie (R01) | A04, A01 | 3 | import,api | Étendre les tables aux courbes mesurées, moteurs, coordonnées et unités. Ajouter l’accès aux tables via l’API v2 et ses types, aujourd’hui disponibles uniquement via les outils d’import locaux. Préserver la distinction absolue, relative et normale. | Importer depuis le serveur et réexporter sans perte de carte machine ni d’unité. Tester le refus explicite d’une entrée ambiguë. Pour 39, maintenir le refus strict tant que la convention n’est pas étayée. Exiger 10/10 imports avant de déclarer 39 pris en charge. |
| **B02** · Ruptures de pente et C5 (R03) | libre | 3 | pas | Isoler l’échec du régulateur à 3 600 s dans transient/step_control.rs. Comparer alignement des ruptures, reprise amortie et raffinement admissible. Étudier l’erreur locale et le plancher conjointement. | Réactiver le test ignoré de transient_mode_hysteresis, obtenir les deux bascules et les valeurs de C2 aux tolérances actuelles. Conserver les références antérieures. |
| **B03** · Station C4 et reprise (R03) | B02 | 3 | pas | Distinguer erreurs d’intégration, changement de régime et frontière de consigne. Revoir la reprise et la remontée en ordre sans détendre les seuils. | Réactiver le test de transient_station avec au plus 4 rejets au lieu de 50. Vérifier modes, puissance, combustible et sens retour. Le cas imposé et les essais de reprise restent verts. |
| **B04** · Événements et franchissements (R03) | B03, A03 | 2 | pas | Préciser l’ordre des événements simultanés, l’hystérésis, la localisation et le réarmement. Déclarer les intervalles non résolus. Ajouter un cas de franchissement bref. | Trois manœuvres dont une conditionnelle donnent l’ordre attendu. Un événement non résolu ne peut pas produire un diagnostic certain de respect des limites. |
| **B05** · Référence transitoire indépendante (R03) | A02, A05 | 3 | données | Chercher les chroniques et hypothèses de TRR154 sur 11 puis 40 nœuds. Si elles se limitent à l’initialisation, fixer les profils et produire une trajectoire indépendante avec un second code sur le sous-domaine comparable. Compléter par un cas de propagation linéarisé et Cha09. | Trois couples pas et maille, séries communes de pression, débit et stock, erreurs de phase et amplitude. Un comparateur limité à t = 0 ou un réseau simplifié ne valide pas 24 h avec ouvrages actifs. Vérifier aussi les factorisations Cha09. |
| **B06** · Stations et faisabilité locale (R04) | B01, A07 | 3 | machines | Qualifier les stations libres, génériques et détaillées, les montages série et parallèle, les modes et les limites. Suivre débit de sortie réel, combustible et marge de station à chaque pas accepté via une observation minimale, même hors grille. | À défaut de cartes ouvertes exploitables, utiliser une courbe à interpolation connue, une saturation et un bilan du combustible. Vérifier la détection de la marge hors grille sur station active. Distinguer le test du modèle et la qualification de la machine. |
| **B07** · Stockage et temps de tenue (R05) | A06 | 3 | ouvrages | Modéliser un réservoir agrégé avec inventaire, pression et courbes d’injection et soutirage. Calculer le temps jusqu’à la première contrainte après indisponibilité, avec incertitude temporelle. | Sur un cas analytique, retrouver variation de stock, saturation et temps de tenue à la résolution définie. Interdire retrait hors inventaire. Tester une coupure puis une reprise. |
| **B08** · Éditeur graphique du réseau (R01) | A08, B01 | 3 | carte | Construire dans StudyMapV2Page une édition schématique et géographique par couches avec bibliothèques d’ouvrages, branchement, séparation, annulation et comparaison de révisions. | Un ingénieur ajoute un ouvrage, détecte une composante sans référence, corrige, annule et rouvre une révision. Les identifiants et les attributs de calcul sont conservés. |
| **B09** · Chronologie des manœuvres (R03) | A09 | 3 | interface | Éditer profils, consignes, composition, rampes, événements et conditions de déclenchement dans une chronologie. Gérer journée gazière, fuseau et heures répétées ou absentes. | Créer sans JSON une journée à trois manœuvres, deux programmées et une conditionnelle. 23 h et 25 h locales respectent la durée physique et l’intégrale prescrite. Rejeter les heures ambiguës sans décalage UTC et les actions incompatibles. |
| **B10** · Analyse des résultats (R03, R06) | B09, B06 | 2 | interface | Ajouter profils par chemin, groupes d’ouvrages, variables calculées avec unités, courbes XY, carte temporelle, trajectoire sur enveloppe machine, tables configurables, liste des contraintes et rapport comparatif. | Depuis un dépassement, retrouver le tronçon et le temps dans les vues liées. Les tables exportées et le rapport concordent avec le résumé du moteur. |
| **B11** · Exécutions durables et campagnes (R06) | A08 | 4 | stockage,service | Achever le transfert stationnaire et NoVa dans le service commun avec et sans IPOPT. Persister file, points de reprise compatibles et résultats par blocs. Prévoir annulation idempotente et lecture paginée. | Parité Rust et API avec NoVa sur jour et pointe, y compris chemin sans IPOPT. Redémarrage sans doublon. Une reprise conserve pas, modes, délais, historique transport et indicateurs, sinon refuser la reprise. Mesurer mémoire, attente et durée. |
| **B12** · Décision CLI et mode autonome (R02) | B11 | 2 | cli | Mesurer un besoin de calcul sans serveur sur les deux campagnes. Si confirmé, créer un exécutable mince check, run, compare. Sinon garder le client API de campagne et consigner le choix. | Rendre la décision avant développement. Si CLI, mêmes résultats et états sur étude, arrêt et recherche infructueuse entre API et CLI. Sinon joindre les campagnes et le motif. La disponibilité d’une CLI n’est pas un critère de parité. |
| **B13** · Performance et robustesse (R05, R06) | B04, B05, B11 | 2 | performance | Vérifier le plafond CPU partagé avant tout essai. Appliquer le [protocole transversal](#performance-et-architecture-dès-la-conception) et qualifier le [calcul multicœur et SIMD](#calcul-multicœur-et-vectorisation). Isoler les gains à algorithme constant et qualifier séparément les estimateurs. Mesurer de bout en bout, y compris transport, sorties, reprise et mémoire. | Sur D14, au moins 20 paires après chauffe sur machine dédiée, sorties et tolérances inchangées. Publier médiane, p95, mémoire et efficacité par nombre de threads. Distinguer délai accepté sur le 135 calme (5 à 10 s ou moins), objectif de 2 s et budget du parcours F1. |
| **B14** · Recette d’étude hors ligne (R05, R06) | A10, B04, B05, B07, B08, B10, B11, B13 | 2 | recette | Rejouer les études nominale, de pointe et d’indisponibilité, avec stations actives et stock final. Intégrer 11, 40 et un cas 135 aux hypothèses explicites. Le 582 avec choix automatiques relève de C07 et C12. | Parcours complet, rejouable et sans JSON. Documenter chaque marge et échec. Une pression hors borne ou une recherche infructueuse reste visible. Appliquer F1 en publiant les réserves par observable. |

### C. Planification et grands réseaux

Rejouer les décisions de planification avec des données de gaz et de machines complètes. Distinguer une validation physique d’une preuve de performance à grande échelle.

| Lot et mission | Prérequis | Cycles | Zone | Réalisation | Vérification attendue |
|---|---|---:|---|---|---|
| **C01** · Qualification des propriétés (R07) | A02 | 2 | gaz | Versionner la récupération des 391 densités ThermoML et des neuf célérités CH₄/H₂ de la revue. Comparer à GERG, au NIST et aux équations binaires alternatives. Chercher des mesures indépendantes de détente ou préparer un cas limite idéal. | Tableaux d’écarts signés et absolus par domaine avec incertitudes. Les 2 940 contrôles historiques passent. Aucun changement de modèle par défaut sans validation indépendante. |
| **C02** · Transport de qualité à mémoire bornée (R07, R08) | B05, C01 | 4 | qualité | Comparer réduction conservative des parcelles et transport alternatif sur un front, une inversion et un mélange. Suivre composants, enthalpie si activée, diffusion et temps de passage. | Retrouver les bilans et la forme de front dans les seuils gelés avant essai. Tracer croissance mémoire sur des horizons doublés. Rejeter toute réduction qui masque un front métier. |
| **C03** · Thermique dynamique (R07) | C01, B05 | 4 | thermique | Ajouter paroi, mémoire du sol et réchauffeur ou refroidisseur piloté. Mesurer l’erreur du couplage hydraulique, enthalpie et composition. Conserver le modèle historique sélectionnable. | Comparer relaxation analytique, cycle de plusieurs jours, inversion et détente. Fournir bilan énergétique et raffinement temporel. Renseigner toutes les hypothèses du sol. |
| **C04** · Mélange, énergie et qualité livrée (R07) | C02, C03, B06 | 3 | qualité | Décrire station de mélange, limites H₂, traçage des sources, PCS, indice de Wobbe et énergie par livraison avec bases de référence explicites. | Sur deux sources variables, fermer bilans de masse par constituant et d’énergie. Comparer au calcul indépendant à la livraison. Refuser une reconstruction de composition non identifiable. |
| **C05** · Grande échelle sur 4 197 (R08) | C02, B13 | 3 | performance | Rejouer transient_day_4197_global avec et sans réduction autorisée. Séparer cas global pseudo-critique et modèle détaillé. Tracer temps, interruptions, nombre de parcelles et mémoire. | Exiger 24 h complètes, résidus et mémoire mesurés. Vérifier avant lancement le réseau et hot_2476, puis la dernière seconde calculée, même si le test se termine sans échec en l’absence du corpus. Rapporter les violations du scénario tout ouvert séparément de la tenue numérique. |
| **C06** · Décision d’architecture pour NoVa (R09) | libre | 1 | optimisation | Comparer l’énumération existante et un premier étage mixte sur petit réseau. Définir frontière entre formulation, solveur optionnel et vérificateur. Examiner licence, déploiement et reproductibilité. | Une note versionnée fixe le contrat de candidat, la référence exhaustive, le budget et le comportement sans solveur natif. Aucun solveur imposé au cœur de calcul. |
| **C07** · Choix discrets et rejeu (R09) | C06, B06, B11 | 4 | optimisation | Configurer un premier étage mixte optionnel pour choix de machines et d’organes. À commutation réseau imposée, minimiser énergie ou coût stationnaire et rejouer le candidat par le vérificateur indépendant. Garder l’énumération de référence. | Comparer coût et faisabilité à l’exhaustif sur petit cas, conserver les solutions 11 et 40. Exiger un point rejoué sur une nomination publiée de 582 pour clore l’étape 6 historique. Journaliser les 76 combinaisons de mild_618, sans assimiler absence de solution et preuve d’impossibilité. |
| **C08** · Capacité, N-1 et renforcement (R10) | C07, B07 | 3 | optimisation | Étendre capacité et indisponibilité aux choix d’ouvrages, demande non servie, marge de sécurité d’étude et options de renforcement à plusieurs horizons. | Retrouver le goulot connu d’un réseau analytique, tester chaque indisponibilité et rejouer le renforcement. Comparer coût actualisé et service rendu sous hypothèses identiques. |
| **C09** · Coût transporté (R09) | C04 | 2 | coûts | Affecter prix d’achat, combustible, électricité et frais d’exploitation aux quantités livrées et au stock. Publier les règles d’allocation et leur version. | Fermer le compte économique sur deux sources, deux sorties, stock initial et final non nuls. Comparer à une feuille de calcul indépendante. |
| **C10** · Plan de transport J et J+1 (R11) | B09, B11, B06 | 4 | planning,interface | Préparer J et J+1 depuis un état daté, une prévision et les nominations importées. Construire, modifier, comparer et exporter des variantes à configurations manuelles. Comparer d’abord énergie et stock, puis coût complet via C09 et optimisation via C11. | Après renomination, geler le passé, comparer le plan initial et deux variantes, puis les rejouer en transitoire. Disponibilité sans solveur mixte. Un coût non fourni est indisponible. L’initialisation par état estimé relève de D08. |
| **C11** · Optimisation multi-périodes (R11) | C10, C08, C09 | 4 | optimisation | Coupler inventaire, indisponibilités, rampes et coûts intertemporels. Comparer à un plan de référence construit par une règle déterministe avec le même horizon et le même budget de recherche. | Rejouer chaque plan retenu sur le modèle détaillé. Afficher coût, marges et statut. Aucune revendication d’optimalité globale sans borne valide. |
| **C12** · Recette de planification (R08, R11) | B14, C05, C11 | 2 | recette | Assembler un cas de transport actif sur 582, un cas de mélange documenté, un cas de dimensionnement et la campagne de grande taille. Comparer [ordonnancement automatique et répartitions fixes](#calcul-multicœur-et-vectorisation) à budget égal. | Sur les cas publiés, aucune violation silencieuse et aucun gain par vidange du stock. Rapporter débit, délai, mémoire et résultats distincts des nominations, de l’échelle et du plan. F2 sur état fourni, puis F3 avec D08 pour le plan alimenté par l’état estimé. |

### D. Exploitation sur archives

Reconstituer, anticiper et diagnostiquer en environnement isolé. Aucune commande terrain n’entre dans cette étape.

| Lot et mission | Prérequis | Cycles | Zone | Réalisation | Vérification attendue |
|---|---|---:|---|---|---|
| **D01** · Mesures et horloge de rejeu (R12) | A05, A08 | 2 | mesures | Définir un contrat horodaté indiquant unité, incertitude et qualité. Chercher des séries publiques de mesures ou simulations. Construire une horloge de rejeu et un générateur reproductible avec vérité cachée si la série manque. | Un rejeu déterministe traite retards, doublons, trous et changements d’heure. Les corrections tardives sont tracées. Aucun accès à une installation n’est nécessaire. |
| **D02** · Estimation d’état hors ligne (R12) | D01, B05 | 4 | estimation | Établir l’observabilité puis comparer estimation pondérée robuste et fenêtre temporelle. Séparer calibration lente et estimation courante. Utiliser capteurs cachés, biais et pertes simulées. | Comparer au maintien du dernier état sur un jeu gelé. Publier erreurs et incertitudes sur capteurs cachés, temps de calcul et zones non observables. Une estimation incertaine est étiquetée. |
| **D03** · Prévision de consommation (R12) | D01, A02 | 3 | prévision | Prévoir par point et zone à partir de calendriers, historique et météo lorsque disponible. Comparer à persistance, même heure et semaine précédente. | Validation chronologique glissante sans information future. Rapporter biais, erreur absolue et couverture des intervalles sur pointes et jours atypiques. Garder la meilleure référence simple si nécessaire. |
| **D04** · Simulation cyclique et anticipation (R12, R13) | D02, D03, B11 | 4 | cycle | Reconstruire l’état puis simuler plusieurs horizons et variantes. Publier fraîcheur, confiance et première limite. Définir rattrapage et dégradation contrôlée. | Sur rejeu accéléré, respecter le budget de cycle convenu et identifier toutes les fenêtres périmées. Après une panne, retrouver un état cohérent sans écraser un plan approuvé. |
| **D05** · Alarmes et incidents simulés (R14) | D04, B04 | 4 | incidents | Élaborer sur banc isolé un corpus de situations normales, dérives, indisponibilités et événements de perte de gaz étiquetés. Évaluer séparément détection et localisation sur des scénarios simulés écartés du calage. | Mesurer taux de faux positifs, événements manqués, délai et incertitude de localisation par régime. Limiter le verdict au banc simulé, sans extrapolation au terrain. |
| **D06** · Droits, traçabilité et exploitation (R15) | B11 | 3 | stockage | Séparer rôles de lecture, modification, validation et administration. Prévoir journal d’audit, migrations, rétention, sauvegarde, restauration et supervision des versions. | Un utilisateur non habilité ne modifie ni ne valide une étude. Restaurer une base isolée et vérifier empreintes et journaux. Mesurer délai de retour et perte de données. |
| **D07** · Connecteurs d’exploitation (R13, R15) | D01, D06 | 3 | connecteurs | Implémenter des adaptateurs en lecture seule vers historique, base de données et flux SCADA simulé. Configurer correspondance des points, unités, droits et fraîcheur. Tester la publication de résultats vers un collecteur simulé. | Le même flux en fichier et via adaptateur produit les mêmes mesures normalisées. Une déconnexion et un mauvais référentiel sont visibles. Aucun chemin d’écriture vers les ouvrages. |
| **D08** · Planification depuis l’état estimé (R13) | C10, D04, D07 | 2 | planning,interface | Initialiser les variantes du jour et du lendemain à partir du dernier état exploitable. Lier prévision et nomination à leur version et soumettre le plan au circuit de décision. | Depuis des données disponibles à l’instant de décision, produire un plan, modifier une nomination et retrouver le plan antérieur par ses versions. Refuser un état périmé. Tester le remplacement des prévisions importées par celles de D03. |
| **D09** · Continuité de service (R15) | D04, D06, D07 | 4 | cycle | Tester exécution longue, files saturées, reprise, redondance et mise à jour à chaud du réseau et des correspondances sur une plateforme séparée. Définir indicateurs de service et procédures de retour arrière. | Rapport de charge, reprise et perte de données au regard des objectifs de laboratoire fixés avant essai. Une période non calculée reste visible au redémarrage. |
| **D10** · Recette sur séries publiques et simulées (R14, R15) | B14, D05, D08, D09 | 2 | recette,interface | Assembler les chroniques publiques utilisables, puis compléter par des signaux à états et événements connus avant essai. Exécuter un rejeu hors ligne, archiver les écarts et les périodes sans estimation. | Aucune archive propriétaire requise. Rapporter séparément les résultats sur données mesurées et sur simulations. F3 porte sur les entrées, la reconstruction et le rejeu hors ligne. |

### E. Modules spécialisés

Activer les lots selon le périmètre utilisateur retenu. Leur acceptation est individuelle. La formation peut avancer avant les fonctions en ligne.

| Lot et mission | Prérequis | Cycles | Zone | Réalisation | Vérification attendue |
|---|---|---:|---|---|---|
| **E01** · Formation sur scénarios (R16) | B14, D01 | 3 | formation | Créer une session isolée avec rôles instructeur et stagiaire, horloge accélérée, pauses, actions simulées, état initial et débriefing. | Rejouer les décisions d’une séance depuis l’archive et vérifier l’absence de toute connexion de commande. Une même séquence produit la même évaluation. |
| **E02** · Suivi des racleurs (R17) | B05, B08 | 3 | ouvrages | Définir les hypothèses de suivi de position et de temps de parcours, les observations disponibles et les limites en cas de bifurcation ou d’inversion. | Comparer le temps connu à vitesse imposée, puis toute série publique compatible. Signaler les bifurcations indécidables. Sans mesure indépendante, limiter le verdict à la cinématique prescrite. |
| **E03** · Gaz spéciaux H₂ et CO₂ (R18) | C01, C03, B06 | 5 | gaz | Qualifier séparément H₂ riche, équipements compatibles et CO₂ monophasique avec équations et cartes adaptées. Détecter domaine invalide, proximité critique et changement de phase. | Comparer à des références indépendantes par fluide et par domaine. Refuser explicitement les états non qualifiés. Un domaine multiphasique exige une conception scientifique distincte. |
| **E04** · Énergie à des fins de comptage (R19) | C04, D02, D06 | 4 | comptage | Reconstruire qualité, volumes corrigés et énergie par intervalle. Archiver provenance des séries, substitutions, version des méthodes et incertitudes. | Retrouver un décompte construit à énergie connue et tracer les intervalles non mesurés. Vérifier sur série publique si les bases concordent. Toute habilitation de facturation reste hors programme. |
| **E05** · Distribution et dimensionnement (R20) | C08, B08 | 3 | ouvrages | Qualifier basses pressions, réseaux ramifiés et maillés, régulations en cascade et scénarios de croissance de la demande. Intégrer le choix de diamètres et les profils de pression. | Chercher des pressions mesurées en distribution. À défaut, vérifier le partage symétrique et la colonne au repos. Contrôler chaque changement d’unité. L’absence de mesures limite la portée du résultat. |
| **E06** · Accidents hors domaine actuel (R21) | B05, D05 | 5 | incidents | Étudier séparément la validité du modèle pour les transitoires rapides et les scénarios d’accident. Définir les limites scientifiques avant tout développement de modèle spécialisé. | Revue d’expert et référence expérimentale indépendante obligatoires pour qualifier un domaine supplémentaire. Faute de preuve, conserver un refus explicite dans le logiciel et une lacune dans la matrice. |
| **E07** · Déploiement multi-utilisateur (R22) | B11, D06 | 3 | livraison | Distribuer l’édition locale et l’édition serveur, tester installation et migration sur les plateformes cibles, documenter extensions API, droits, support et maintenance. | Installation vierge et mise à niveau sur chaque cible retenue, restauration de dossiers historiques, modifications concurrentes détectées et exercice de retour à la version précédente. |
| **E08** · Eau libre et hydrates (R23) | C01, C03 | 4 | équilibre | Ajouter un diagnostic indépendant des zones susceptibles de présenter eau libre ou hydrates, avec composition, teneur en eau et domaine thermodynamique documentés. | Comparer les frontières de phase à des mesures ou références indépendantes. Rendre un état indéterminé lorsque l’humidité ou la validité du modèle manque. Distinguer ce diagnostic d’une simulation d’écoulement multiphasique. |

## 6. Banc de preuve et données

Les observations du 16 décembre servent à détecter une régression ou à ouvrir une enquête. Ne pas les transformer en seuils métier. Conserver par campagne la version du jeu de données, l’empreinte, la licence, la date d’extraction, le script de conversion et la séparation entre observations, conditions imposées et résultats attendus.

| Jeu ou test | Reproduction et utilisation | Limite de la preuve |
|---|---|---|
| [ODRÉ distribution](https://odre.opendatasoft.com/explore/dataset/conso-jour-nat-eldgrd-grt/) et [centrales](https://odre.opendatasoft.com/explore/dataset/conso-horaire-cccg-nat/) | Exports du 16/12/2026, Licence Ouverte 2.0. Distribution hors Teréga pour les 14 janvier et 16 août 2025, centrales pour le 14 mars 2025. Producteurs et filtres dans le [manifeste](../testing/corpus/synthetic/odre/manifest.json). Rebaser séparément les 24 colonnes à partir de 06 h et 00 h. Diviser par la moyenne du jour, multiplier par 12 kg/s. | Formes de demande. Ne fournissent ni pressions locales ni topologie. Le passage de l’énergie au profil normalisé est une hypothèse d’essai. |
| Conduite fictive de la revue | 20 km, diamètre 0,4 m, rugosité 10 µm, amont 50 bar absolus, gaz idéal R = 518 J/(kg K), température 288,15 K, Nikuradse, sans convection. Départ stationnaire. Euler, maille de 1 km et pas maximal de 60 s. | Sur les paliers du 14 mars, maximum aval de 50,07246 bar à 7 260 s, écart à la série horaire de 72,46 mbar. Avec transitions linéaires sur 10 min, maximum voisin de 50,01088 bar. Ce résultat valide le traitement de la sortie et teste la sensibilité aux hypothèses. |
| [GasLib](https://gaslib.zib.de/data.html) et [schéma](https://gaslib.zib.de/schema/Gas.xsd) | 11 et 40 pour les points connus. 39 pour les modes et les bornes. 135 pour la performance, 582 pour les nominations et 4 197 pour la mémoire. [Script du corpus](../../scripts/fetch_test_corpus.sh). | Les dix imports de 39 partagent un seul réseau. Les deux variantes diagnostiques ne fixent pas la convention. Une nomination n’est pas nécessairement faisable. Respecter les crédits de chaque source. |
| [TRR154](https://www.trr154.fau.de/transient-data/), [morgen](https://zenodo.org/records/7157808), [GasTranSim](https://github.com/kaarthiksundar/GasTranSim.jl) | Lire état initial et profils, aligner frottement, température, composition, unités, interpolation et prise en compte des ouvrages, puis comparer les trajectoires. | Un état initial n’est pas une chronique de référence. Une seconde discrétisation mesure un accord numérique sous hypothèses communes. |
| [NIST GERG-2008](https://pages.nist.gov/AGA8/), [mesures de Lozano-Martín et al.](https://uvadoc.uva.es/bitstream/handle/10324/43161/manuscript%20IJH%20VF.pdf?sequence=1), [équations H₂](https://www.nist.gov/publications/new-equations-state-binary-hydrogen-mixtures-containing-methane-nitrogen-carbon) | Comparer la grille historique et neuf points indépendants à 300 K proches de 0,5, 5 et 9 MPa. Utiliser les fractions molaires exactes du tableau 1 et les tableaux 5 à 7. | Sur ces neuf points, l’accord du Rust et du C++ à moins de 10⁻⁶ m/s coexiste avec un écart maximal à la mesure de 0,176 %. Étudier l’incertitude par propriété et par domaine. |
| [ENTSOG](https://transparency.entsog.eu/) et [National Gas](https://data.nationalgas.com/find-gas-data) | Constituer des profils de nominations, de flux et de stock agrégé sous réserve des conditions d’accès. Séparer jeux de prévision, calibration et test. | Les agrégats publics ne permettent pas une reconstruction complète de pressions, positions d’organes ou mesures synchronisées. |

### Recette reproductible d’A02

Effectuer les calculs à pas imposé, à partir de l’état stationnaire au premier débit. Pour chaque série, conserver le même calendrier de sorties de 1 h à 24 h dans les deux modes. À chaque heure, maintenir le débit jusqu’à la consigne suivante. Pour la variante lissée, relier les deux plateaux sur cinq minutes de part et d’autre du changement d’heure. Vérifier l’intégrale sur la journée.

- Jeu de base sous Euler implicite, cinq couples (pas maximal en s, maille maximale en m) de (120, 1 000), (60, 1 000), (30, 1 000), (60, 500) et (60, 250).
- Hiver, les cinq couples. Été, seulement (60, 1 000). Centrales, les cinq couples puis (15, 1 000) et (7,5 s, 1 000 m).
- Sur les centrales et à 1 000 m, ajouter TR-BDF2 sur paliers et Euler lissé, chacun avec les trois pas de 60 s, 15 s et 7,5 s. On obtient 19 simulations complètes.
- Répéter en sortie réduite chacune des cinq configurations à 60 s et 1 000 m. Comparer les états aux heures communes, le nombre de pas et l’estampille. Après A07, comparer aussi les indicateurs calculés avant filtrage.

Pour 39, créditer le Zuse Institute Berlin, licence CC BY 3.0 et F. Hennings, *Modeling and solving real-world transient gas network transport problems using mathematical programming*, thèse, TU Berlin, 2023. Pour les choix scientifiques, voir aussi les travaux sur le [transport des mélanges](https://arxiv.org/abs/2404.04451), la [mémoire thermique](https://doi.org/10.1016/j.apm.2009.07.017) et l’[optimisation du pilotage](https://arxiv.org/abs/2205.11369).

### Reproduire les deux échecs adaptatifs

Depuis la racine du dépôt, sur un environnement Docker préparé, exécuter séparément ces deux commandes. À la révision initiale, elles échouent délibérément. Une fois les tests réactivés, les lancer sans le filtre des tests ignorés et vérifier que le test concerné a effectivement tourné.

```bash
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core --test transient_mode_hysteresis -- --ignored --nocapture
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core --test transient_station -- --ignored --nocapture
```

B02 part de l’erreur locale normalisée 1,086 au pas minimal de 4,408 s à 3 600 s. B03 part d’une trajectoire achevée avec 50 rejets pour un objectif de 4. Figer les contrôles à pas imposé comme témoins. Le calcul à pas imposé n’estime pas l’erreur locale. Conserver la distinction dans l’interface et le rapport.

## 7. Recette sur données publiques et cas prédictibles

**Aucun accès privé à SIMONE n’est requis pour ces essais.** Le [registre des comparaisons](../science/validation/benchmarks/reperes-publics.md) distingue les documents du fournisseur, les résultats publics, les mesures physiques et les cas construits. Distinguer une analyse rétrospective d’une prédiction définie avant lecture de la cible. Un essai public ne remplace pas une validation métier ou un chronométrage commun.

### F0. Recherche obligatoire au début de chaque lot

1. **Définir l’observable.** L’agent indique l’objet, la grandeur, l’unité, le domaine, la résolution et le type de preuve recherché. Exemple pour B05, pression intérieure en Pa absolus et débit massique aux deux extrémités, avec horodatage et conditions aux limites connus.
2. **Chercher et récupérer.** Commencer par le corpus existant puis les pistes du registre ci-dessous. Consulter les publications et leurs suppléments, dépôts d’universités, ThermoML, GasLib, TRR154, Zenodo et portails de données ouverts. Pour chaque piste utile, journaliser identifiant stable, auteur, date, licence, URL du fichier, version, empreinte SHA-256, conditions de réutilisation et méthode d’extraction. Conserver les liens et un récupérateur reproductible si la redistribution est incertaine. Ne jamais versionner les originaux GasLib sous back/dat.
3. **Vérifier le contenu.** Ouvrir le fichier, identifier les variables, le fluide, la phase, les points effectivement observés, les inconnues, les dates, les unités, les lacunes et les incertitudes. Vérifier les références de pression, la base volumique, le sens et l’intégrale des flux. Noter le motif de rejet si le fichier contient les seules entrées, une propriété différente ou des hypothèses incompatibles. Un téléchargement impossible reste une piste sans preuve.
4. **Construire le repli dans le même lot.** Ne pas attendre un jeu hypothétique. Commencer par une solution fermée, une conservation, une symétrie ou une énumération exhaustive. Pour la dynamique, construire un cas exact simplifié ou comparer une discrétisation indépendante en documentant ses équations. Si une solution fabriquée exige un terme source que le moteur ne sait pas imposer, limiter l’essai au composant compatible. Ne pas ajouter de terme fictif au moteur de production pour réussir le test.
5. **Figer les attentes.** Avant exécution, séparer génération des entrées, calcul indépendant des valeurs attendues et lecture des sorties. Consigner graine si nécessaire, tables de référence, domaine, tolérances justifiées, calcul des métriques et empreintes. Un autre agent contrôle les unités et le calcul des attendus. Pour les prévisions, séparer chronologiquement apprentissage et test. Pour des trajectoires simulées, séparer par scénario entier. Interdire toute fuite des sorties cibles dans les entrées.
6. **Exécuter et contester.** Comparer uniquement les observables non imposées. Vérifier la dernière date, la couverture et le nombre de cas effectivement traités. Injecter au moins une erreur contrôlée dans une copie, par exemple un décalage d’une heure ou une unité incohérente. Le comparateur doit la détecter. Ne pas actualiser les attendus d’après le résultat du moteur. Une modification ultérieure des seuils exige justification et nouvelle version du protocole.

**Organisation.** A02 tient l’inventaire et les recettes d’acquisition. A05 définit le format des preuves, le comparateur et les contre-exemples. Chaque lot produit ses propres cas dans son périmètre. B05 vérifie l’indépendance des références numériques, C01 les mesures de propriétés, D01 les séries et horloges. Le principal valide les choix scientifiques, consolide le registre et contrôle les preuves lors de chaque revue. Les jeux légers et déterministes entrent dans la CI rapide. Les campagnes coûteuses sont rejouées séparément sur versions figées. Une indisponibilité réseau en CI n’est jamais une réussite scientifique.

### Preuves admissibles et portée du verdict

| Nature de la référence | Utilisation | Ce qui reste à prouver |
|---|---|---|
| Mesure expérimentale publique | Écart physique avec incertitude sur le domaine mesuré. Comparer les erreurs relatives et absolues sans diviser par un débit proche de zéro. | Généralisation à un autre gaz, une autre installation ou un autre régime. |
| Solution analytique, énumération ou cas construit | Vérification du modèle simplifié, des calculs et des limites, avec résultat connu avant exécution. | Représentativité physique du scénario. |
| Code indépendant | Comparaison numérique sur équations et conditions alignées. Vérifier aussi les différences de discrétisation et de fermeture. | L’accord entre deux codes d’une même formulation ne valide pas cette formulation sur le terrain. |
| Entrées publiques seules | Tests de charge et de sensibilité, avec réseau et échelle explicitement déclarés. | Une consommation horaire imposée ne donne aucune pression de référence. |
| Ancienne sortie GazFlow | Non-régression, intégrité des exports et reproductibilité, avec version et empreinte. | Toute validation indépendante de la valeur. |

**Verdicts séparés.** Pour chaque scénario, consigner le résultat technique, la nature de la preuve, le domaine couvert et la validation physique. « Réussi sur cas construit » et « non évalué sur mesures » peuvent coexister. Un essai omis, vide, incompatible ou hors domaine ne vaut pas réussite. Lorsqu’une vérité physique manque, publier la limitation, tester les invariants et les refus attendus et poursuivre les fonctionnalités indépendantes. Ne jamais extrapoler à une équivalence numérique avec SIMONE, à une qualification de facturation ou à la conduite d’une installation.

### Jalon de sortie par palier

- **F1, études hors ligne.** Comparer les pressions et débits non imposés, les instants de manœuvre, les marges et les stocks. Exiger les cas analytiques, les contrôles d’import et de restitution, et au moins un contrôle transitoire indépendant sur son périmètre. Un réseau réduit n’atteste pas la qualification des stations.
- **F2, planification.** Rejouer les candidats, vérifier la conservation et le stock final puis retrouver un optimum connu sur petit cas. Mesurer la mémoire et le temps sur les grands réseaux en publiant les hypothèses. Signaler les cas où aucun point admissible n’a été trouvé.
- **F3, fonctionnement simulé.** Utiliser exclusivement des séries ouvertes ou des scénarios synthétiques horodatés. Masquer des mesures, conserver la vérité générée séparément et reproduire les retards, lacunes et redémarrages sur horloge de test. Aucune connexion à une installation.
- **F4, extensions.** Qualifier par fluide, propriété et domaine. Un test de refus ou d’interpolation permet de vérifier un logiciel lorsque la propriété physique manque. Il ne valide pas le phénomène.

### Nouvelles sources vérifiées et contrôles du 16 décembre 2026

**Densité CH₄/H₂.** Le [fichier ThermoML de Hernández-Gómez et al.](https://trc.nist.gov/ThermoML/10.1021/acs.jced.7b01125.html) fournit 391 mesures de masse volumique de gaz. [JSON source](https://trc.nist.gov/ThermoML/10.1021/acs.jced.7b01125.json), SHA-256 `bd3a4ac3085a293c575a22ea6f7d873d2642448e762bb489bb3ed65304481cd6`. La fraction molaire du fichier est celle du méthane, à convertir en fraction H₂ par complément. Pression en kPa à multiplier par 1 000, température en K, masse volumique en kg/m³. Les points vont de 240,067 à 349,952 K et de 0,999 à 19,940 MPa. Sur bf4d662, les 391 calculs GERG-2008 ont abouti. Écarts absolus relatifs aux mesures, quantile au rang supérieur pour le p95.

| Fraction molaire H₂ | Points | Médiane | p95 | Maximum |
|---|---:|---:|---:|---:|
| 5,009 % | 138 | 0,0207 % | 0,1285 % | 0,1417 % |
| 9,997 % | 136 | 0,0375 % | 0,1636 % | 0,2221 % |
| 50,032 % | 117 | 0,0288 % | 0,0838 % | 0,1088 % |
| Ensemble | 391 | 0,0290 % | 0,1285 % | 0,2221 % |

Le pire écart survient au point 139, à 240,072 K et 19,589 MPa. GazFlow renvoie 199,4960 kg/m³ pour 199,054 kg/m³ mesurés. Sur 62 points (26, 36 et 0 par mélange dans l’ordre du tableau), l’écart en valeur absolue dépasse l’incertitude élargie de la mesure de masse volumique indiquée dans ThermoML à 95 %. Ces points sont tous au-dessus de 12 MPa. Ce diagnostic ne tient pas compte de l’incertitude du modèle. Sur les 391 états, le [code C++ GERG du NIST](https://github.com/usnistgov/AGA8/tree/3bdb9ab8ff317c618b0b59d1b704c2c86ddc5fce/AGA8CODE/C) reproduit les 62 mêmes dépassements. L’écart maximal à la sortie GazFlow arrondie à dix décimales est inférieur à 5 × 10⁻¹¹ kg/m³. Ces résultats ne montrent aucune divergence significative des deux implémentations sur cette grille. En C01, vérifier les incertitudes des entrées et comparer les équations de mélange sur un jeu distinct avant tout changement de modèle. Les écarts descriptifs ne sont pas des tolérances d’acceptation. Ces 391 points ont été examinés et ne constituent plus un échantillon aveugle.

**Hydrates.** La [notice ThermoML de Böttger et al.](https://trc.nist.gov/ThermoML/10.1016/j.fluid.2015.03.041.html) mentionne l’équilibre triphasé. Le JSON vérifié contient 14 points de molalité du méthane dissous, aucune série d’équilibre triphasé. Ne pas s’en servir comme vérité pour E08. Rechercher une série explicitement identifiée dans la [base des hydrates du NIST](https://www.nist.gov/mml/acmd/trc/clathrate-hydrate-database). En attendant, exécuter R23 sur les limites du diagnostic.

**Chroniques simulées.** [H₂-SimNet V2](https://zenodo.org/records/17871393) annonce des séries Simscape étiquetées en CSV et Parquet, licence CC BY 4.0, archive de 509,2 Mo. L’archive fournie manuellement correspond au MD5 publié. Le [lecteur D01](../science/validation/series/h2-simnet/README.md) et le [verdict D02](../science/validation/series/h2-simnet-d02/results.md) portent sur le scénario nominal `down`. La simulation ne livre pas de température active ni l’intégralité des commandes. Le diagnostic d’incident demande un corpus distinct.

**Pression de sortie prédéterminée.** Quatre cas de maintien de 600 s sur la conduite fictive de la section 6. Avec la même hypothèse de gaz parfait horizontal sans convection, calculer avant lancement la pression aval par `p₂ = √(p₁² − λ(L/D) RT q |q| / A²)`, avec `A = πD²/4` et `λ = [2 log₁₀(3,7D/k)]⁻²`. Comparer la pression aval non imposée et le débit à l’entrée. Pour 0, 6, 12 et 18 kg/s, les valeurs attendues sont 5 000 000,000 Pa, 4 984 062,918 Pa, 4 935 942,938 Pa et 4 854 683,156 Pa. Les quatre essais passent sur bf4d662, dix pas acceptés chacun, seuils fixés avant essai à 0,01 Pa et 10⁻⁶ kg/s. Ce maintien vérifie l’équilibre et son intégration numérique, sans qualifier une manœuvre rapide.

**Reproduction.** Le dossier d’accompagnement GazFlow-banc-public.zip fournit les extractions, les paramètres, les calculs et les résultats. Voir les sections 5 et 6 de son README. L’empreinte SHA-256 du fichier des attendus généré avant l’essai de conduite est `4f65ffd929b05bdf2b4c4ae95817fbc88a5b80681e11efe9b37bf09f43c40f6c`. Les cinq autres cibles fournies (stockage, mélange, refroidissement, franchissement et coût optimal) sont des références préparées pour les prochaines missions. Elles n’ont pas encore été comparées à GazFlow.

### Registre des 23 usages

Une piste désigne un point de départ à contrôler. Les cas de repli sont des prescriptions de tests, y compris pour les modules futurs. Seuls les contrôles expressément rapportés comme exécutés ci-dessus ou en section 6 ont été mesurés dans cette campagne. Dupliquer la ligne pour chaque scénario, unité et grandeur. Un lot peut contribuer à plusieurs usages.

| ID, jalon et usage | Lots et piste publique à contrôler | Cas de repli à résultat prévisible | Ce que l’on vérifie |
|---|---|---|---|
| **R01** · F1 · Import et édition | A04 B01 B08 · [GasLib-39](https://gaslib.zib.de/data.html). Topologie, dix nominations, six bornes ambiguës. Aucune trajectoire déduite des entrées. | Créer trois nœuds, deux conduites, une station et une révision. Échanger les unités puis revenir au SI. Deux bornes volontairement ambiguës doivent être signalées. | Objets, attributs, unités, coordonnées, motifs de rejet. L’ambiguïté interdit de revendiquer la prise en charge complète du 39. |
| **R02** · F1 · Rejeu et provenance | A01 A06 A07 A08 A10 B12 · [GasLib](https://gaslib.zib.de/data.html). 11 et 40, commandes d’étude documentées. Dans la démo, distinguer la nomination et les commandes ajoutées. | Réimporter à froid le même dossier puis altérer une seule entrée. Identité des valeurs dans le premier cas et rejet d’empreinte dans le second. Comparer les chemins API et CLI si elle existe. | Identifiants stables, statuts, écart maximal, interruption, intégrité. Ce test contrôle la reproductibilité. |
| **R03** · F1 · Hydraulique et manœuvres | A02 A03 A05 B02 B03 B04 B05 B09 B10 · [TRR154](https://github.com/TRR154/InstationaryGasNetworks). États et sollicitations sur 11 et 40. Compléter avec Cha09 et un calcul indépendant, à modèles communs. | Quatre régimes constants calculés par la loi en pression au carré. Pour la détection seule, le signal 10, 10, 12, 14, 16, 16 à la minute atteint 13 à 150 s par interpolation linéaire. Ajouter onde analytique linéarisée et trois raffinements pour la dynamique. | Erreur en Pa et kg/s, temps d’arrivée, décisions de seuil et stock. Un régime constant ne qualifie pas les changements de mode. |
| **R04** · F1 · Compression et régulation | B06 · [GasLib](https://gaslib.zib.de/data.html). Courbes, modes et enveloppes des fichiers .cs. Vérifier les conditions de référence et les axes. | Courbe affine à deux points, milieu exact, saturation et hors-domaine. Un débit entrant de 12 kg/s avec 0,2 kg/s de combustible donne 11,8 kg/s livré sans autre prélèvement ni accumulation. | Débit livré, travail, limites et modes. L’identité de bilan ne qualifie pas une machine industrielle. |
| **R05** · F1 · Réservoir et temps de tenue | B07 B13 B14 · [Réservoirs](https://data.mendeley.com/datasets/7vny6sh8j2/1). Mesures publiées de pression et température dans deux réservoirs d’air ou d’hélium. Vérifier la compatibilité des hypothèses avant usage. | Stock initial 18 000 kg, entrée 2 kg/s, sortie 5 kg/s, seuil 7 200 kg. Premier passage à 3 600 s. Tester également une alimentation égale au retrait. | Temps de tenue, variation de masse et saturation. Le bilan ne valide pas la loi pression-stock. |
| **R06** · F1 · Comparaison et rapports | A02 A03 A09 B10 B11 B13 B14 · [ODRÉ distribution](https://odre.opendatasoft.com/explore/dataset/conso-jour-nat-eldgrd-grt/) et [centrales](https://odre.opendatasoft.com/explore/dataset/conso-horaire-cccg-nat/). Profils publics, sans pression mesurée. Comparer deux variantes à calendrier fixé. | Injecter des états acceptés à 100, 105, 105 Pa aux secondes 2, 3, 4 et un rejet à 120 Pa. Attendre 105 Pa à 3 s. Résidus +2, −3, +1 kg, somme signée 0 et somme absolue 6 kg. Reprendre à 3 s sans doublon. | Extrema, couverture, bilans et rapport identiques entre API, flux final et export. Aucune interprétation de terrain. |
| **R07** · F2 · Thermodynamique, thermique et mélange | C01 C02 C03 C04 · [Densité](https://trc.nist.gov/ThermoML/10.1021/acs.jced.7b01125.html). 391 densités CH₄/H₂ issues de ThermoML et neuf célérités publiées. Pour le transport, rechercher aussi des séries de composition datées. | Dans un mélange idéal sans réaction, 8 mol/s de CH₄ et 2 mol/s de H₂ donnent 20 % molaire de H₂. Relaxation à capacité constante de 310 à 290 K, constante 1 200 s, valeur 297,357589 K après 1 200 s. | Biais, distribution des erreurs, incertitudes, bilans par constituant, énergie et déphasage du front. Séparer chaque propriété. |
| **R08** · F2 · Montée en charge | C02 C05 C12 · [GasLib](https://gaslib.zib.de/data.html). 582 et 4 197 avec hypothèses, comptage des pas et mémoire. Un scénario peut être infaisable. | [Répliquer N fois](../science/validation/transient/replication/README.md) un motif hydraulique indépendant avec sa propre référence de pression. Le stock global est multiplié par N et chaque pression reste identique. Faire croître N puis l’horizon. | Mémoire, couverture à 24 h, temps et résidus. Cette similitude ne prouve pas la faisabilité du grand cas publié. |
| **R09** · F2 · Configuration et coût stationnaire | C06 C07 C09 · [GasLib](https://gaslib.zib.de/data.html). Nominations et configurations admissibles. Rechercher une solution publiée de même formulation et vérifier le combustible. | Énumérer hors solveur toutes les configurations d’un petit cas. Deux machines alternatives couvrent la même demande pour 12 et 15 unités. L’optimum vaut 12 et passe à 15 si la première est indisponible. | Coût et faisabilité rejouée. Une référence exhaustive sur un petit cas ne fournit pas une borne sur 582. |
| **R10** · F2 · Capacité et indisponibilité | C08 · [GasLib](https://gaslib.zib.de/data.html). Extraire topologies et bornes, identifier les hypothèses ajoutées. | Réseau capacitaire à deux chemins indépendants de 3 et 5 kg/s sous pression non limitante. Valeur 8 puis 5 ou 3 selon la coupure. Rejouer séparément avec hydraulique complète. | Capacité, goulot et demande non servie. La capacité de graphe devient une borne supérieure dès que la pression contraint. |
| **R11** · F2 · Plan journalier et renomination | C10 C11 C12 · [ODRÉ distribution](https://odre.opendatasoft.com/explore/dataset/conso-jour-nat-eldgrd-grt/) et [centrales](https://odre.opendatasoft.com/explore/dataset/conso-horaire-cccg-nat/). Former des scénarios de demande à partir des profils de distribution et de centrales. Les prix de l’essai sont des hypothèses. | Trois créneaux, achat entier de 0 à 3, demandes 1, 2, 1, prix 1, 4, 2, stock de 0 à 2, début et fin à 0. Sur 64 possibilités, 6 admissibles. Optimum unique 3, 0, 1 de coût 5. | Optimum, service, état terminal et respect du passé. Valider ensuite le plan sur le réseau, indépendamment de cette énumération. |
| **R12** · F3 · Observation et prévision | D01 D02 D03 D04 · [H2-SimNet](https://zenodo.org/records/17871393). Séries simulées et étiquetées. Utiliser séparément ODRÉ pour la prévision de demande. [Archive contrôlée](../science/validation/series/h2-simnet/evidence.json), scénario `down` uniquement pour D01. [Transfert de `center` vers `up`](../science/validation/series/h2-simnet-transfert/README.md) pour D02. | Produire des états hydrauliques analytiques et un profil périodique de 24 h sur plusieurs jours. Masquer un capteur, ajouter un biais daté et conserver une variante non observable. La persistance à 24 h est exacte sur la série périodique sans bruit. | Erreur sur valeurs masquées, incertitude, fraîcheur et prédiction chronologique. Ne pas utiliser les valeurs cibles comme entrées. |
| **R13** · F3 · Plan depuis l’état estimé | D04 D07 D08 · [TRR154](https://github.com/TRR154/InstationaryGasNetworks). État initial et frontières, à enrichir par un calcul indépendant ou un état analytique. | Archiver deux versions de prévision, rendre la seconde postérieure à la décision et la modifier. Le premier plan doit rester inchangé. Avec une limite d’âge fixée à 60 s, une mesure de 61 s est périmée. | Âge, versions et invariance du passé. Tester l’initialisation par estimation séparément de l’état fourni. |
| **R14** · F3 · Alarmes sur banc isolé | D05 D10 · [H2-SimNet](https://zenodo.org/records/17871393). Vérifier couverture, scénarios, étiquettes et séparation par simulation. Conserver les fenêtres corrélées dans le même groupe. | Sur un signal artificiel daté, annoter deux périodes anormales et une lacune. Tester le calcul des métriques avec une période correctement retrouvée et une fausse alerte, soit rappel et précision de 0,5 avec appariement un à un. | Précision, rappel, délai et périodes non observables. Les scores simulés ne qualifient pas un dispositif de terrain. |
| **R15** · F3 · Intégration et continuité | D06 D07 D09 D10 · [H2-SimNet](https://zenodo.org/records/17871393). Séries publiques ou simulées passées au lecteur local, sans connexion à une installation. | Émettre 100 événements uniques puis 5 doublons, mélanger l’ordre et rejouer après coupure à l’événement 40. Attendre 100 identifiants uniques et un journal de reprise. | Pertes, doublons, durée de reprise et erreurs de droits. Vérifier les refus par rôle. |
| **R16** · F4 · Formation | E01 · [GasLib](https://gaslib.zib.de/data.html). Exercices sur réseau 11 et données de scénario publiées ou générées. | Horloge virtuelle, pause, reprise et deux actions datées. Comparer à la liste figée des actions, des états attendus et du score. | Ordre, dates et score reproductibles. Ne pas déduire une compétence d’exploitation du test logiciel. |
| **R17** · F4 · Suivi des racleurs | E02 · [GasLib](https://gaslib.zib.de/data.html). Topologie pour parcours de test. Chercher des chroniques expérimentales de position et de temps de passage publiées. | Trajet de 12 km à vitesse prescrite de 2 m/s sans glissement, arrivée à 6 000 s. En bifurcation sans choix observable, signaler une ambiguïté. | Erreur de position et de date. L’essai approche seulement la cinématique prescrite. |
| **R18** · F4 · H₂ et CO₂ | E03 · [NIST fluides](https://webbook.nist.gov/chemistry/fluid/). Chercher densité, capacité calorifique et célérité par phase et par fluide. Séparer propriétés tabulées et mesures ThermoML. | Tester la limite gaz parfait p = ρRT à propriétés imposées et le refus explicite d’un domaine non couvert. Aucun résultat synthétique ne qualifie le voisinage critique du CO₂. | Écart par propriété et phase, couverture et refus hors domaine. |
| **R19** · F4 · Énergie livrée | E04 · [ODRÉ](https://odre.opendatasoft.com/explore/dataset/conso-jour-nat-eldgrd-grt/). Comparer les sommes horaires et les valeurs journalières publiées, en documentant tout écart. Elles ne constituent pas une mesure de qualité locale. | Sous une même référence normale, 100 m³ par heure pendant 2 h à 11 kWh/m³ donnent 2 200 kWh. Une heure manquante doit être signalée. | Intégrale, couverture et provenance du PCS. Aucune habilitation de comptage. |
| **R20** · F4 · Distribution | E05 · [GasLib](https://gaslib.zib.de/data.html). Rechercher un cas de distribution à pressions documentées et sorties publiées. Les topologies de transport seules ne suffisent pas. | Construire un arbre à deux branches identiques avec pressions terminales égales. Par symétrie chacune reçoit la moitié du débit total. Vérifier aussi une colonne isotherme au repos. | Symétrie, conservation, pression et unités absolues. La similitude de graphe ne qualifie pas les basses pressions réelles. |
| **R21** · F4 · Limites du modèle | E06 · [Réservoirs](https://data.mendeley.com/datasets/7vny6sh8j2/1). Rechercher un essai expérimental décrivant clairement le domaine physique et toutes les conditions. Identifier les régimes incompatibles. | Introduire une donnée déclarée hors du domaine monophasique qualifié. Attendre un refus justifié, sans nouvelle prédiction physique. | Le test qualifie le refus. [Essai sur azote](../science/validation/transient/e06/detente/paroi_reelle/README.md) hors moteur. Sans expérience indépendante, conserver le domaine supplémentaire comme non validé. |
| **R22** · F4 · Déploiement | E07 · [GasLib](https://gaslib.zib.de/data.html). Dossiers de démonstration sur données de réseau publiques, outils d’import et schémas versionnés. | Réimporter deux archives de versions différentes, vérifier la conservation des valeurs et le refus d’une empreinte invalide sur installation de test vierge. | Comptage des dossiers migrés, écarts, restauration et conflits détectés. |
| **R23** · F4 · Eau libre et hydrates | E08 · [Hydrates NIST](https://www.nist.gov/mml/acmd/trc/clathrate-hydrate-database). Chercher des mesures d’équilibre triphasé avec température, pression et composition. Exclure les données de seule solubilité. | Une humidité manquante doit rendre le diagnostic indéterminé. Un tableau d’essai artificiel ne vérifie que l’interpolation, jamais une frontière de phase réelle. | Erreur de température ou pression d’équilibre si la référence est compatible. Sinon publier la lacune physique. |
