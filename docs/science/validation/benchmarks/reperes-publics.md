# Jusqu’où la comparaison publique avec SIMONE est-elle possible ?

État du 20 décembre 2026. Le [registre des usages](../../../plans/plan-implementation-simone.md#registre-des-23-usages)
décrit les tâches que l’ingénieur doit pouvoir reprendre. Une fonction
annoncée, un test numérique et une mesure industrielle répondent à trois
questions différentes. Aucune des sources examinées ne donne simultanément
les entrées, la version de SIMONE, les tolérances, les résultats numériques,
le matériel et le temps de calcul pour un cas identique de GazFlow.

Une comparaison numérique directe est possible sur [les courbes attribuées
à SIMONE](../transient/osiadacz_triangle/simone.md) par Pambour et ses
coauteurs. Dans le cas principal, l’écart maximal est de 0,0583 bar aux
deux sorties et de 0,787 Sm³/s à l’entrée. Le stock diffère jusqu’à 1,13 %.
La version, les fermetures exactes et le temps de calcul de SIMONE restent
inconnus.

Les [annexes de Kuzyaka et al.](https://doi.org/10.1016/j.nxener.2026.100629)
fournissent aussi des sorties numériques identifiées par logiciel. Sur
[l’hydrogène](../transhyde/README.md), la pression d’une extrémité est masquée
après étalonnage individuel de la résistance. Le calcul du stock reçoit
les deux pressions et températures. Les deux exercices dépendent de
grandeurs de SIMONE. L’écart entre les années du scénario Papay est
conservé. Ces essais ne mesurent pas la vitesse de SIMONE.

## Ce que les sources permettent de vérifier

| Fonction documentée | Confrontation possible aujourd’hui | Limite de la démonstration |
|---|---|---|
| [Simulation de réseaux](https://www.simone.eu/simone-simonesoftware-simulation.asp) et [équations du moteur](https://www.liwacom.de/simone-software/) | Comparer les bilans de masse, les pressions et débits de conduite avec une [méthode indépendante](../transient/yamal/README.md). Vérifier [chaleur](../../model/05b-transient-thermal-coupling.md) et [mélange](../../model/06a-transient-quality-coupling.md) sur leurs propres bancs. | LIWACOM cite masse, quantité de mouvement et énergie. Un essai isotherme de conduite ne teste pas le couplage des trois. GazFlow reste subsonique, avec thermique à faible Mach. |
| [Compression et optimisation](https://www.simone.eu/simone-simonesoftware-optimisation.asp) et [gestion des programmes](https://www.simone.eu/simone-simonesoftware-nsm.asp) | Vérifier les commandes et les coûts sous contraintes. Contrôler les livraisons, la consommation et le stock au [passage de J à J+1](../planning/plan49.md). | Un classement sur tarif de scénario ne garantit ni le coût réel ni l’optimalité. Le [135](../transient/b14/power135.md) a une incompatibilité énergétique documentée dans ses entrées. |
| [Reconstruction, prévision et anticipation](https://www.simone.eu/simone-simonesoftware-onlinesimulation.asp) | Évaluer les données cachées avec leur incertitude sur [séries indépendantes](../series/README.md), puis l’erreur de prévision selon les dates réelles de publication. | Les mesures de deux équipements d’air et les flux journaliers ne qualifient ni un état complet de réseau de gaz ni les échanges en ligne avec un poste de conduite. |
| [Identification des tronçons exposés aux hydrates](https://www.liwacom.de/simone-software/) | [Localiser les états](../hydrates-e08/README.md#localiser-les-états-sur-le-réseau) par abscisse et confronter la frontière d’équilibre à des [mesures indépendantes](../hydrates-e08/inversions/qureshi.md). | Méthane seul sur base sèche, eau pure, rosée fournie. Deux bandes litigieuses et tout état incomplet restent indéterminés. |
| [Transitoires rapides](../transient/e06/README.md) | Confronter les délais des premiers fronts sur [azote](../transient/e06/detente/README.md), repérer la sortie du domaine subsonique. | La solution idéale de détente n’est pas implantée comme loi d’accident du réseau. Le refus reste requis. |

La page technique de LIWACOM parle d’une intégration explicite propriétaire.
Une [notice publiée par Eustream, p. 2](https://www.eustream.sk/files/en/transparency/gas-legislation/regulation-715/2009/eus_calculation_metodology.pdf#page=2)
décrit une méthode implicite. Aucune de ces indications ne suffit à
reconstituer un algorithme, ses tolérances ou sa version. Le choix de
TR-BDF2 est évalué par [raffinement et conservation](../transient/b13/README.md).
La variation de pas et la dissipation spatiale restent des questions distinctes.

## Un repère de vitesse scientifique

[Domschke, Kolb et Lang, 2022, section 4](https://link.springer.com/article/10.1007/s00186-021-00765-7)
étudient GasLib-582 sur 12 h avec six soutirages variables et cinq stations.
Leur critère combine énergie et écart quadratique à quatre cibles de pression.
Au [tableau 1](https://link.springer.com/content/pdf/10.1007/s00186-021-00765-7.pdf#page=12),
pour une tolérance de 0,005, les auteurs rapportent environ 10,87 s CPU et
0,39 % d’erreur relative sur ce critère. La référence à 20 s et 250 m au
plus demande environ 534 s CPU. Le calcul rapide adapte aussi les modèles
et l’espace. Les pas de cette ligne vont de 1 800 à 3 600 s.

Le [témoin GazFlow sur 582](temoin-582/README.md) contrôle chaque nœud
et mesure le temps écoulé sur d’autres commandes. Il ne reproduit ni les
cibles ni la fonction objectif, et son temps écoulé à deux fils n’est pas
un temps CPU. Un écart maximal de pression peut subsister quand une
intégrale pondérée est proche. Le protocole garde donc les dépassements
locaux et mesure séparément les écarts dus au pas et au maillage.

La [démonstration de formation DUtrain, p. 11](https://www.liwacom.de/fileadmin/Congress2024/presentations/10_Torben_Bramhoff_Pr%C3%A4sentation_DUtrain_SIMONE_2024.pdf#page=11)
illustre une horloge accélérée avec attente entre calculs. Le facteur
d’accélération de l’exercice ne donne pas le débit maximal du moteur.

## Critère pour une comparaison directe

Rejouer les mêmes variantes sur la même machine avec le même budget CPU,
les mêmes lois et les mêmes dates de restitution. Consigner versions,
entrées, tolérances, modes des ouvrages, nombre de pas, échecs et mémoire.
Comparer d’abord pression, débit, énergie et stocks, puis mesurer séparément
initialisation, simulation, export et temps perçu. Alterner les exécutions
après chauffe et publier les médianes et les queues de distribution. Sans
ce jeu commun autorisé, le [banc interne](d14-full-networks/README.md)
mesure uniquement l’évolution de GazFlow.
