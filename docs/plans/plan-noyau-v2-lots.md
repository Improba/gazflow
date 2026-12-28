# Plan noyau v2 — lots de travail

**Lots 61 à 66 réalisés.** Le [plan et les résultats](calculs-61-66.md)
couvrent le démarrage, la reprise à 23 h, le profil du transport, la
sélection des conduites, le parallélisme borné et la validation sur une
bifurcation. Le pilote de stock passe sous une heure sur le témoin 1590.
Les cibles de durée par journée et la validation sur réseau instrumenté
restent ouvertes. Voir la [matrice](../science/validation/README.md#lots-61-à-66).

**Lot 60 réalisé.** Les [résultats](qualification-60.md#résultats)
couvrent le raffinement des parcelles, la restitution du stock sur
GasLib-4197, Newton Auto par défaut sur les étages admissibles et le
démarrage thermique. Les objectifs de durée restent ouverts sur les
journées GasLib-135 et GasLib-4197.

**Calcul et pilotage.** Le [plan des six lots](calcul-pilotage-59.md)
relie les études de pas, le démarrage thermique, Newton Auto, le réglage
du stock, la conduction d'ordre deux et la répartition multisource.

**Calcul et validation du 27 décembre.** La [suite des travaux](calcul-validation-27.md)
sépare les essais de convergence à programme fixe de la restitution du stock
à programme ajusté. Elle couvre aussi le mélange aux nœuds, le contrôle des
bascules C4, le choix de la politique de Newton et le couplage du sol au réseau.

**Calcul et validation du 26 décembre.** Le [plan des six chantiers](calcul-validation-26.md)
suit les correctifs de saut de commande et de réemploi des densités, les journées
GasLib-4197, les expériences Newton, le sol multicouche, le raffinement local et
l'audit des marges. La [matrice](../science/validation/README.md#calcul-et-validation-du-26-décembre-2026)
distingue les preuves obtenues et les limites encore ouvertes.
La [campagne sur deux révisions](../science/validation/transient/c05/relaxation57/README.md)
est terminée. Les 32 journées couvrent 24 h. La qualification de la restitution,
du temps de calcul et des écarts sur les nœuds figés reste ouverte.

**Revue du 26 décembre.** Les tests de [rejeu et de comparaison des journées](../contracts/study-v1/README.md#lecture-des-versions-antérieures) couvrent le couplage historique et l’instant zéro. Le [contrôle de la décision à 6 h](../science/validation/planning/matin55/README.md) exige la reprise complète et distingue un choix confirmé d’un classement indécidable ou d’un programme devenu inadmissible. Les preuves restent limitées aux cas testés.

**Thermique du 22 décembre.** C03 corrige le [biais des contacts successifs](../science/validation/transient/paroi53/README.md).
E06 ajoute l’[échange fini en cuve](../science/validation/transient/e06/cuve/echange53/README.md).
Sur [vingt branches](../science/validation/transient/e06/branches53/README.md),
les 24 passages tardifs écartent la loi testée dans cette configuration.
La rupture en réseau reste hors du domaine validé.

[Contrôles du 22 décembre](essais-reprise.md#preuves-encore-attendues) · Tolérances sur réseau actif, changement de nomination sur le 4197, plan de J+1 à deux pas de temps, basculement du journal, décharge à vingt branches et hydrates de mélange.

[Décisions du 22 décembre](essais-reprise.md#décisions-du-22-décembre) · B07, service après réduction. D03, prévision pendant un retard de mesure. D05, écarts persistants de comptage. E06, exercice de rupture et étude thermique de cuve. Les six lots partiels et les quatre recettes de remplacement restent ouverts.

[Contact de cuve B07](../science/validation/transient/regulation46/README.md) · [Contrôle de la commande complète C05](../science/validation/transient/c05/stabilite46/README.md) · [Traçabilité des minima de pression](../architecture/import-tables.md#transmettre-les-minima-de-pression-revus). Le premier contact est encadré sur deux cas synthétiques avant retour d’onde. Aucun lot supplémentaire n’est qualifié.

[Mesure des temps du transport C05](../science/validation/transient/c05/profil46/README.md) · [D03, prévision sous interruption](../testing/prevoir46.md) · [D05, fenêtres sans bilan](../testing/surveillance46/README.md) · [E06, diffusion radiale](../science/validation/transient/e06/ondes46/README.md). Les six lots partiels et les décisions F1 à F4 restent ouverts.

[Suite des essais publics](essais-reprise.md#mesures-complémentaires) · C05 et C09, parcours ordonné du transport. D03, prévision en cas de pertes. D05, contrôles d’index facultatifs. E06, oscillations mesurées sur deux réseaux d’air. Le domaine de qualification reste inchangé.

[Essais complémentaires du 21 décembre](essais-reprise.md) · Les contrôles de reprise, de prévision, de pression et de transmission ont été étendus. Les six lots partiels et les quatre recettes de remplacement restent ouverts.

[Bilan des six chantiers du 21 décembre](six-chantiers.md) · Les essais de compression, surveillance, manœuvre, grande échelle, hydrates et rupture précisent les limites des recettes F1 à F4. Les six lots partiels restent ouverts.

Lire d'abord [`plan-noyau-v2.md`](plan-noyau-v2.md) (cible scientifique et architecturale,
décisions D1–D12) et [`docs/science/audit-2026-12.md`](../science/audit-2026-12.md) (constats
`A-…`). Ce fichier décrit **quoi faire, dans quel ordre, et comment savoir que c'est fait**.

> **21 décembre 2026, essais publics.** Le [suivi des 23 usages](parite-donnees-publiques.md) couvre la migration F1, le stock sur quatorze jours avec une erreur de prévision, la décision sur réseau actif et les nouvelles confrontations sur archives et mesures. B13, B14, C10, C12, D02 et E08 restent partiels. La passation humaine et les recettes des quatre familles restent ouvertes.

> **21 décembre 2026, transitoire.** [Calcul local et relecture](../quickstart.md#calculer-en-ligne-de-commande), [contrôle des marges avant réduction](../science/model/07-numerics.md#pression-et-stock-en-fin-de-pas), [charge connectée](../science/validation/transient/replication/interconnexion.md) et [quatre rampes sur le 135](../science/validation/transient/b13/pointes/campagne/README.md). La convergence, les dépassements observés et le temps de calcul se lisent séparément.

> **21 décembre 2026, étude de réseau.** [Saisie stationnaire et moteur local](../quickstart.md#calculer-en-ligne-de-commande), contrôle des empreintes, tableau des débits et marges par point, export CSV et distinction entre rejet local et impossibilité prouvée. Les cinq calculs du guide couvrent les codes 0, 3 et 4. Les [contrôles HTTP et CLI](../science/validation/nominations/README.md#lire-les-pressions-et-reproduire-le-calcul) portent sur le même moteur. Les critères scientifiques et les recettes de remplacement restent inchangés.

> **21 décembre 2026, B04 et B13.** Une subdivision après reprise Euler conserve la place nécessaire au retour à TR-BDF2 et doit réellement avancer la fin de l’essai. Le [témoin B04](../science/validation/transient/b04-conditional-events.md#reprise-après-un-saut) se termine avec une tolérance manquée. Le [raffinement de la pointe à 10 %](../science/validation/transient/b13/pointes/raffinement.md) distingue les écarts liés aux pas internes, au calendrier des observations et aux longueurs de maille. B13 reste partiel.

> **E06, vérification numérique.** Le [démarrage de la détente](../science/validation/transient/e06/detente/amorcage/README.md) réduit le défaut du minimum sur un tube sans frottement. Le contrôle des premiers passages écarte les deux variantes. Le refus des ruptures est maintenu.

> **Suivi du 20 décembre, observation, planification et décharge.** La [recette R12](../testing/observation-prevision-r12.md) passe sur les cinq tirages de pression avec la protection optionnelle. [C10](../testing/transport-plan-c10.md) vérifie aussi l’énergie du stock. Le [banc de cuve E06](../science/validation/transient/e06/cuve/README.md) laisse la rupture de conduite hors domaine. Les [écarts par usage](ecarts-simone.md) séparent les témoins des décisions de remplacement.

> **Suivi du 20 décembre, R08 et D02.** Les [48 essais sur motifs indépendants](../science/validation/transient/replication/README.md) passent après correction du bilan. La [reconstruction sur boucles couplées](../testing/estimation-d02-multiloop.md) étend D02. Les six lots partiels et les quatre décisions de remplacement restent ouverts.

> **Suivi du 20 décembre, second banc B13.** La [réutilisation des tableaux](../science/model/02-pipe.md#historique-des-cellules-et-tableaux-de-newton-en-transitoire) abaisse la médiane de 11,5 % sur une deuxième série de vingt paires. Le [triangle face aux tracés de SIMONE](../science/validation/transient/osiadacz_triangle/simone.md) reste une référence V4 partielle. Les six lots partiels et les quatre décisions ouvertes sont inchangés.

> **Suivi du 20 décembre, comparaison publique.** Les [mesures et écarts par lot](plan-implementation-simone.md#comparaisons-publiques-et-temps-de-calcul-20-décembre-2026) maintiennent B13, B14, C10, C12, D02 et E08 partiels. Le coût médian sur 135 nœuds baisse de 18,1 % à trajectoire identique. Les quatre calculs directs sur Yamal satisfont les seuils. La reprise après perte des débitmètres fait l’objet d’un essai synthétique distinct. Les décisions strictes du 4 197 présentent deux incompatibilités locales.

> **Suivi du 20 décembre, conduite isolée.** L’[étude de fermeture](../science/validation/transient/ondes/suivi/commande.md) emploie des volumes finis caractéristiques. Le calcul est accessible sur l’interface et en ligne de commande. Il conserve les seuils R03 sur une conduite initialement au repos et suit un seul front. Les limites de la simulation de réseau restent inchangées. Les [essais sur 4 197 nœuds](../../scripts/r08-4197/sectors.md), la [validation des capteurs](../science/validation/series/h2-simnet-d02/physique/README.md) et l’[audit expérimental](../science/validation/transient/e06/azote/README.md) sont indépendants.
>
> **Suivi du 16 décembre 2026.** Les lots A01 à A10 du [programme de parité avec SIMONE](plan-implementation-simone.md) sont intégrés localement. Les chemins Rust et HTTP concordent sur GasLib-11 à commandes fixées. Le bilan porte sur les pas acceptés, avant réduction, dans les calculs, les archives et les flux. La [recette sur deux serveurs](../science/validation/demo/README.md) couvre trois [dossiers d’étude](../contracts/study-v1/README.md).
>
> **Point de reprise sur `4f5310a`.** La [performance](plan-implementation-simone.md#performance-et-architecture-dès-la-conception) devient un critère transversal. Les 20 paires exploratoires à huit threads sur GasLib-135 ne justifient aucun changement par défaut. Le plafond CPU partagé reste à appliquer et à vérifier avant toute reprise des calculs. B13 attend les [mesures multicœurs et SIMD](plan-implementation-simone.md#calcul-multicœur-et-vectorisation) sur hôte dédié. C12 doit encore qualifier la répartition des ressources entre scénarios. La campagne à 4 197 nœuds a été interrompue avant 24 h et ne remplit pas C05. D05 à D07 restent en revue.
>
> [C02](../science/validation/transient/c02-quality-memory/README.md) borne la capacité par conduite avec refus explicite en cas de dépassement. [C03](../science/validation/transient/c03/README.md) ajoute la mémoire de paroi et de sol et le conditionnement d’injection sur option. Les anciens calculs restent lisibles. Ces essais construits ne constituent pas une qualification thermique de terrain.
>
> [C04](../science/validation/transient/c04-delivery/README.md) cumule origines, énergie et qualité par livraison sur les pas acceptés. Le témoin à deux injections et le couplage avec inversion, commande et thermique sont vérifiés séparément. La cible de comptage reste ouverte. Pour R07, les bilans de livraison concordent à 96 instants de contrôle répartis sur trois découpages, y compris après réouverture au changement de recette.
>
> [C07](../science/validation/nominations/c07/README.md) classe des commandes discrètes et soumet les candidats à un rejeu indépendant. Les trois études publiques 11 et 40 conservent leur point vérifié. Aucun des 76 choix de `mild_618` n’a fourni de point accepté. Le critère de rejeu de l’étape 6 est atteint sur `cold_3104` avec les cinq stations à l’arrêt. Les 14 nœuds isolés sont complétés analytiquement à débit nul. Le [choix d’entraînement à service égal](../science/validation/nominations/c07/r09_station_cost.md) confronte huit cas aux calculs indépendants. Le tarif change le classement et un bilan d’entrée insuffisant exclut la machine à gaz.
>
> [C08](../science/validation/nominations/c08/README.md) compare capacité, incertitude sur le service et coût actualisé avec et sans renforcement. Les quatre tests de rejeu sont complétés par l’extraction des bornes d’un corridor GasLib-11. L’étude reste limitée au réseau passif à deux frontières. La [contre-épreuve sur deux conduites](../science/validation/nominations/c08/r10/README.md) retrouve les douze livraisons et les 217 refus à précision renforcée. Les douze écarts du premier réglage sont conservés.
>
> [C09](../science/validation/transient/c09/README.md) affecte les coûts au stock et aux livraisons sur un horizon achevé. Le calcul versionné `source_mass_v1` distingue pertes, combustible, énergie électrique et frais déclarés. Le rejeu HTTP avec sortie réduite restitue les mêmes coûts et refuse les entrées incomplètes.
>
> Le plan accepte une prévision issue de D03 à émission fixe avant J. La comparaison de coût C09 exige des hypothèses économiques explicites et des livraisons et stocks comparables.
>
> [C10](../testing/transport-plan-c10.md) exécute un plan de référence et deux variantes avec état fourni. Les 24 observations avant coupure concordent et le rejet d’une empreinte périmée est vérifié. Le raccord des prévisions et de la valorisation analytique au plan manuel reste à terminer. Le [contrôle de 49 heures](../testing/transport-plan-c10.md#rapprochement-des-deux-journées) vérifie la priorité des nominations, la coupure, les charges et le rapprochement horaire avec E04. Même au milieu d’un bloc B11, la comparaison exige la concordance de tous les pas acceptés jusqu’à la coupure. Un bloc historique incomplet interdit l’écart de coût.
>
> [D01](../testing/replay-d01.md) sépare mesure et arrivée, contrôle les corrections et reproduit le journal sur le cas analytique et les séries Simscape.
>
> [D03](../testing/forecast-d03/README.md) compare quatre méthodes sur cinq agrégats publics ODRÉ. Le calendrier de réception est simulé. Les dates de publication effectives, la météo disponible à émission et les points individuels restent à documenter. La [contre-épreuve de 2026](../testing/forecast-d03/resultats26.md) conserve les cinq refus et la méthode de référence. Les commandes historiques du protocole scellé ont été adaptées au quota partagé sans affinité.
>
> [B14](../science/validation/transient/b14/calage-pas.md) anticipe la découpe du dernier intervalle à pas imposé. Les seuils de localisation et les planchers restent inchangés. Le diagnostic d’arrêt adaptatif détaille les contraintes actives.
>
> [C11](../science/validation/planning/c11.md) compare deux recherches à budgets plafonnés identiques, rejoue les propositions en transitoire et conserve le passé, les marges et le compte d’achat. L’énumération R11 et le banc réseau synthétique sont couverts. La recette de journée complète C12 reste à établir.
>
> [D04](../testing/anticipation-d04.md) raccorde le rejeu des observations à l’estimation puis à quatre fenêtres transitoires par cycle disponible. Les créneaux expirés, les échecs et le délai de reprise restent visibles.
>
> [D05](../testing/incidents-d05.md) exige la grille horaire complète, y compris les périodes normales. La perte sous le seuil et celle masquée par la panne restent dans le dénominateur. Le [témoin R14](../testing/r14-horloge.md) mesure la précision et le rappel à 0,5. Le second scénario détecte la perte en 300 s, au-delà de l’objectif de 120 s.
>
> [D06](../testing/access-and-restore-d06.md) ajoute la migration SQLite 4 et la validation de la version examinée. Les actions acceptées avant une panne se rapprochent du journal et des résultats persistés.
>
> [D07](../testing/connecteurs-d07.md) utilise les droits du service pour le rejeu hors ligne. Le lecteur SQLite attend une copie figée.
>
> D08 · [Décision sur état estimé](../testing/transport-plan-d08.md). La révision porte les empreintes des observations, du cycle et du plan. La fraîcheur est contrôlée à la décision. La vérification R13 sur le même dossier rejette une prévision émise après la décision, sa modification et un état âgé de 61 s. Les deux rejeux conservent le dossier d’origine.
>
> D09 · [Interruption et reprise](../testing/continuite-d09.md). Le journal distingue les données de l’instantané, les écritures postérieures à la capture et la resoumission. Le témoin synthétique rapproche les refus, la décision du validateur, le journal et les pièces de la copie restaurée. Un simple compteur ne suffit pas à démontrer leur conservation. La nouvelle recette rapproche chaque reçu de son journal sur l’instance concernée, y compris si un numéro est réutilisé après restauration.
>
> D10 · [Rapport de rejeu](../testing/recette-d10.md). Les mesures agrégées, la reconstruction statistique et le banc hydraulique ont des verdicts distincts.
>
> E01 · [Formation hors ligne](../testing/formation-e01.md). Une horloge virtuelle règle la séance à deux rôles et le débriefing. Le mode lisible vérifie l’archive avant de restituer l’ordre des actions, leurs dates, les états et le score.
>
> E02 · [Suivi d’un racleur](../testing/pig-tracking-e02.md). Le rejeu R17 exporte les trajectoires et les décisions du cas de 12 km et des bifurcations. Un lecteur indépendant contrôle les dates, les positions et les arrêts sur ambiguïté du témoin à vitesse prescrite.
>
> E04 · [Énergie par intervalle](../testing/comptage-e04.md). La couverture et la substitution sont publiées indépendamment de la somme des intervalles connus.
>
> E05 · [Distribution basse pression](../science/validation/distribution/e05/README.md). La référence sépare la pression absolue du gaz et la pression relative à l’air local. La [rampe d’entrée](../science/validation/distribution/e05/rampe.md) retrouve les trois partages stationnaires dans les deux orientations de la branche et vérifie le stock à chaque pas.
>
> E06 · [Transitoires rapides](../science/validation/transient/e06/README.md). Les déclarations hors domaine interrompent la demande avant création d’une simulation.
>
> E07 · [Migration et retour arrière](../testing/deploiement-e07.md). Le retour à la base antérieure exclut les écritures qui suivent la capture. La vérification R22 complémentaire ouvre deux archives historiques sur une installation vierge de SQLite 5 et contrôle six refus avant les deux rejeux.
>
> E08 · [Risque d’hydrates](../science/validation/hydrates-e08/README.md). Les zones contredites par deux mesures rendent une réponse indéterminée. Avec une archive manquante ou altérée, les cinq diagnostics restent indéterminés. La restauration rend la sortie initiale à l’octet près.
>
> E03 · [Propriétés des corps purs](../science/validation/special-gas/e03/README.md). Le rapprochement ligne à ligne couvre 151 densités H₂ et 74 célérités CO₂. Les mesures et la comparaison de modèles restent séparées par fluide, phase et propriété.
>
> [D02](../testing/estimation-d02-mesh.md) conserve les deux verdicts historiques. Le nouvel essai emploie une vérité analytique et masque deux pressions dans une boucle horizontale passive.
>
> [R05](../science/validation/transient/r05/README.md) compare le réservoir isotherme à une solution fermée avec contre-pression. Un témoin distinct traite une conduite avec accumulation.
>
> Le [budget CPU](../testing/cpu-budget.md) est partagé entre les calculs. Les travaux ordinaires partagent le plafond par quotas de temps CPU et conservent l’affinité héritée. La charge réelle fait l’objet d’une vérification distincte.
>
> B13 · [Mesures sur 135 nœuds](../science/validation/benchmarks/d14-full-networks/README.md). Chronométrage facultatif sur un, deux et quatre fils. Le défaut d’assemblage reste séquentiel. Les mesures sous quota partagé conservent les temps bruts sans imposer de cœur précis. Elles ne qualifient pas les performances sur un hôte dédié.
>
> C12 · [Planification à budget CPU fixe](../science/validation/planning/c12.md). Sept variantes comparables sur huit. Le contrôle strict exclut l’économie lorsque le rapprochement du calendrier et du stock échoue. Le témoin fonctionnel sous quota ne fixe aucun cœur et ne produit aucun classement de vitesse.
>
> C05 · [Transport global sur 4 197 nœuds](../science/validation/transient/c05/README.md). Le témoin sans réduction passe les 24 h en 808 pas avec un défaut de masse de 3,646 × 10⁻⁸ kg. La comparaison à 256 reste incomplète à 81 225 s. À la fin du calcul sans réduction, 701 nœuds restent hors pression. Un témoin distinct de similitude compare les pressions locales et le stock global pour une, deux et huit conduites sur deux heures puis 24 h. Le [contrôle de pression](../../scripts/r08-4197/README.md) examine une seule branche à demande fixée. Les références de pression des îlots sont contrôlées avec leurs débits et les états des organes de coupure. La première réserve couvre 24 h mais change les dates des pas 323 et 324. Une [comparaison distincte](../science/validation/transient/c05/reserve/split.md) impose leurs deux fins de pas sans interpoler les états. La [mesure C05S](../science/validation/transient/c05/reserve/mesures-c05s.md) retrouve les 324 observations du témoin plafonné et couvre 24 h. Les empreintes horaires de dépassement correspondent au brut. À la fin, 701 nœuds restent hors pression. La réplication analytique de 1, 2 et 8 conduites à 2 h et 24 h passe avec une tolérance relative de résolution de 10⁻¹⁴ et les seuils de bilan initiaux. Le [contrôle simultané de douze secteurs](../../scripts/r08-4197/radial.md) rétablit les pressions de 28 nœuds et de 62 conduites sans déplacer les sept références. Le réseau complet reste hors limites. Le [rejeu autonome](../../scripts/r08-4197/reproduce.md) retrouve neuf verdicts à partir des fichiers GasLib, dont trois refus, sans journal initial ni sonde du solveur.
>
> [R01](../testing/corpus/README.md) distingue les six bornes ambiguës de GasLib-39 des limites physiques. Le choix de l’ingénieur est enregistré avec la révision du réseau.
>
> [B13](../science/validation/benchmarks/b13-simd/README.md) compare une boucle scalaire à une boucle vectorisée automatiquement. Le calcul du réseau complet ne change pas.
>
> [B13, contrôles du 20 décembre](../science/validation/benchmarks/d14-full-networks/bilan-20-decembre.md). La journée à pas maximal de 300 s reste hors budget à 9,858 s en médiane. Le contrôle relatif de performance de la vérification n° 135 échoue aux deux passages.

> [B13, pointes sur le 135](../science/validation/transient/b13/pointes/README.md). Le rythme de restitution horaire masque un creux de stock à 1 %. Les deux estimateurs échouent sur la pointe de 10 % au plancher de 60 s. Le budget de référence à 300 s reste ouvert.

> [B13](../science/validation/transient/b13/README.md) vérifie séparément les estimateurs de pas, les inversions et les bascules. Le doublement reste le réglage de référence.
>
> [C12](../science/validation/nominations/c12-582/README.md) reprend une nomination à 582 nœuds, vérifie le témoin à froid et confronte les commandes fixées aux contraintes de transport.
>
> [B14](../science/validation/transient/b14/journee.md) suit trois demandes sur chacun des réseaux 11, 40 et 135. Les refus, les marges et la complétude du calcul sont distincts du [délai F1](../testing/temps-etude-f1.md). Le [témoin de pression sur le 11](../science/validation/transient/b14/pointe11.md) isole la commande d’entrée du réglage de précision. Le jeu initial conserve ses refus. La [pointe avec vitesse adaptée](../science/validation/transient/b14/pointe11-bis.md) passe deux fois avec une marge de 0,111 bar aux sorties 02 et 03. Le témoin à pression seule conserve un déficit de 0,265 bar. La [campagne de service du 11](../science/validation/transient/b14/service11.md) accepte un profil linéaire de vitesse sur la station CS02. Les trois variantes passent deux fois sur le routeur HTTP du banc.
>
> Le [contrôle au départ](../testing/etude-b14.md) publie le verdict du moteur avec quatre écarts sans dimension. Son absence reste visible sur les archives anciennes et les interruptions.
>
> [D09](../testing/continuite-d09.md) prépare l’empreinte du moteur avant l’ouverture du service. Le coût de calcul reste inclus dans la reprise.
>
> Le schéma SQLite 5 lie l’[attestation D07](../testing/connecteurs-d07.md) aux décisions d’origine. La [recette E07](../testing/deploiement-e07.md) distingue les passages vers les versions 4 et 5.
>
> [B14](../science/validation/transient/b14/equilibre-initial.md) conserve les inconnues de la station pour le contrôle initial sur un départ stationnaire. Le solveur des pas et les seuils restent inchangés.
>
> [C12](../science/validation/planning/c12-prefix.md) isole la reprise du préfixe hydraulique commun derrière une option de compilation inactive par défaut.
>
> [D02](../science/validation/series/d02-dynamic/README.md) sépare sur un réseau dynamique la préparation des mesures, le scellement des prédictions et la lecture des pressions réservées.
>
> [C12](../science/validation/nominations/c12-day582/README.md) soumet la compression du réseau à 582 nœuds au contrôle de maintien puis de redistribution sur une journée.
>
> [C05](../science/validation/transient/c05/reserve/README.md) compare une réserve réseau de parcelles aux témoins sans réduction et à 256 places par conduite. Les limites de pression restent opposables.
>
> [R05](../science/validation/transient/r05/pipe/README.md) éprouve un réservoir couplé à une conduite avec volume et inertie, sur une trajectoire exacte puis avec perturbation acoustique. Sept trajectoires contrôlées, premier contact à 5 400 s aux trois résolutions de déstockage. Le [maintien avec réalimentation](../science/validation/transient/r05/pipe/day24/README.md) atteint 24 h sur trois maillages avec reprise après le contact à 5 400 s et retour aux deux stocks initiaux.
>
> Le [contrôle de comparaison C10](../testing/transport-plan-c10.md) conditionne l’écart de coût au passé observé, à la livraison par client et au maintien du stock initial. Sur le [témoin continu de 49 h](../science/validation/planning/plan49.md), les 1 421 masses horaires et les 17 052 débits par conduite concordent entre les deux exécutions. Le prix reste indisponible. Le volet de comparaison de 49 h contrôle l’empreinte du rapport, les indicateurs de service et la cohérence du stock avant affichage.
>
> [C08](../science/validation/nominations/c08/active/README.md) distingue l’effet du renforcement et la perte d’alimentation lors d’une panne sur une station à deux machines.
>
> [B14-BIS](../science/validation/transient/b14/calibrage.md) distingue la recherche des commandes stationnaires du rejeu sur une journée. Le réseau public à 135 nœuds conserve ses lois énergétiques.
>
> [B14](../testing/etude-b14.md) affiche les commandes de pression et de station de chaque étude avant envoi du fichier répertorié. Pour B14-SERVICE, la pointe du 11 montre la vitesse horaire de CS02 en tr/min. Le service reçoit les consignes en tours par seconde. La [reprise des trois dossiers du 11](../science/validation/transient/b14/service11.md) vérifie les vitesses de CS02 aux 864 fins de pas et écarte les deux campagnes historiques.
>
> Le [rapprochement F1](../testing/temps-etude-f1.md) compare les neuf parcours dans le navigateur à deux passages du calcul de référence, en incluant les refus et les délais. Une [résolution indépendante de la station 4](../science/validation/transient/b14/station40.md) contrôle six points de fonctionnement sur les trois journées à 40 nœuds.
>
> [C11](../science/validation/planning/c11-service.md) intègre les flux de chaque client aux étages hydrauliques acceptés. La dérivation sans combustible exige la concordance entre l’état et le rapport de station. Une livraison manquante ou non comparable empêche l’annonce d’une économie. Le [banc GasLib-40](../science/validation/transient/b14/choix40.md) applique ce principe à deux vitesses de station pour une même demande.
>
> Le [contrôle B14 des retraits](../science/validation/transient/b14/nomination135.md) repart des 105 débits XML avant d’examiner les consignes du réseau à 135 nœuds. La [borne de puissance](../science/validation/transient/b14/power135.md) exclut la compression active avec les 29 lois publiées dans les conditions du banc. Les [journées sur copie synthétique](../science/validation/transient/b14/drive135-jour.md) passent deux fois avec une loi de consommation différente à la station 2. Les refus sur les données publiées demeurent.
>
> La [séance guidée E01](../testing/formation-e01.md) fournit les commandes des deux rôles et leur débriefing sur une même console hors ligne.
>
> Le [rapprochement du rejeu B14](../testing/etude-b14.md) confronte les trois variantes du fichier à la requête effective dans le dossier du calcul. Plusieurs correspondances laissent la variante indéterminée. Le contrôle croisé des fichiers B14 et B14-BIS sur le réseau à 40 nœuds impose une correspondance des profils archivés. La [reprise sur catalogue vide](../testing/passation40/grille-operateur.md) vérifie le rapport téléchargé et les trois couples de résultats et archives sans se substituer à la décision humaine.
>
> Les [parcours de travail](../testing/parcours-etude.md) regroupent les études de faisabilité, le plan de transport, le réseau et les archives. La lecture des pressions distingue la borne du réseau des exigences de la nomination. Depuis le verdict, le lien vers la journée reste accessible après reprise du dossier. Sur le 11, la [précision renforcée](../testing/etude-b14.md) est une option explicite du témoin v1. Le rapprochement du dossier doit distinguer les deux précisions.
>
> Le [contrôle R03 de fermeture](../science/validation/transient/isolation-r03.md) impose une onde de pression dont la formule donne à la fois la date de franchissement et la masse à isoler. Le [témoin de régulation](../science/validation/transient/b05/regulateur-r03.md) retrouve deux changements de mode à l’intérieur des intervalles analytiques vérifiés sur cinq couples de pas et de mailles.
>
> Le [contrôle des entraînements](../science/validation/stations/entrainements-r04.md) confronte l’import de stations aux mesures des catalogues GasLib-4197 et 582 et au cas limite du 135.
>
> La [passation de l’étude de 24 h](../testing/passation40/grille-operateur.md) distingue l’observation des gestes du second ingénieur et le rapprochement des mesures et des trois dossiers.
>
> La [relecture des pertes D05](../testing/incidents-d05-pertes.md) sépare une perte sous le seuil et une perte sans référence admissible. Les localisations sont notées à la première émission.
>
> La [recette D10](../testing/recette-d10.md) vérifie que la reprise D09 restitue le créneau perdu et les versions actives du réseau et des correspondances.
>
> Le [contrôle des intervalles E08](../science/validation/hydrates-e08/inversions/README.md) établit deux inversions entre les séries NIST sans ajuster le modèle.
>
> Le [contrôle de masse volumique E03](../science/validation/special-gas/e03/precision/README.md) distingue le seuil de non-régression et les incertitudes publiées du laboratoire.
>
> Le [rapport de comparaison](../testing/etude-b14.md) relie le nœud observé, les deux pressions et leur écart maximal à un instant publié commun.
>
> [La matrice de validation](../science/validation/README.md#nature-des-preuves-et-portée-des-recettes) sépare preuves analytiques, convergence, autre code, laboratoire et réseau instrumenté. A05 contrôle aussi la séparation du réglage et de la validation sur les séries synchronisées. Aucun réseau instrumenté complet n’est retenu.
>
> B01 étend les tables à l’API et à l’interface avec les mesures sur GasLib-135. Le rejet de GasLib-39 demeure. B02 franchit les quatre ruptures de pente de [C5 en adaptatif](../science/validation/transient/b02-c5-pressure-slope.md) avec quatre rejets. [B03](../science/validation/transient/b03-c4-station-restart.md) ramène C4 à quatre rejets. Les instants de bascule restent sensibles au pas. Le [banc B05](../science/validation/transient/b05/README.md) couvre trois grilles, Cha09 et deux réseaux passifs avec un second code. Il manque la référence indépendante sur 24 h avec ouvrages actifs. B07 fournit le [calcul de tenue du réservoir](../science/model/11-reservoir.md) en Rust et HTTP, sans rétroaction réseau.
>
> [B04](../science/validation/transient/b04-conditional-events.md) restitue les intervalles non résolus à la fin du calcul et du flux, y compris si le solveur s’arrête. Le témoin intérieur sans franchissement confirmé ne déclenche aucune action.
>
> [B06](../science/validation/stations/b06.md) suit les débits et marges avant réduction. Les essais couvrent les stations libres, génériques et détaillées et la répartition à saturation. La [relecture des trois journées du 40](../science/validation/transient/b14/r04_station40.md) contrôle 19 872 marges et 25 056 soutirages. Ce réseau ne contient pas de régulateur distinct. La [fermeture sur pression calculée](../science/validation/transient/r03-web/reproduction.md) retrouve les trois décisions de fermeture et les trois maintiens. Le critère de pression reste en échec. Le [bilan initial](../science/validation/transient/README.md) publie désormais le stock des conduites à partir des profils de densité, sans le déduire du premier pas.
>
> [B08](../testing/network-editor-b08.md) ajoute l’édition de réseau par couches et les révisions durables. La référence graphique sert au diagnostic de connectivité. La reprise R01 vérifie depuis l’écran deux erreurs de pression, la création, la modification puis le retour aux tables SI et la réouverture de la révision.
>
> [B09](../testing/transient-timeline-b09.md) conserve l’origine UTC et la provenance déclarées dans le dossier. Les manœuvres, les profils et les recettes utilisent les secondes physiques écoulées.
>
> [B10](../testing/transient-analysis-b10.md) relie le diagnostic de franchissement, les contraintes, les vues temporelles et la trajectoire machine. Les valeurs hors grille issues des bilans sont repérées séparément.
>
> B11 confie le stationnaire et la recherche NoVa à `gazflow-study`. Les [tests du service](../../back/crates/gazflow-server/tests/stationary_service.rs) confrontent les valeurs, les estampilles et les refus sur les deux nominations GasLib-11. La [file SQLite](../testing/campaigns-b11.md) reconstruit les trajectoires interrompues à partir des entrées figées puis compare les blocs, y compris les pas hors grille. [B12](../architecture/adr/b12-campagnes.md) retient le client HTTP de campagne après essai local des deux campagnes.
>
> [C01](../science/validation/h2-binary-thermophysics/README.md) confronte GERG et HEOS à 391 mesures de masse volumique et neuf célérités. Les écarts aux incertitudes publiées restent visibles. GERG demeure le modèle par défaut. [C06](../science/validation/nominations/c06/README.md) sépare classement mixte facultatif et rejeu physique. Les cinq comparaisons R09 sont identiques avec HiGHS, sans lui et en cas d’indisponibilité. Les statuts historiques ci-dessous restent inchangés.

>
> [D02](../testing/estimation-d02-results.md) compare estimation robuste, fenêtre causale et persistance sur la recette analytique R12. Le rejeu signale les biais, les pertes et les pressions anciennes, et conserve le résultat après reprise. La validation sur réseau instrumenté reste ouverte.

## 0. Règles pour les agents d'implémentation

1. **Docker obligatoire** (`AGENTS.md`). Si `docker compose` échoue à créer son réseau, utiliser
   depuis `gazsim/` :
   ```bash
   docker run --rm --network host -e CARGO_HOME=/usr/local/cargo -e OMP_NUM_THREADS=1 \
     -v "$PWD/back:/app" -v "$PWD/docs:/docs" \
     -v gazflow-ipopt-cargo:/usr/local/cargo/registry -v gazflow-ipopt-target:/app/target \
     -w /app gazflow-ipopt:latest cargo test --workspace
   ```
2. **Test d'abord.** Chaque tâche qui corrige un constat `A-…` commence par un test qui échoue
   pour la raison décrite dans l'audit. Si le test passe d'emblée, le constat est faux ou mal
   compris : s'arrêter, le consigner dans `audit-2026-12.md` (colonne statut), ne pas « corriger ».
3. **Ne pas faire confiance aux tests existants** comme preuve de justesse physique : ils passent
   tous sur un moteur fautif. Un test repris de l'ancien code est réécrit avec une valeur
   attendue calculée indépendamment (formule fermée ou oracle).
4. **Aucune constante physique ou formule de norme écrite de mémoire.** Chaque constante porte en
   commentaire sa source (norme, article, fichier de données). Les formules marquées « à
   recopier de la source » dans le plan sont recopiées, source citée.
5. **Pas de tolérance élargie pour faire passer un test.** Un seuil ne change qu'avec une
   justification écrite dans la fiche du cas de validation.
6. **Pas de variable d'environnement, pas de seuil par taille de réseau, pas d'identifiant de jeu
   de données** dans `gazflow-core`.
7. **Un lot = une branche = une demande de fusion**, avec : code, tests, documentation du lot,
   mise à jour de la matrice de validation, mise à jour du statut dans ce fichier.
8. **Définition de « terminé »** pour tout lot : (a) critères d'acceptation au vert en
   intégration continue ; (b) `cargo clippy --workspace -- -D warnings` propre ; (c) section
   « Documentation » du lot écrite et relue contre le code ; (d) aucun `TODO` sans ticket ;
   (e) constats `A-…` traités marqués dans l'audit.
9. **Placement des tests** : suivre le plan §8.1 (étages T0 à T10, trois vitesses). Chaque lot
   livre ses tests à l'étage le plus bas possible, un test sentinelle par constat d'audit
   traité, les tests aux frontières et les tests différentiels qui le concernent. Les sections
   « Acceptation » ci-dessous donnent le minimum, pas la liste complète.
10. En cas de doute sur la physique ou d'écart inexpliqué avec un oracle : s'arrêter et remonter
   la question, avec le cas minimal qui la montre. Ne pas ajouter d'heuristique.

## 1. Ordre et dépendances

```
L0 ──► L1 ──► L2 ──┐
        │          ├──► L4 ──► L5 ──► L6 ──► L7a ──► L8a ──► L8b ──► L7b
        └──► L3 ───┘     │      │      │
LV (dès L1, en continu) ─┴──────┴──────┴──► alimente tous les lots
                                L5 ──► L9 ──► L10
                         L4 ───────────────► L11 (peut commencer après L5, se termine après L9)
                                                    L12 (dernier)
```

Parallélisables : L2 ∥ L3 ∥ LV après L1 ; L9 ∥ L6 après L5 ; L11 (partie contrats) dès L4.

| Lot | Titre | Taille |
|---|---|---|
| L0 | Mise en vérité de l'existant | S |
| L1 | Fondations du noyau | M |
| LV | Infrastructure de validation et oracles | M, continu |
| L2 | Gaz : composition, EOS, transport, pouvoir calorifique | M |
| L3 | Données : modèle de réseau typé, GasLib complet, import strict | L |
| L4 | Stationnaire isotherme, organes passifs | L |
| L5 | Organes actifs et stations de compression | XL |
| L6 | Transitoire d'Euler isotherme | XL |
| L7 | Thermique | L |
| L8 | Qualité de gaz et énergie | L |
| L9 | NoVa, N-1, capacité | L |
| L10 | Calibration | M |
| L11 | API v2, exports v2, front, Workproba | L |
| L12 | Suppression de l'ancien noyau, performance, clôture documentaire | M |

---

## L0 — Mise en vérité de l'existant

**But.** Sans toucher à la physique de l'ancien noyau, faire cesser les affirmations fausses et
les verdicts trompeurs pendant la durée du chantier.

*Chemins de l'ancien moteur 0.2.x, état au 24 décembre 2026.* Les fichiers cités dans cette section (`continuation.rs`, `compressor_loop.rs`, `trr154.rs`, `nova_capacity.rs`) n'existent plus dans l'arbre, l'ancien moteur étant retiré. `newton.rs` et `contingency.rs` existent aujourd'hui sous `back/crates/gazflow-core/src/` (`steady/`, `nova/`), mais les numéros de ligne cités ne valent plus.

**Tâches.**

1. `SolverResult` : ajouter `converged: bool` et `demand_scale_achieved`, renseignés partout où
   un `Ok` est construit (`newton.rs`, `continuation.rs`, `compressor_loop.rs`).
2. N-1 (`contingency.rs:168`) et capacité (`nova_capacity.rs:82,99`) : un cas non convergé ou à
   charge partielle est classé « non résolu », jamais « tenu » ni « faisable ». (A-C3)
3. `trr154.rs:859` : supprimer `assert!(max_rel > 0.05)`. Renommer les tests « validation » en
   « smoke ». (A-M24)
4. Documentation :
   - `limitations.md` §3.1, `equations.md` §4.8, `README.md` : retirer « prouvé faisable » pour
     `mild_618` ; écrire que le modèle Pyomo utilise l'ancienne loi (A-C9).
   - `limitations.md` : ajouter en tête une section « Défauts connus (audit décembre 2026) » qui
     renvoie à l'audit et liste A-C1, A-C2, A-C4, A-C8, A-M2, A-M7, A-M13, A-M14.
   - Corriger les écarts doc ↔ code de l'audit §4.
   - Bandeau « remplacé par plan-noyau-v2 » sur les quatre anciens plans.
   - `README.md` : bandeau « moteur en refonte, résultats 0.2.x indicatifs ».
5. UI : afficher « non résolu » quand `converged` est faux (carte, panneau de simulation, N-1).

**Acceptation.** Tests : un N-1 dont un cas ne converge pas le montre « non résolu » ; la
capacité ne renvoie jamais `feasible_fraction` sur un état non convergé. Recherche textuelle :
plus aucune occurrence de « constructive proof » ou « prouvé » pour `mild_618`.

**Hors lot.** Corriger PR-78, `dragFactor`, le gaz GasLib dans l'ancien noyau : non, sauf si la
bascule (L11) glisse au-delà de ce qui est acceptable ; ce serait alors un lot L0b.

---

## L1 — Fondations du noyau

**But.** Poser l'espace de travail, les types de base et les garde-fous d'architecture. Aucune
physique.

**Tâches.**

1. Transformer `back/` en espace de travail (plan §6.1). Déplacer le code actuel dans
   `gazflow-legacy` (solveur, compresseur, calibration) et `gazflow-server` (API, stockage), sans
   changer de comportement ; `gazflow-io` reçoit `gaslib/` et `import/`. Les 468 + 5 tests
   doivent rester au vert après déplacement. Adapter Dockerfiles, `docker-compose.yml`, scripts.
2. `back/crates/gazflow-core/src/units.rs` : types nouveaux (`Pressure`, `MassFlow`, `Temperature`, `Length`,
   `NormalVolumeFlow { value, reference }`, `ReferenceConditions`). Constructeurs explicites par
   unité (`Pressure::from_bar_abs`, `from_bar_gauge(p, p_atm)`), pas de conversion implicite.
3. `options.rs` : `ModelOptions` (EOS, loi de frottement, terme convectif, thermique, qualité,
   conditions de référence) et `SolverOptions` (tolérances, itérations, intégrateur, contrôle du
   pas). Sérialisables, avec valeurs par défaut documentées champ par champ.
4. `result.rs` : `Solution`, `SolveError`, `SolveStatus`, `ModelStamp` (plan §5 et §6.2).
5. Scalaire générique : trait `Real` implémenté pour `f64`, pour un nombre dual (jacobienne) et
   pour un dual vectoriel d'ordre 2 (hessien du NLP, lot L9 : une passe sur le lagrangien de
   l'élément). Crate `num-dual` ou équivalent, à évaluer ; critère : dérivées par rapport aux
   variables locales d'un élément (une dizaine, davantage pour une station), sur la pile, sans
   allocation. `min`, `max` et la projection sont définis sur ces types en choisissant
   la branche d'après la valeur (Newton semi-lisse, D7).
   Trait d'élément : `residual<R: Real>(…)` (forme équation) et, pour les organes à
   complémentarité, `constraints<R: Real>(…)` (forme contraintes pour le NLP, plan §4.4). Les
   deux formes sont déclarées dès ce lot, même vides.
   Fonction d'adaptation `lift(valeur, dérivées partielles, arguments)` pour injecter dans un
   `Real` le résultat d'une fonction externe en `f64` (EOS).
6. `linalg.rs` : trait `SparseSolver` (analyse symbolique, factorisation numérique, résolution,
   réutilisation) avec une implémentation `faer`. Banc minimal sur une matrice de type
   selle (incidence + blocs de conduite) de 10⁵ inconnues pour vérifier le remplissage.
7. Garde-fou : test ou lint qui échoue si `gazflow-core` référence `std::env`, `std::fs`,
   `tokio`, `axum`.
8. Intégration continue : `cargo test --workspace`, clippy, une cible `validation` séparée
   (lot LV) et une cible `bench` (`criterion`) dont les résultats sont archivés ; une régression
   de plus de 20 % sur un banc suivi fait échouer la cible (D14).

**Acceptation.** Espace de travail compilé ; anciens tests au vert ; test du garde-fou ;
tests unitaires des conversions d'unités (aller-retour, barg ↔ bar avec pression atmosphérique
explicite).

**Documentation.** `docs/architecture/overview.md` réécrit ; `docs/architecture/adr/` créé avec
D1 à D12 (un fichier court par décision : contexte, décision, conséquences) ;
`docs/science/model/00-conventions.md` ; `AGENTS.md` (sources de vérité, commande Docker).

---

## LV — Infrastructure de validation et oracles (continu)

**But.** Disposer d'oracles externes reproductibles avant d'écrire la physique.

**Tâches.**

1. `back/oracles/` : une image par outil, versions figées.
   - `coolprop` (Python) : génère des tables de propriétés sur une grille (p, T, composition).
   - `pandapipes` (Python) : résout des réseaux décrits dans un format d'échange neutre.
   - `gasmodels` (Julia, GasModels.jl + Ipopt) : faisabilité stationnaire.
   - `morgen` (Octave) : benchmarks transitoires, si la licence et l'exécution le permettent ; à
     défaut, données numérisées d'articles avec source.
2. **Format d'échange neutre** `validation-case/v1` (JSON) : réseau, gaz, lois de fermeture,
   conditions aux limites, résultats. Convertisseurs depuis ce format vers chaque oracle. GazFlow
   lit le même fichier : la comparaison ne dépend d'aucun parseur GasLib.
3. Avant toute comparaison, vérifier dans la documentation de l'outil quelles EOS et lois de
   frottement il propose, et les consigner. Si l'outil n'offre pas une loi de GazFlow, c'est
   GazFlow qui implémente la loi de l'outil (lots L2, L4) pour la comparaison.
4. Fichiers de référence versionnés dans `docs/science/validation/cases/<cas>/` : entrée, sortie
   de l'oracle, empreinte (outil, version, date, commande).
5. Harnais Rust : `gazflow-core/tests/validation/` charge un cas, résout, compare champ par champ,
   écrit un rapport. Script qui régénère `docs/science/validation/README.md` (matrice : cas,
   niveau V1–V4, oracle, seuil, écart mesuré, statut).
6. Tests de propriété (`proptest`) : générateur de petits réseaux (arbres, boucles), invariants
   listés au plan §8 et §8.1 (étage T5).
7. `testkit` : fabrique de réseaux d'école partagée par tous les lots (plan §8.1, règle 9).
8. Trois vitesses de test (`rapide`, `validation`, `nocturne`) câblées dans les scripts et
   l'intégration continue ; durée de `rapide` mesurée et plafonnée à 60 s.
9. Mutation ciblée : `cargo-mutants` configuré sur une liste de fichiers (loi de conduite,
   thermodynamique de compression, complémentarité, schéma boîte) ; rapport joint aux demandes
   de fusion des lots L4, L5, L6.
10. Benchmarks transitoires : rassembler énoncés et courbes de référence (réseau triangulaire
   d'Osiadacz ; une conduite longue de la littérature ; données TRR154 déjà dans
   `docs/testing/corpus/external/transient/`). Pour TRR154, identifier **dans la source** le
   modèle, l'EOS, la loi de frottement et les unités des fichiers `.state` et `.bcd` (A-H3).

**Acceptation.** `scripts/validation.sh` exécute tous les cas disponibles et produit la matrice.
Au moins : 6 cas V1 écrits (attendus rouges tant que L4 n'existe pas), table CoolProp générée,
un cas pandapipes sur un réseau à 3 nœuds comparé à sa solution analytique (validation de
l'oracle lui-même).

**Documentation.** `docs/science/validation/README.md` (méthode, niveaux, règle d'alignement des
lois de fermeture) ; une fiche par cas.

---

## L2 — Gaz

**État.** Implémentation du lot L2 avec oracles NIST, mesures de viscosité et exemples ISO.
Les limites de la comparaison HEOS, les domaines des tables et les références sont consignés
par cas dans la [matrice de validation](../science/validation/README.md).

**But.** Propriétés du gaz justes, sur une seule équation d'état de référence. Traite A-C8, A-M8,
A-M9, A-M10.

**Tâches.**

1. `gas/composition.rs` : 21 constituants GERG-2008, normalisation stricte (erreur si Σ s'écarte
   de 1 au-delà d'une tolérance, pas de renormalisation silencieuse), masse molaire.
   Préréglages **nommés correctement** : `methane_pur` (= G20 de l'EN 437), `G25`, un gaz H et un
   gaz B représentatifs avec source citée, mélanges H₂. Supprimer le « G20 » actuel.
2. `gas/eos/` : trait `Eos` (plan §4.1).
   - `Gerg2008` via la crate `aga8` : vérifier ce qu'elle expose (Z, c_p, c_v, vitesse du son,
     Joule-Thomson, enthalpie) ; compléter si besoin à partir de l'énergie de Helmholtz.
     Dérivées `∂ρ/∂p`, `∂ρ/∂T` analytiques si disponibles, sinon différences finies centrées avec
     pas justifié et test d'erreur.
   - `PseudoCritical { p_c, T_c, M, forme: Papay | AgaLineaire }`.
   - `IdealGas`.
   - Supprimer PR-78 et la bande de mélange.
3. Performance (plan §5.3) : l'EOS renvoie valeurs **et** dérivées partielles en `f64`.
   - Banc : coût d'un appel GERG direct (Z, dérivées, grandeurs caloriques) pour 1, 5 et 21
     constituants non nuls.
   - `gas/table.rs` : les régimes du plan §5.3 : table 1-D en p (isotherme), bicubique en
     (p, T), table sur le simplexe des mélanges de sources ; construites à la demande, avec
     cache ; erreur maximale contre l'évaluation directe testée sur grille fine (< 1e-6 relatif
     sur Z). Régularité **C²** de l'interpolant (hessien exact) ; prolongement C¹ hors plage ;
     les dérivées renvoyées sont celles de l'interpolant (test : différences finies de la table
     = dérivées renvoyées).
   - Pas de re-linéarisation en cours de résolution : le résidu utilise toujours le modèle
     retenu, continu.
   - Le régime utilisé est écrit dans `ModelStamp`.
4. `gas/transport.rs` : viscosité. Lee-Gonzalez-Eakin pour gaz naturel ; pour H₂ > seuil,
   choisir une méthode de mélange documentée et la valider contre CoolProp ; le seuil et l'erreur
   attendue sont écrits dans la doc.
5. `gas/calorific.rs` : ISO 6976, 21 constituants, références de combustion et de comptage
   paramétrables ; PCS, PCI, Wobbe, densité relative, en base molaire, massique, volumique.
   Tables recopiées de la norme, source citée.

**Acceptation.**

- V2 : Z, ρ, c_p, μ_JT, vitesse du son, exposant isentropique sur la grille p ∈ [1 ; 250] bar,
  T ∈ [250 ; 350] K, pour méthane pur, deux gaz naturels, 10 %, 20 %, 50 %, 100 % H₂, contre la
  **référence première** (sorties de l'implémentation NIST d'AGA8/GERG-2008, tables de
  l'ISO 20765-2) : < 1e-6 relatif. CoolProp sert de recoupement ; un écart avec CoolProp est
  expliqué (il n'applique pas exactement GERG-2008 aux mélanges), pas « corrigé ».
- Exemples de l'ISO 6976 reproduits.
- Viscosité : l'oracle est à trouver (CoolProp ne couvre pas forcément les mélanges) ; à défaut,
  données expérimentales publiées, source citée, tolérance fixée d'après la dispersion.
- ρ(H₂) continue et dérivable sur [0 ; 100] % (plus de seuil).
- Test de non-régression de A-C8 : sans objet après suppression de PR-78 ; le test vérifie que
  plus aucun chemin ne l'appelle.

**Documentation.** `docs/science/model/01-gas.md` : EOS disponibles et quand les utiliser,
domaine de validité de GERG-2008 (plages de la norme), méthode de viscosité et son erreur,
références de pouvoir calorifique ; tableau des préréglages de gaz avec composition et source.
`docs/contracts/gas-presets.json` mis à jour.

---

## L3 — Données

**But.** Un modèle de réseau typé et des parseurs qui ne devinent rien. Traite A-M2, A-M7, A-M11,
A-M12, A-M16.

**Tâches.**

1. `network/` : `Network { nodes, elements, gas_sources }`. `Element` est un `enum` :
   `Pipe`, `ShortPipe`, `Valve`, `CheckValve`, `Resistor { zeta | perte_fixe }`,
   `Regulator`, `CvValve`, `CompressorStation`. Chaque variante n'a que ses champs physiques.
   Nœuds : altitude, bornes de pression techniques, type (entrée, sortie, intérieur), et pour les
   entrées : composition ou données de gaz, température.
2. `network/validate.rs` : diamètre, longueur > 0, rugosité < D, valeurs finies, identifiants
   uniques, pas de boucle sur soi, connexité, présence d'au moins une condition de pression
   par composante pour une simulation. Chaque erreur nomme l'objet et le champ.
3. GasLib `.net` : lire **tous** les champs utiles : données de gaz des entrées (`normDensity`,
   `molarMass`, pseudo-critiques, `gasTemperature`, `calorificValue`, coefficients de capacité
   calorifique), `heatTransferCoefficient` et `pressureMax` des conduites, `dragFactor` des
   résistances comme ζ, champs des vannes de régulation (pertes d'entrée et de sortie,
   différentiels min et max, by-pass interne), champs des stations (pertes, refroidisseur,
   pressions limites). Table d'unités exhaustive : **unité inconnue = erreur**.
4. GasLib `.cs` : turbocompresseurs (cartes de hauteur **et de rendement**, pompage,
   étouffement), compresseurs à piston, entraînements (puissance maximale, consommation),
   configurations (étages en série, unités en parallèle). Écrire à partir de la documentation du
   format (Schmidt et al., *GasLib — A Library of Gas Network Instances*, 2017, et le schéma XML
   fourni avec les données) ; corriger `m_cube_per_s`.
5. GasLib `.scn` : produire une `Nomination` qui distingue pour chaque frontière : débit fixé,
   bornes de débit, bornes de pression. **Ne pas** transformer des bornes en valeur (plus de
   « milieu des bornes »), ne pas choisir d'ancre. La simulation demande ensuite une condition
   de pression explicite (D10) ; NoVa utilise les bornes telles quelles.
6. Trancher A-H2 (conditions normales GasLib) à partir de la source et l'écrire dans
   `00-conventions.md`. La conversion par `normDensity` (plan §3.2) rend le noyau indépendant de
   la réponse ; elle compte pour les comparaisons avec des outils tiers.
7. Import GeoJSON / CSV / Shapefile : identifiants conservés comme chaînes (plus de `"12.0"`),
   unités obligatoires dans le fichier de correspondance (pression absolue ou relative
   déclarée), longueur calculée depuis la géométrie si absente (géodésique, système de
   coordonnées lu du `.prj` ou déclaré), plus aucune valeur par défaut silencieuse : un champ
   manquant est soit fourni par une valeur par défaut **déclarée dans le fichier de
   correspondance**, soit une erreur. Rapport d'import listant ce qui a été appliqué.
8. Convertisseur `Network` ⇄ `validation-case/v1` (lot LV).

**Acceptation.**

- GasLib-11, 24, 40, 135, 582, 4197 se chargent sans avertissement ni valeur par défaut ; test
  d'instantané des champs lus (gaz d'une entrée, ζ d'une résistance de GasLib-582, une carte de
  rendement, un compresseur à piston).
- Fichiers fautifs du corpus (`docs/testing/corpus/synthetic/topo-errors/`) : erreurs nommées.
- Un `.net` avec une unité inconnue échoue.

**Documentation.** `docs/architecture/data-model.md` (schéma du réseau typé, correspondance champ
GasLib → champ interne, unités) ; guide d'import mis à jour (unités obligatoires, rapport
d'import) ; `00-conventions.md` complété.

---

## L4 — Stationnaire isotherme, organes passifs

**But.** Le cœur : assemblage, Newton, conduites, shortPipes, vannes à état fixé, résistances.
Traite A-C2, A-M1, A-M5, A-M6, A-M26.

**Tâches.**

1. `assembly/structure.rs` (D13, plan §5.1) : contraction des éléments sans perte et
   reconstitution de leurs débits ; composantes ; rang structurel et diagnostic nommé
   (Dulmage-Mendelsohn). Tests : boucle de trois shortPipes (circulation nulle signalée) ;
   deux pressions imposées sur un même groupe contracté (erreur nommée) ; île sans condition de
   pression (erreur nommée) ; vanne fermée qui isole une sortie à demande non nulle.
2. `assembly/` : numérotation des inconnues, résidu, jacobienne creuse par différentiation
   automatique des équations d'élément, mise à l'échelle, interface
   `TimeTerm::{Steady, Implicit { dt, etat_precedent }}` (D4) même si seul `Steady` est
   implémenté ici. Assemblage parallèle déterministe (emplacements préalloués). Test générique :
   jacobienne automatique contre différences finies pour chaque type d'élément.
3. `elements/pipe.rs` : équation du plan §4.2 pour une maille. **Une maille par conduite par
   défaut** ; option de raffinement (longueur de maille maximale). Maille à ajustement
   exponentiel pour la gravité (plan §4.3) : c'est **la même équation** que le lot L6 complétera
   par le terme temporel. Pression moyenne sous la forme sans 0/0. Frottement : la routine
   renvoie `g(ṁ) = λ·|ṁ|` ; Colebrook-White (itérations fixes, Clamond), Hofer, Nikuradse,
   laminaire, raccord **C²** sur `g` ; rendement de conduite.
4. `elements/` : `ShortPipe`, `Valve` (état donné), `Resistor` (ζ et perte fixe). Pour ζ, le
   module `|ṁ|` est régularisé (`√(ṁ² + ε²)`, ε relatif au débit de référence, valeur
   documentée et testée sans effet mesurable au-dessus de 1e-6 du débit de référence).
5. Conditions aux limites : nœud à pression imposée (débit calculé), nœud à débit imposé.
   Vérification D10 avant résolution (`IllPosed` sinon).
6. `steady/newton.rs` : Newton, recherche linéaire, critères relatifs (plan §5.1), plancher de
   pression positif sur le pas, réutilisation de l'analyse symbolique, démarrage à chaud.
   Détection dynamique des zones flottantes (plan §5.1, point 2), utile dès qu'une vanne fermée
   isole une zone sans demande.
7. `steady/init.rs` : initialisation par réseau linéarisé.
8. `steady/ptc.rs` : continuation pseudo-transitoire à capacité nodale fictive (plan §5.1).
   Elle reste en place après le lot L6.
9. Bancs `criterion` : GasLib-135, 582, 4197 réduits aux organes passifs, à froid et à chaud.
10. Sorties : pressions, débits massiques et normaux, vitesses, Reynolds, λ, nombre de Mach,
   avertissements physiques (vitesse > seuil déclaré, Mach > 0,2 : hypothèse du terme cinétique
   négligé discutable).

**Acceptation.**

- V1, à 1e-8 relatif : conduite horizontale ; inclinée (formule en e^s) ; colonne hydrostatique
  à débit nul ; conduite à pressions égales aux deux bouts (débit nul, aucune valeur non finie) ;
  itéré de Newton forcé vers une pression négative (le plancher agit) ; deux conduites en
  série ; deux en parallèle (répartition fermée à λ constant) ; boucle à trois nœuds ; branche
  morte à débit **exactement nul** derrière une vanne ouverte (A-C2) ; conduite en régime
  laminaire ; même conduite maillée en 1, 4, 32 mailles avec `IdealGas` (résultats identiques).
- Loi de frottement : λ contre valeurs tabulées (diagramme de Moody) ; continuité et dérivabilité
  au raccord.
- Propriétés : invariance au renversement d'un arc et à la renumérotation ; bilan de masse à
  1e-10.
- V4 : pandapipes sur GasLib-11, 24, 40, 135 **réduits aux organes passifs**, lois alignées : 0,1 % sur p et ṁ. Règle de réduction, écrite
  dans la fiche de chaque cas : chaque station ou régulateur est retiré et remplacé par une
  pression imposée côté aval et un prélèvement côté amont égal au débit que l'oracle calcule ;
  les tolérances de l'oracle sont resserrées avant comparaison.
- Robustesse : 1000 petits réseaux aléatoires convergent depuis l'initialisation par défaut, ou
  renvoient un statut `IllPosed` justifié.
- Diamètre nul, NaN : rejet à la validation, jamais dans le solveur.
- Maillage : écart entre 1 maille et 32 mailles par conduite avec GERG, mesuré sur GasLib-135 et
  écrit dans la doc (justifie le défaut à une maille, ou le change).
- Performance : cibles du plan §5.3 pour le stationnaire isotherme ; nombre d'itérations de
  Newton à froid ≤ 15 sur les quatre réseaux GasLib passifs.

**Documentation.** `02-pipe.md` (partie stationnaire : équations, lois de frottement et leur
domaine, maillage, ce qui est négligé) ; `07-numerics.md` (inconnues, mise à l'échelle, Newton,
critères, pseudo-transitoire, statuts) ; fiches des cas V1.

---

## L5 — Organes actifs et stations de compression

**But.** Régulateurs, clapets, vannes à Cv, stations complètes, par complémentarité. Traite A-C1,
A-M3, A-M4, A-M13 à A-M18. C'est le lot le plus risqué : le découper en trois demandes de fusion
(5a régulation, 5b machine seule, 5c station et commande).

**5a — Régulation.**

1. `elements/complementarity.rs` : fonctions `ncp_min(a, b)` et projection sur un intervalle,
   génériques sur `Real`, avec facteur d'échelle ; fonction `mode_of(etat)` qui relit le mode
   sur une solution (sortie, plan §4.4).
2. `Regulator` : en service (complémentarité : régulation, grand ouvert, fermé), by-pass forcé
   et fermé forcé comme commandes ; forme projetée pour consigne de débit et débit maximal ;
   perte grand ouvert `Δp_ouvert(ṁ)` **nulle à débit nul** (ADR : règle de conversion des pertes
   constantes GasLib ; vérifier dans la source GasLib la sémantique exacte des états de la vanne
   de régulation, en particulier le sens du débit en by-pass) ; statisme optionnel.
   `CheckValve`, `CvValve` (CEI 60534, formule recopiée de la norme, écoulement critique).
   Chaque organe fournit sa forme équation et sa forme contraintes (plan §4.4).
   Fischer-Burmeister pour la mondialisation, `min` près de la solution (plan §4.4).
   Pour chaque organe : table de vérité écrite dans la doc **avant** le code, et un test par
   région et par frontière (dont les points où deux branches coïncident).
3. Robustesse du Newton semi-lisse : cas d'école où plusieurs organes commutent pendant la
   résolution (départ dans le mauvais mode pour chacun) ; le résultat ne dépend pas du mode de
   départ.
4. Tests :
   - HP 70 bar → 30 km DN700 → régulateur 20 bar → sortie 8 Nm³/s : débit du régulateur =
     demande, pression amont = valeur de la formule de conduite (≈ 70 bar), pas 20 bar (A-C1).
   - Amont insuffisant → mode ouvert, aval = amont.
   - Demande aval négative (retour) → mode fermé.
   - Cascade : régulateur 30 bar puis régulateur de consigne 35 bar → le second est ouvert
     (A-M4).
   - Deux régulateurs en parallèle de consignes différentes : un seul actif.
   - Deux régulateurs en parallèle de **même** consigne : sans statisme, erreur nommée ; avec
     statisme, partage égal du débit.
   - Zone sans demande derrière un régulateur fermé : zone signalée flottante, pas d'échec.
   - Organe dont les deux bouts sont dans le même groupe contracté : débit nul, signalé.
   - `p₂` entre `p₁ − Δp` et `p₁` : l'organe s'ouvre (pas de plage morte).
   - Vanne à Cv : débit contre un calcul à la main en sous-critique et en critique.

**5b — Machine.**

1. `elements/station/thermo.rs` : hauteur, puissance, température de refoulement (plan §4.5),
   avec `κ` et `Z` de l'EOS à l'aspiration (pas de constantes en dur).
2. `turbo.rs` : évaluation des cartes ; la vitesse est une inconnue de l'élément, liée par
   `H_carte(Q₁, n) = H_ad(p₁, p₂)` ; marges au pompage et à l'étouffement (interpolation des
   lignes, pas d'égalité exacte). `κ` = exposant isentropique de l'EOS ; variante exacte par
   enthalpie et entropie en option (plan §4.5).
3. `piston.rs`, `drive.rs` : formules du format GasLib, recopiées de la source ; gaz carburant
   (`ṁ_s = ṁ_e − ṁ_carburant`, l'inconnue est `ṁ_e` ; bilans de nœud adaptés et testés).
4. Tests : un point calculé à la main pour une machine de GasLib-11 (Q₁, n → H, η, P, T₂) ;
   cohérence aller-retour hauteur ↔ taux ; point hors enveloppe détecté avec la limite nommée.

**5c — Station et commande.**

1. Configurations (série, parallèle), pertes de station, refroidisseur, by-pass, clapet.
2. Commande : consigne + limites écrites comme marges, la plus contraignante étant nulle
   (plan §4.4, §4.5). Limites hautes : remplacent la consigne. Limites basses (pompage, vitesse
   minimale) : recyclage si la station en est dotée (débit de recyclage inconnu), sinon statut
   « hors enveloppe ». Consigne sous l'aspiration : by-pass si présent. Arrêt et by-pass forcés
   sont des commandes.
3. Sorties par station et par machine : mode, équation active, point de fonctionnement, marges,
   puissance, gaz carburant.
4. Tests :
   - Station en consigne de refoulement sur une ligne simple : `p₂` = consigne, puissance
     conforme au calcul à la main.
   - Consigne inatteignable (puissance) : la limite de puissance devient active, `p₂` < consigne,
     résultat signalé.
   - Débit inverse impossible (clapet).
   - Consigne inférieure à l'aspiration : by-pass, jamais de laminage à hauteur négative.
   - Débit sous la ligne de pompage : recyclage, ou « hors enveloppe » nommant la limite.
   - Pression d'aspiration minimale atteinte : elle devient l'équation active.
   - Gaz carburant : bilan de masse du réseau fermé en comptant la consommation.
   - Station en parallèle d'un by-pass ouvert : pas de recirculation ; le résultat est by-pass
     ou service selon la consigne, jamais une boucle à 10⁴ Nm³/s (A-H1).
   - GasLib-11, 24, 40, 135 complets avec condition de pression déclarée : convergence et
     enveloppes respectées.
   - GasLib-582 : objectif = **statut honnête** et diagnostic (organes en cause, limites
     actives, pire équation). Consigner le résultat et confirmer ou infirmer A-H1.
5. V4 : GasModels.jl sur GasLib-40 et 135 : un point déclaré faisable par GasModels est rejoué
   en simulation GazFlow avec ses commandes ; les écarts sont expliqués par les différences de
   modèle (GasModels utilise des lois simplifiées : les écrire dans la fiche).

**Documentation.** `03-elements.md` : pour chaque organe, condition de complémentarité,
**table de vérité complète** (régions → mode), hypothèses ; `04-stations.md` : thermodynamique, cartes, entraînement,
gaz carburant, commande et priorité des limites, ce que signifie chaque champ de sortie.
`limitations.md` : ce qui n'est pas modélisé (dynamique de démarrage, anti-pompage, etc.).

---

## L6 — Transitoire d'Euler isotherme

**But.** Vrai modèle hyperbolique sur réseau quelconque, cohérent avec le stationnaire. Traite
A-C4 à A-C7, A-M19 à A-M25.

**Tâches.**

1. `transient/mesh.rs` : maillage par conduite (longueur de maille cible ; au moins 2 points),
   partagé avec le stationnaire.
2. Terme temporel du schéma boîte ajouté à l'équation de maille du lot L4 (plan §4.3), activé
   par `TimeTerm::Implicit` ; un débit par point de maillage. Organes : mêmes équations qu'en
   stationnaire (algébriques). Conduites très courtes : une maille algébrique. Maillage choisi
   pour que le plancher de monotonie (`Δt ≳ Δx/(2c)`, borne exacte recopiée de Kolb, Lang,
   Bales) reste sous le pas minimal utile.
3. `transient/integrator.rs` (plan §5.2) : Euler implicite ; puis BDF2 à pas variable ou
   TR-BDF2 (choix justifié en ADR ; exigences : L-stable, « stiffly accurate », car le système
   est algébro-différentiel). Newton modifié : factorisation conservée entre itérations et entre
   pas, refactorisation sur critère (taux de convergence, rapport de pas, topologie).
4. `transient/step_control.rs` : estimation de l'erreur locale sur les composantes
   différentielles seulement (masse volumique et débit moyens par maille), tolérances absolue et
   relative dans `SolverOptions`, rejet et reprise du pas, plancher de monotonie, rapport de pas
   borné, un pas d'Euler implicite non contrôlé après chaque discontinuité, pas minimal avec
   échec explicite. Tolérance propre à l'équation de continuité (plan §4.3).
5. Conditions aux limites et consignes **en séries temporelles** : interpolation linéaire par
   morceaux ; rampes ; le pas tombe sur les points de rupture.
6. Événements : ouverture et fermeture de vanne (durée de manœuvre), démarrage et arrêt de
   station, changement de consigne. Après un événement : nouvelle contraction si la topologie
   change, redémarrage à l'ordre 1 avec pas réduit. Les organes restent résolus par
   complémentarité à chaque pas ; un changement de mode en cours de pas compte comme
   discontinuité pour le contrôle du pas.
7. État initial : résultat stationnaire sur le même maillage (résidu transitoire nul au premier
   pas à données constantes), ou état fourni (vérifié et signalé s'il n'est pas à l'équilibre).
8. Linepack : `M = Σ A·Δx·(ρ_i + ρ_{i+1})/2` sur **toutes** les conduites, y compris isolées ;
   bilan cumulé rapporté à chaque pas.
9. Séries temporelles quasi stationnaires (`timeseries`) : conservées comme étude distincte,
    clairement nommée ; leur linepack n'est plus présenté comme un bilan.

**Acceptation.**

- Équilibre : 24 h à données constantes depuis l'état stationnaire, dérive < 1e-9 relatif.
- Masse : l'identité discrète du schéma utilisé (plan §4.3) est vérifiée à la tolérance de
  l'équation de continuité (1e-12 relatif par pas) ; en cumulé sur 24 h, dérive inférieure à
  `nombre de pas × tolérance`. Sur conduite, arbre, réseau maillé, avec fermeture de vanne (gaz
  piégé compté). Un test distinct par intégrateur.
- Solution manufacturée : ordre observé en Δx ≥ 1,8 ; en Δt ≥ 0,9 (Euler) et ≥ 1,8 (ordre 2).
- Exactitude stationnaire de la forme p² ajustée : conduite horizontale **et** inclinée,
  `IdealGas`, résultat indépendant de Δx à 1e-10 et égal à la formule fermée.
- Ondes : temps d'arrivée d'une petite perturbation = L/c à la résolution du maillage près ;
  période d'oscillation sans frottement = 4L/c (une extrémité fermée, l'autre à pression
  imposée), avec l'intégrateur d'ordre 2 (Euler implicite amortit l'onde : amortissement
  mesuré et écrit) ; fermeture rapide :
  surpression = ρ·c·Δv (± amortissement numérique quantifié).
- Orientation : résultat inchangé quand on inverse le sens de stockage de n'importe quel arc
  (A-C5) ; arbre à deux pressions imposées correct.
- Cohérence : un transitoire lent (variation sur des heures) reste proche de la suite d'états
  stationnaires ; l'écart décroît quand on ralentit la variation.
- V4 : réseau triangulaire d'Osiadacz et une conduite longue de la littérature, courbes de
  pression et de débit ; TRR154 GasLib-11 rejoué **avec l'EOS et le frottement de TRR154**
  (A-H3) : objectif d'accord quantitatif, seuil fixé dans la fiche après identification du
  modèle source.
- Pas contrôlé : sur un échelon de demande, le pas se réduit puis croît ; l'erreur estimée reste
  sous la tolérance.
- Mode parasite : pas d'oscillation maille à maille de `p` ou `ṁ` après un échelon ; test dédié
  avec critère sur la variation totale. Test complémentaire : en forçant un pas sous le plancher
  de monotonie, l'oscillation apparaît (le plancher est donc le bon), et le contrôleur refuse ce
  pas.
- Inversion du sens d'écoulement et débit nul en cours de transitoire : pas de valeur non finie,
  masse conservée.
- Performance : cibles du plan §5.3 ; nombre de factorisations numériques par pas < 0,3 en
  moyenne sur un scénario lent de 24 h.

**Documentation.** `02-pipe.md` (partie transitoire : équations, terme convectif et quand il
compte, schéma boîte, forme p² et sa justification, propriétés démontrées par quels tests) ;
`07-numerics.md` (intégrateurs, contrôle du pas, événements, rejet de pas) ; fiches V3 et V4 ;
`limitations.md` (régimes non couverts : écoulement proche du sonique, rupture).

---

## L7 — Thermique

**7a — Stationnaire.**

1. `thermal/` : profil de température par conduite (plan §4.6, forme sans division par ṁ),
   mélange enthalpique aux nœuds (injections comprises, référence d'enthalpie commune),
   détente isenthalpique dans les organes de laminage, refoulement et refroidisseur des stations.
2. Résolution du système linéaire amont à débits fixés ; boucle de point fixe avec
   l'hydraulique (critères sur T et p, amortissement, pondération continue des arcs à débit
   presque nul, statut explicite de non-convergence, nombre d'itérations dans le résultat).
3. Données : `T_sol` (par réseau ou par conduite), `U` (GasLib ou déclaré), températures
   d'entrée.

**7b — Transitoire (réalisé après le lot L8b).** Transport de la température avec le gaz et
relaxation vers le sol : la température est portée par les lots du suivi de qualité (L8b), ce
qui évite un second schéma de transport. Inertie thermique du sol hors périmètre (U constant).

**Acceptation.**

- Conduite seule sans effet Joule-Thomson : `T(x) = T_sol + (T_0 − T_sol)·exp(−π·D·U·x/(ṁ·c_p))`
  à 1e-6 (c_p constant).
- Détente d'un régulateur : ΔT contre `h` constant calculé par CoolProp.
- Mélange de deux flux : bilan d'enthalpie fermé à 1e-10.
- Bilan d'énergie global du réseau fermé (entrées, sorties, échange avec le sol, compression).
- Thermique désactivée ⇒ résultats identiques au lot L4/L5 au bit près.
- Convergence du maillage sur un cas avec Joule-Thomson marqué.
- Arc à débit nul et arc dont le sens s'inverse entre deux itérations : le point fixe converge.

**Documentation.** `05-thermal.md` : équations, hypothèses (U constant, sol à température
donnée), couplage et son critère, effet attendu sur les pertes de charge (ordre de grandeur sur
un cas type), ce qui manque (inertie du sol, hydrates).

---

## L8 — Qualité de gaz et énergie

**8a — Stationnaire.** Composition par entrée ; système de mélange amont en débits molaires ;
point fixe avec l'hydraulique (et la thermique) ; grandeurs dérivées par nœud (PCS, Wobbe,
densité relative, H₂) ; nominations en énergie aux sorties.

**8b — Transitoire.** `quality/batches.rs` : file de tranches par conduite en coordonnée de masse
(masse, composition, puis température au lot L7b), alimentée par les flux d'extrémité du schéma
boîte (la masse des lots égale le linepack de la conduite, test à l'appui), mélange parfait aux nœuds, fusion des tranches voisines
quasi identiques (critère documenté). Inversion du sens d'écoulement gérée.

**Acceptation.**

- Mélange de deux entrées dans un Y : composition et PCS aval contre calcul à la main.
- Réseau maillé : bilan par constituant fermé à 1e-10.
- Transitoire : un front de composition arrive en `∫ v dt = L` ; pas d'étalement numérique (la
  largeur du front reste celle de l'entrée) ; masse de chaque constituant conservée.
- Inversion du débit en cours de transit : front restitué.
- Nomination en énergie : débit volumique ajusté quand le PCS local change ; énergie livrée =
  nomination.
- Injection de H₂ sur une entrée : fraction H₂ et Wobbe à chaque sortie ; pertes de charge
  recalculées avec la composition locale.
- Composition uniforme ⇒ résultats identiques au cas sans suivi de qualité.

**Documentation.** `06-quality-energy.md` : modèle de mélange, suivi par lots et sa règle de
fusion, références de pouvoir calorifique, nominations en énergie, limites (pas de diffusion
axiale, mélange parfait aux nœuds).

---

## L9 — NoVa, N-1, capacité

**But.** Refaire les études sur le noyau. Traite A-C9, A-C10, A-M12, A-M27 à A-M29.

**Tâches.**

1. `nova/nlp.rs` : formulation du plan §4.8 construite sur l'assemblage (mêmes équations),
   commandes en variables bornées, phases 1 et 2. IPOPT avec jacobienne **et hessien exacts**
   (duaux vectoriels d'ordre 2, assemblage par élément) ; mise à l'échelle ; structure creuse fournie
   une fois ; plusieurs départs déterministes (graine dans les options), le premier étant la
   solution de simulation à commandes par défaut.
2. Organes : commandes libres ⇒ domaines de fonctionnement à la place des consignes (plan
   §4.8), fournis par la forme contraintes de chaque organe ; consignes déduites du point. Les
   complémentarités restantes (clapets) sont relaxées (`a ≥ 0`, `b ≥ 0`, `a·b ≤ τ`), τ réduit
   par paliers jusqu'à une valeur finale fixée par rapport à la tolérance d'acceptation ; le
   vérificateur (tâche 3) juge avec les équations exactes.
   Les états réellement discrets sont fixés par scénario ; `nova/enumerate.rs` parcourt un
   ensemble borné de combinaisons (décisions `.cdf`, configurations de station) et s'arrête au
   premier point faisable vérifié.
3. `nova/verify.rs` : vérificateur indépendant en deux temps (plan §4.8). Entrée : un point et
   ses commandes. (1) Simulation du noyau avec ces commandes, démarrée du point ; la condition
   de pression est posée sur une frontière désignée, dont le débit calculé doit retrouver le
   débit nominé à la tolérance déclarée. (2) Contrôle de toutes les bornes et enveloppes sur le
   résultat. Seul ce vérificateur produit `Feasible`.
4. Verdict et rapport : par frontière, débit nominé et débit honoré ; nœuds à pression imposée
   et leur débit ; bornes actives ; marges ; pour `NotFound`, le meilleur point de phase 1 et les
   bornes les plus violées, présentés comme **indices**, pas comme causes établies.
5. Capacité par sortie : recherche sur la fraction de débit, chaque évaluation étant un NoVa
   complet vérifié ; l'hypothèse de monotonie est énoncée et un contrôle la teste.
6. N-1 : contingences = toute conduite, vanne, régulateur, station, machine d'une station,
   entrée. Chaque cas est un NoVa (commandes réajustables) ou une simulation à commandes figées,
   au choix de l'utilisateur, le mode étant écrit dans le résultat. Îlotage détecté et rapporté
   comme tel. Toutes les bornes contrôlées (hautes et basses). Parallélisme sans état partagé ;
   résultats identiques quel que soit le nombre de fils.
7. (Fait au 24 décembre 2026 : `scripts/nova/nova_pyomo.py` n'existe plus dans le dépôt.) Supprimer `scripts/nova/nova_pyomo.py` ou le réécrire sur le format `validation-case/v1` avec
   la loi de conduite v2, comme second modèle indépendant (à décider selon l'apport de
   GasModels.jl).

**Acceptation.**

- Cas d'école à solution connue : ligne avec station, la nomination tient si et seulement si la
  consigne dépasse un seuil calculable ; NoVa trouve le seuil.
- Un point `Feasible` rejoué en simulation donne les mêmes pressions à 1e-6 et aucune borne
  violée.
- GasLib-11 : les deux nominations de la démonstration reçoivent un verdict qui ne dépend plus
  d'une ancre arbitraire.
- GasLib-40, 135 : accord de faisabilité avec GasModels.jl sur les nominations fournies, ou
  écart expliqué.
- GasLib-582 `mild_618` : verdict **réétabli** avec la loi v2 ; quel qu'il soit, il est écrit
  avec son niveau de preuve.
- N-1 déterministe ; un cas qui îlote une sortie est « îloté », pas « non convergé ».

**Documentation.** `08-nova.md` : formulation, variables de commande, sens exact de chaque
verdict, ce que le vérificateur garantit, ce qu'une recherche locale ne peut pas conclure ;
guide d'interprétation du rapport ; `docs/personas/ingenieur-reseau.md` mis à jour.

---

## L10 — Calibration

**But.** Remettre d'aplomb sans élargir le périmètre. Traite A-M30.

**Tâches.** Paramètres : rendement de conduite ou rugosité par groupe de conduites, en
logarithme, bornés. Mesures avec unité, type (absolue ou relative), horodatage et écart-type
obligatoires ; plusieurs instants ajustés ensemble (un état stationnaire par instant, ou un
transitoire). Résidus normalisés par l'écart-type. Jacobienne par les sensibilités du noyau
(dérivées exactes), pas par différences finies. Sorties : paramètres, covariance, intervalles de
confiance, conditionnement, statistiques **séparées** pour pressions et débits, avertissement
d'identifiabilité quand il y a moins de mesures indépendantes que de paramètres. Lignes rejetées
listées, jamais ignorées en silence.

**Acceptation.** Expérience jumelle : mesures synthétiques générées par le noyau avec des
rugosités connues et un bruit connu ; les paramètres sont retrouvés dans leur intervalle de
confiance ; un cas non identifiable est signalé.

**Documentation.** `docs/science/model/09-calibration.md` : fonction objectif, hypothèses
statistiques, lecture des intervalles, limites.

---

## L11 — API v2, exports v2, front, Workproba

**Tâches.**

1. Contrat : `docs/contracts/openapi-v2.yaml` écrit **avant** le code (peut démarrer après L4).
   Principes : toute requête de calcul porte `model_options` et `solver_options` (ou un
   préréglage nommé, développé dans la réponse) ; toute réponse porte `status`, `model_stamp`,
   unités et conditions de référence explicites ; pressions absolues avec un champ qui le dit ;
   débits en kg/s **et** en volume normal avec sa référence ; énergie quand la qualité est
   active.
2. Routes v2 : simulation stationnaire, transitoire (HTTP et WebSocket), NoVa (validation,
   capacité, comparaison), N-1, calibration, réseau (lecture, édition, import), exports.
   `/api/compressor/map-mode` et tout réglage global mutable disparaissent : les options sont
   par requête.
3. Exports `gazflow-export/v2` : mêmes principes ; les exports v1 existants restent lisibles et
   sont marqués « modèle 0.x, non comparable ».
4. Front : types TypeScript générés depuis l'OpenAPI ; affichage du statut, du mode de chaque
   organe, de l'équation active et des marges des stations, de la température et de la qualité
   quand elles sont calculées ; saisie obligatoire de la condition de pression pour une
   simulation ; lecteur transitoire branché sur le nouveau flux. La démonstration GasLib-11
   (jour / pointe) est refaite sur NoVa v2.
5. Workproba : adapter le client au contrat v2 (verdict compact, `run_id`, estampille).
6. Bascule : `/api` v1 retiré quand le front et Workproba sont sur v2.

**Acceptation.** Tests d'intégration sur chaque route ; test de contrat (réponses conformes à
l'OpenAPI) ; tests front ; parcours de démonstration rejoué de bout en bout dans le navigateur.

**Documentation.** `docs/architecture/api-v2.md`, `export-contract.md` v2, guide de migration
v1 → v2 (champs renommés, unités, changements de sens), `README.md` (interface, cas d'usage),
`docs/quickstart.md`, `docs/personas/ingenieur-reseau.md` §8.

---

## L12 — Suppression de l'ancien noyau, performance, clôture

**Tâches.**

1. Supprimer `gazflow-legacy`, `compressor_diag`, `generate_gaslib11_reference`, la référence
   interne GasLib-11, les 87 variables d'environnement, `presets.rs` par nombre de nœuds (absent de l'arbre au 24 décembre 2026), les
   scripts de bench associés.
2. Performance : toutes les cibles du plan §5.3 mesurées sur réseaux **complets** et écrites
   dans `07-numerics.md` avec la machine de mesure ; profil (`perf`, `flamegraph`) des cas hors
   cible ; pistes restantes consignées (méthodes de Rosenbrock, solveur spécialisé).
3. Clôture documentaire :
   - `docs/archive/v1/` : anciens `equations.md`, `validation.md`, plans, diagnostics 582, avec
     bandeau.
   - `limitations.md` réécrit pour le seul noyau v2.
   - `docs/science/README.md` : index à jour ; matrice de validation régénérée, sans cas rouge
     non expliqué.
   - `audit-2026-12.md` : chaque constat porte « corrigé par Lx (test …) » ou « caduc ».
   - `README.md` : « ce que fait GazFlow », « ce que GazFlow n'est pas », tableau comparatif avec
     un simulateur de classe SIMONE mis à jour (audit §7), sans surpromesse.
   - Relecture croisée : chaque équation de `docs/science/model/` est retrouvée dans le code au
     chemin indiqué, avec la même notation.

**Acceptation.** `grep -r GAZFLOW_ back/crates/gazflow-core` vide ; plus aucun test `#[ignore]`
sans raison datée ; matrice de validation complète ; version 1.0.0-rc.

---

## 2. Correspondance constats → lots

| Constats | Lot |
|---|---|
| A-C3 (provisoire), A-C9 (doc), A-M24 (assert), écarts doc | L0 |
| A-C8, A-M8, A-M9, A-M10 | L2 |
| A-M2, A-M7, A-M11, A-M12 (données), A-M16, A-H2 | L3 |
| A-C2, A-M1, A-M5, A-M6, A-M26, A-C3 (définitif), A-M31 | L1, L4 |
| A-C1, A-M3, A-M4, A-M13, A-M14, A-M15, A-M17, A-M18, A-H1 | L5 |
| A-C4, A-C5, A-C6, A-C7, A-M19 à A-M25, A-H3 | L6 |
| A-C10, A-M12 (verdict), A-M27, A-M28, A-M29 | L9 |
| A-M30 | L10 |

## 3. Suivi

Les liens identifient les révisions de chaque lot intégrées dans la version candidate. Les mesures de la version candidate figurent au [chapitre 07](../science/model/07-numerics.md#budget-d14-sur-les-réseaux-complets).

| Lot | Statut | Révision du lot | Date | Remarques |
|---|---|---|---|---|
| L0 | validé en CI | [18dab6a](https://github.com/Improba/gazflow/commit/18dab6a01e84bd36619be52df5066b7b0e87c668) | 2026-12-04 | Sentinelles de convergence et TRR154 reproduites avant correction. [CI verte sur 18dab6a](https://github.com/Improba/gazflow/actions/runs/47318024133). |
| L1 | validé en CI | [cb692f2](https://github.com/Improba/gazflow/commit/cb692f29769b01bdc22e821039869bdf631a9b93) | 2026-12-04 | Workspace, contrats du noyau, AD locale et LU creuse. |
| LV | infrastructure validée en CI, lot continu | [715eace](https://github.com/Improba/gazflow/commit/715eace14ea76d104eab3c57c4906a20396b6551) | 2026-12-04 | Sept cas analytiques, oracles HEOS, pandapipes, GasModels et morgen reproduits. Couverture TRR154 et Osiadacz détaillée dans les [références transitoires](../science/validation/transient/README.md). |
| L2 | oracles vérifiés, budget thermique partiellement atteint | [3e7e0c6](https://github.com/Improba/gazflow/commit/3e7e0c6f98476fcea70a85fe098a488b6e0876ce) | 2026-12-04 | Références GERG, ISO et viscosité vérifiées. Cible D14 pour Z et ses dérivées atteinte en pression seule, en bicubique et sur les trois configurations locales isothermes mesurées. En thermique multisource, les splines locales sont calibrées et accélèrent les appels mesurés. D14 reste non confirmé en binaire et hors cible en ternaire. |
| L3 | validé en CI | [0c54f89](https://github.com/Improba/gazflow/commit/0c54f8937e10b46e53d9bdd47c501d35f5f67c4b) | 2026-12-04 | Réseau typé, lecteurs stricts, six jeux GasLib épinglés et pont `validation-case/v1`. |
| L4 | validé en CI | [4acdaa4](https://github.com/Improba/gazflow/commit/4acdaa438f90e9e986b19411b6b443338630c5f8) | 2026-12-04 | Dix cas analytiques, quatre réseaux de comparaison pandapipes, mille réseaux synthétiques de robustesse et [rapport de mutation](../science/validation/mutations/l4-pipe.md). Sur [GasLib-4197 passif](../science/validation/benchmarks/gaslib4197-passive/README.md), quatre itérations à froid et deux à chaud. Sur huit cœurs, 76,1 / 42,0 ms en GERG direct et 46,9 / 37,0 ms en table. Le scénario initial reste testé pour incompatibilité de pression. |
| L5a | validé en CI | [57fc9fe](https://github.com/Improba/gazflow/commit/57fc9fe82d68ded9fd9b112fd153f3b99dd5a584) | 2026-12-05 | 21 essais réseau, dont départs dans des modes incorrects, zones flottantes et partages indéterminés. |
| L5b | validé en CI | [99df2d1](https://github.com/Improba/gazflow/commit/99df2d15528a76918822e2f8b12164d85b5391b2) | 2026-12-05 | Point GasLib-11, modèle à l’aspiration et variante exacte par inversion de l’entropie et de l’enthalpie du GERG. |
| L5c | validé en CI | [122520b](https://github.com/Improba/gazflow/commit/122520b10e2f4ec9a5b316ca61f4f70e4513a21b) | 2026-12-05 | [Études en compression 11 et 24](../science/validation/stations/service.md), [comparaison GasModels 40 et 135](../science/validation/stations/README.md). [Contre-épreuve GasLib-582](../science/validation/diagnostics/compressor-bypass-582/README.md). |
| L6 | CI verte, qualification ouverte | [bfc1b37](https://github.com/Improba/gazflow/commit/bfc1b37c3c900c67d6dc9c650c0e32515eab9be8) | 2026-12-05 | Sur GasLib-135 complet, 2 factorisations pour 288 pas acceptés. Le temps de 24 h simulées reste hors cible. [Mesures sur réseaux complets](../science/model/07-numerics.md#budget-d14-sur-les-réseaux-complets). [Portée de Cha09, TRR154 et Osiadacz](../science/validation/transient/README.md). |
| L7a | validé en CI | [7450b68](https://github.com/Improba/gazflow/commit/7450b6881e9c5f7fa10c71a38fdea7724d747854) | 2026-12-05 | [Couplage enthalpie et hydraulique](../science/model/05-thermal.md), détente contre CoolProp, changement de sens et bilan des stations. |
| L7b | validé en CI | [8434ddc](https://github.com/Improba/gazflow/commit/8434ddcb1d30e17b42f3e4c60aefe0bce8bdb8f0) | 2026-12-05 | Transitoire thermique validé en CI avec les tests, les mutations et la construction Docker. |
| L8a | validé en CI | [6195411](https://github.com/Improba/gazflow/commit/6195411ed39e94b2ca44c68c3e7c085a8d531a27) | 2026-12-05 | [Mélange, références de comptage et nominations en énergie](../science/model/06-quality-energy.md). |
| L8b | validé en CI | [1a5463b](https://github.com/Improba/gazflow/commit/1a5463b25e32b605fbda620a523c9ed29d0881d7) | 2026-12-05 | Tranches en coordonnée de masse, bilan molaire, EOS décalée, reprise et calendrier de recettes. Onze essais qualité et quinze régressions hydrauliques réussis dans Docker. |
| L9 | validé en CI | [ba934b5](https://github.com/Improba/gazflow/commit/ba934b58eabae47231e369fef0a68c94609499c8) | 2026-12-05 | NLP IPOPT, rejeu, capacité par sortie et indisponibilités contrôlés localement. [Nominations complètes et comparaison indépendante](../science/validation/nominations/) sur 11, 40, 135 et 582 nœuds. |
| L10 | validé en CI | [9badc9d](https://github.com/Improba/gazflow/commit/9badc9dfc8f5ff8fc5fae77679a39f3acb9383ac) | 2026-12-05 | [Expérience jumelle, rang et efficacité](../science/model/09-calibration.md#validation) |
| L11 | bascule et contrats validés, performance suivie en L12 | [103ccde](https://github.com/Improba/gazflow/commit/103ccde0cc0b05c689e34db92bbba8c4cf47d232) | 2026-12-05 | Routes et archives v2 validées avec et sans IPOPT. Jour et pointe rejoués dans Chrome, tous deux sans point vérifié. Transitoire thermique et qualité vérifié via WebSocket, contrat Workproba validé sur HTTP. Le binaire conserve la sonde `/api/health`. Les tests Docker, la validation et les mutations passent en CI. Sur le banc différentiel L11, les lectures de cache de composition binaire et ternaire ont dépassé le seuil de 20 %. |
| L12 | version candidate retenue avec les réserves L2, L6 et D14 | [8512eb9](https://github.com/Improba/gazflow/commit/8512eb91b180aa1d8eaf5514557c12519aaa3313) | 2026-12-05 | Moteur historique retiré, trois crates à 1.0.0-rc. Vingt-quatre cas validés et une comparaison intermodèles entièrement quantifiée. [Matrice](../science/validation/README.md), [bancs sur réseaux complets](../science/validation/benchmarks/d14-full-networks/README.md). |

**Complément L11 du 15 décembre 2026.** Les [sorties transitoires à la demande](../architecture/api-v2.md#transitoire-http-et-websocket) du lot 2A sont disponibles en HTTP, WebSocket, archive et dans l’interface. Le mode complet reste le défaut.

## 4. Revue de conformité du 5 décembre 2026

Relecture du noyau contre ce plan après la clôture de L12. Aucune erreur de formule, de signe ou d'unité relevée. Corrections intégrées :

| Lot | Correction | Vérification |
|---|---|---|
| L4 | Newton ne déclare plus la convergence sans avoir calculé une direction. Perte fixe régularisée, nulle à débit nul et indépendante de l'orientation de l'arc. Avertissements de vitesse et de Mach évalués à l'extrémité basse pression. Avertissement nommé quand une pression publiée sort de la plage de la table EOS. | `parallel_laminar_split_follows_the_fourth_power_of_the_diameter`, `fixed_loss_antenna_without_demand_is_orientation_invariant`, `mach_warning_uses_the_low_pressure_end_of_the_cell`, `pressures_outside_the_eos_table_range_are_named_in_the_warnings` |
| L5c | Commande de station écrite en complémentarité avec le débit livré : débit inverse exclu, fermeture par la loi quand aucune limite de port ne s'annule à débit positif, entraînement arrêté à puissance nulle. | Essais de fermeture de `steady_l5c` et table de vérité de `station_law` |
| L6, L7b | Fusion des tranches thermiques selon la tolérance de température du pas, à masse, moles et enthalpie conservées. Dépassement de TR-BDF2 derrière un front raide mesuré. | `weak_ground_exchange_keeps_the_parcel_count_bounded`, `tr_bdf2_closure_front_overshoot_is_measured_and_bounded` |
| L9 | Paliers de relaxation décroissants, produits jugés contre leur palier. Différentiel maximal des vannes fermées contraint dans le NLP. Consignes distinctes pour des régulateurs en parallèle. Alternatives portant sur l'ouvrage indisponible écartées. Îlotage qualifié en N-1 à commandes figées. | `nova_nlp`, `nova_verify`, essais `api_v2` avec IPOPT |
| L11, L12 | Modules du moteur 0.2.x retirés de `gazflow-io`. Empreinte du stationnaire étendue au gaz, à la température et au maillage. Lecture d'archive hors de l'exécuteur. Estampille de repli de NoVa alignée sur la table configurée. | Essais `gazflow-io` et `api_v2` |

### Écarts ouverts au 6 décembre 2026

Ces écarts au plan restent ouverts après la campagne d’amélioration (section 5). Ils sont décrits dans [les limites](../science/limitations.md) et les fiches de modèle.

- §5.1, équilibrage des lignes et des colonnes : les lignes de conduite sont rapportées à une pression de référence globale.
- §5.2, remontée d'ordre après une discontinuité : un seul pas d'Euler précède la reprise de TR-BDF2, dont le plancher de monotonie ne garantit pas l'absence de dépassement. Le lot B3, qui devait traiter ce point, n'est pas commencé.
- L6 tâche 2, règle de maillage : l'API v2 déduit une longueur de maille par défaut (`Δx = 2·c·f·Δt`, 1 000 mailles au plus par conduite), mais le noyau garde une maille par conduite sans valeur fournie. Au-delà de la borne de mailles, l'étude peut encore échouer par « cannot fit a step ».
- L6 et D14, budget du transitoire : 24 h de GasLib-135 au pas maximal de 300 s prennent environ 11,5 s pour une cible de 2 s. L'estimateur embarqué reste une option et le doublement de pas reste le défaut (lot B1 non abouti).
- L9, tolérance des enveloppes au rejeu : le NLP vise au plus la tolérance relative du solveur, que le rejeu applique ; elle reste absente des tolérances déclarées (`Tolerance`).
- L9, nominations publiées : GasLib-582 (`mild_618`) et GasLib-135 restent `not_found`. Sur 582, les 76 combinaisons publiées sont jugées avec une raison nommée. Le premier étage mixte (MILP) proposé pour le choix des décisions discrètes reste une décision d’architecture non prise ; le classement actuel ordonne les essais sans relaxation convexe (lot A6 partiel).
- L5c, configuration mixte de la station 5 de GasLib-582 (`config_3`, un piston et un turbo-compresseur sur deux arbres dans le même étage) : la répartition entre les deux arbres garde un degré de liberté. Le calcul direct exige une vitesse imposée sur l’un des arbres, et NoVa ne la calcule pas encore.
- L5a, régulateur fermé seule alimentation d'un nœud sans stockage : corrigé en décembre 2026. La zone fermée sans stockage garde sa pression du début de pas (limite à volume nul), et une zone qui porte un soutirage passe par la continuation pseudo-transitoire. Le test `closed_regulator_feeding_a_zone_without_storage_holds_its_pressure_then_reopens` remplace l'ancien constat de singularité. Le défaut des pertes terminales fixes (pente `ξ/ε`) est corrigé par le lot 1B du plan de parité SIMONE : la perte est constante sur la branche en service.
- L6/L7, stockage à relaxation thermique (loi par défaut depuis le 24 décembre 2026) : la voie sans EOS lit des lignes thermiques de la table tous les 1 K jusqu'à 6 K, sous 5·10⁻⁹ de ρ ([fiche](../science/model/02-pipe.md#stockage-à-relaxation-thermique)). Avec `thermal` (25 décembre 2026), l'étage hydraulique suit la même relaxation avec l'échange du modèle thermique de l'étude (`τ = ρ c_p D/(4U)` vers le sol, ou film radial vers la paroi), à partir des lots déplacés sans travail ni échange ; le repli isotherme et la normalisation de l'estampille sont supprimés, `isothermal` explicite garde l'ancien comportement. Remplissage adiabatique exact : 25 Pa à 15 s (125 Pa auparavant), refroidissement à volume constant : 9,3·10⁻⁵ K (7,3·10⁻⁴ K), ordre deux ; écart de masse volumique au départ du pas suivant de 6·10⁻⁶ à 3 s contre 1,6·10⁻³ en isotherme ([thermique couplée](../science/model/02-pipe.md#thermique-couplée)). Fiches recalculées avec la relaxation le 25 décembre 2026 : C03, C04, couplage56 (thermique couplée), B02, B03, B04, matin55 et estime56 (stock de clôture jugé à la température de référence et par son enjeu face à la marge de décision, choix confirmé) ; les autres fiches transitoires et de planification portent une note datée de calcul en stockage isotherme. Relecture du 25 décembre 2026 : un dossier d'étude antérieur sans loi de stockage était rejoué avec la relaxation ; il l'est désormais en isotherme, et le dossier nomme toujours sa loi.
- L6, GasLib-582 sur 24 h à pas imposé (`gaslib582_day_imposed_step_integrates_without_stopping`) : défaut cumulé de bilan de 1,51·10⁻⁷ kg avec la relaxation par défaut (3,0·10⁻⁸ kg en isotherme, 2,16·10⁻⁷ kg avec la forme exacte, 6,9·10⁻⁹ kg en adiabatique), chaque pas sous 5,5 ε du stock de 4,7·10⁷ kg. Le seuil absolu de 10⁻⁷ kg (10 ε du stock) était plus serré que la marche aléatoire de l'arrondi sur 288 pas ; l'essai est désormais borné par le plafond relatif de `transient_mass_carry` (4·10⁻¹⁴ du stock, 1,9·10⁻⁶ kg ici), décision du 25 décembre 2026.
- Fermeture des stations sur inversion de pression (lot A9) : la détection d’une suite de modes qui se répète n’a pas de test.
- C1, GasLib-4197 : le réseau ne publie aucune composition. Les sources sont transportées comme pseudo-constituants (grandeurs globales) et le réseau complet de `hot_2476` converge sous des hypothèses d'étude déclarées (commandes « tout ouvert », pression de référence à la borne haute publiée, gaz des injections hors sources repris de la source la plus proche : `QualityInput::injection_gas`, `gazflow_io::v2::gaslib::study`, test `steady_gaslib4197_global`) ; 698 pressions sur 4 197 dépassent leur borne publiée. Restent des commandes et un gaz d'injection qualifiés, et la base de densité si des compositions sont fournies.

### Historique des écarts et relevés datés

Les relevés ci-dessous sont conservés tels qu’ils ont été écrits. Ils décrivent des états antérieurs ou intermédiaires de la campagne du 6 décembre ; l’état courant figure dans la liste ci-dessus et dans la section 5.

Écarts fermés pendant la campagne :

- L9, démo de pointe GasLib-11 : le dépassement d'indice de `assembly/system/nlp.rs` est corrigé (la marge de puissance d'un entraînement arrêté au point de départ est désormais toujours présente dans le bloc de la station ; une erreur typée remplace tout dépassement). La démo de pointe conserve son point vérifié (`feasible`) avec `entry01` comme avec `entry02`. La démo du jour reste `feasible` avec les deux ancres (deux stations en by-pass forcé).
- L11, démos du front (15 décembre 2026). La page d’étude lit les stations dans `network.edges` et propose la commande publiée et le by-pass forcé de chacune (quatre configurations). Le test HTTP avec IPOPT vérifie les deux démos GasLib-11 avec G20, les deux stations en by-pass le jour et en service en pointe. Le gaz H par défaut reste vérifié le jour. Le rejeu sans coordonnées complètes s’ouvre sur le schéma. [Parcours de démonstration](../quickstart.md#4-valider-une-nomination)

#### Relevés antérieurs à la campagne d’amélioration du 6 décembre

Suite du 6 décembre 2026 (NoVa sur GasLib-582 et 135). Journal `attempts` : 582 avec la première topologie échoue à l'assemblage du NLP en 2 s (`valve_1` ouverte court-circuite `compressorStation_1` : « active station ports take the same pressure in a contracted group »). La topologie reconfigurée (`valve_1`, `valve_9`, `valve_10`, `valve_20`, `valve_25` fermées) atteint IPOPT : à 160 itérations, statut -1 (maximum d'itérations, somme 118) ; à 2 000, statut 0 vers un point localement infaisable (somme 2,41, 2,14 avec la station 5 en by-pass, 2,13 arrêtée). Violations dominantes : pression minimale nominée de `sink_122` (0,33), débits maximaux de sources, `innode_3`, `controlValve_9`. 135 : une configuration, statut 0, somme 0,103 portant sur les bornes de débit nominées, en accord avec GasModels. Aucun point n'atteint le rejeu, donc ni les stations en parallèle ni l'ordre d'énumération (premier mélange avant « toutes en by-pass » : l'odomètre varie d'abord la dernière station) ne sont en cause pour ces deux jeux. Corrections faites : commandes de rejeu à partage de débit pour des stations en parallèle (sans elles le rejeu refuse le point, `replay_flow_error` sur chaque station) et statut `ill_posed` nommant ces stations à l'échec de factorisation du stationnaire. Non faite : le diagnostic de zone sans référence de pression (dépend de l'itéré). Statut final : 582 et 135 `not_found`.

Transitoire GasLib-135, suite du 6 décembre 2026 (poste partagé, 8 fils, 1 728 étages) : le post-traitement complet limité au dernier étage de l'état publié ramène 12,6 à 13,3 s à 11,2 à 11,7 s, résultats identiques au bit près (`transient_reference` inchangé). L'estimateur d'erreur embarqué de TR-BDF2, ajouté en option (`step_control.error_estimator`, défaut `step_doubling`), donne 3,5 s (580 étages, zéro rejet, écart maximal 0,7 % de la tolérance) ; il reste en option faute de robustesse au plancher de Courant sur le réseau de `transient_reference` (voir [07-numerics](../science/model/07-numerics.md)). Budget D14 (< 2 s) toujours dépassé au pas maximal de 300 s du banc, tenu à 1,77 s (doublement de pas) avec un pas maximal de 1 800 s.

Transitoire GasLib-135 du 6 décembre 2026 (poste calme, 8 fils) : 20,8 s avant, 11,3 à 11,8 s après réemploi de la structure du système entre étages et évaluation parallèle ordonnée, résultats identiques au bit près ; l'ancienne valeur d'environ 80 s venait d'un poste chargé ; le post-traitement est ensuite limité à l'état publié (gain d'environ 10 %, mesuré sur poste partagé) ; reste le coût de Newton. Avec l'estimateur embarqué en option : 580 étages au lieu de 1 728, 3,5 s. Budget de 2 s non tenu dans le mode par défaut au pas maximal de 300 s.

Suite du 6 décembre 2026 (décisions `.cdf` et combustible dans NoVa) : l'exemple `nominated_study` lit le `.cdf` de GasLib-582 et en fait des groupes d'alternatives (76 combinaisons, journal `attempts` avec `choices`) ; l'option `FuelAllowance::AnchorCoversFuel` borne l'ancre par `nomination ≤ débit ≤ nomination + combustible` dans le NLP et le rejeu (défaut `fixed` ; GasLib-11 jour et pointe inchangés ; non exposée par l'API serveur, dont seul le contrat porte `choices`). 582 `mild_618` : `not_found`, meilleure somme 1,348 (2,41 avant) avec 4 décisions assemblables sur 76 ; 135 : `not_found`, 0,0794 (0,1034 avant). Restent le mode actif des régulateurs à perte fixe GasLib (21 régulateurs imposés en by-pass), le premier étage discret et une configuration mixte de stations pour 135. [Étude](../science/validation/diagnostics/gaslib582-nomination-feasibility/README.md)

## 5. Campagne d’amélioration du 6 décembre 2026

Les travaux suivent le [plan d’amélioration](plan-ameliorations-2026-12.md). Le tableau ci-dessous décrit l’état du dépôt après la campagne.

| Lots | État technique |
|---|---|
| A1, A2 | Les régulateurs GasLib actifs acceptent leurs pertes terminales publiées. NoVa traite les composantes isolées selon leur bilan et documente les références de rejeu. À budget identique sur `mild_618`, le nombre de phases 1 calculées passe de 4 à 16 après A1, puis à 52 après A2. |
| A3, A4 | Le partage entre stations du réseau suit leurs poids et les stations effectivement en régulation. Les alternatives respectent les modes du `.cdf` et les configurations du `.cs`. La configuration interne mixte de la station 5 de GasLib-582 garde un degré de liberté entre deux arbres différents. [Modèle de station](../science/model/04-station-control.md) Le correctif est estimé à deux ou trois jours : une préparation dédiée au NLP conserverait le degré de vitesse libre, les bilans et les contraintes de chaque compresseur, déclarerait dans `fixed_machine_speed_per_s` la vitesse calculée sur l'un des deux arbres, et le solveur direct rejouerait cette commande avec la consigne de station en contrôlant indépendamment la répartition et les deux enveloppes. Les essais couvriraient une station synthétique à machines dissemblables et la configuration publiée. |
| A5, A6 | Le filtre de bilan et le score de pression organisent les essais. Sur GasLib-11, les démos jour et pointe sont vérifiées dès le premier essai non linéaire avec les deux ancres. Sur `mild_618`, les 76 combinaisons publiées sont examinées. Les filtres en écartent 70, cinq passent en phase 1 et une reste bloquée à l’assemblage. Le filtre n’est qu’une condition nécessaire ; sa coupe sur `d3`/`d1_4` a été vérifiée par dualité (déficit de 8,555 kg/s). Le score ordonne les essais sans être une relaxation convexe : A6 n’est que partiellement réalisé. [Banc NoVa](../science/validation/nominations/README.md) |
| A7, A8, A9 | L’API et le front publient le combustible et le journal. Le stationnaire nomme la zone en demande qui perd sa référence et traite l’inversion de pression des stations sous consigne d’aspiration, de débit ou de vitesse. La détection d’une suite de modes qui se répète n’a pas de test. |
| B1, B3 | Correction d’arrondi du raccord de pas intégrée. Un prototype de filtre de raideur a été essayé puis retiré : il n'est pas dans le dépôt, et ses chiffres (11 rejets contre 4 au scénario serré) ne sont pas reproductibles depuis le dépôt. Le lot B1 reste donc ouvert et B3 n'est pas commencé. Le doublement reste le défaut et la reprise progressive après discontinuité est différée. |
| B2 | Réemploi du résidu entre Newton et sa recherche linéaire. Sur GasLib-135 (D14, 24 h, pas maximal de 300 s, 8 fils Rayon), la médiane de trois passages est de 11,492 s contre 12,217 s avant réemploi, avec 1 728 étages et la même trajectoire bit à bit. Une série intégrée antérieure avait donné 11,744 s ; les deux séries ne sont pas confondues, et la valeur de référence est celle de la fiche de mesures. La cible de 2 s reste ouverte. [Mesures](../science/model/07-numerics.md) |
| C1 | Lot incomplet. Les nominations volumiques sont utilisables avec les compositions sources et pressions imposées de l’étude. GasLib-4197 est calculable de bout en bout sous des hypothèses d'étude déclarées (voir C1 des écarts) mais hors des bornes de pression publiées en 698 nœuds ; avec des compositions fournies les sources gardent la `normDensity` GasLib tandis que les sorties prennent la masse volumique EOS, deux bases qui peuvent diverger. Commandes, pressions et enveloppes volumiques restent à qualifier. |
| C2 | L’option convective du stationnaire aligne l’initialisation de l’API transitoire sur la même loi de conduite. [Loi de conduite](../science/model/02-pipe.md) |

Sur GasLib-582, `mild_618`, `mild_2` et `cold_5` restent à `not_found`. Le journal de `cold_5` couvre toutes les décisions publiées sans blocage d’assemblage. Le scénario de référence `mild_618` garde un blocage avec les décisions publiées et 12 dans la recherche élargie, qui a atteint son budget. Le premier étage mixte proposé dans le plan demeure une décision d’architecture. [Résultats des nominations](../science/validation/nominations/README.md#rejeu-du-6-décembre-2026)
