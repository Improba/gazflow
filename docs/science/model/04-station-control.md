# Commandes et bilans d'une station

Cette fiche fixe les grandeurs observables et les cas de validation du lot L5c. Les lois de hauteur, de puissance et de température figurent dans la [fiche machine](04-stations.md).

## Débits et pressions

Une station orientée de l'aspiration vers le refoulement a deux ports réseau. Le débit d'entrée est positif dans ce sens. Le bilan au nœud amont compte le débit d'entrée et celui du nœud aval compte le débit de sortie. Dans le modèle avec prélèvement à l'aspiration, leur différence est le débit massique de gaz carburant. Le prélèvement utilise la puissance combustible et le PCI massique du gaz consommé. Une branche de recyclage est interne à la station. Son débit s'ajoute au débit qui traverse la machine et ne s'ajoute à aucun débit net de frontière. La puissance, la température et les marges de la machine utilisent son débit traversant. Le mélange de retour doit conserver masse et enthalpie à l'aspiration. [Plan §4.5](../../plans/plan-noyau-v2.md) · [Koch et al., chapitre 2](https://www.ifam.uni-hannover.de/fileadmin/ifam/ordner/steinbach/publications/final/MO-21-Chapter-2.pdf)

Dans un étage, les machines parallèles ont les mêmes pressions d'aspiration et de refoulement. Le débit de l'étage est la somme de leurs débits. En série, le port de sortie d'un étage alimente le suivant. Les températures se propagent avec les états de refoulement et les refroidisseurs déclarés. La configuration GasLib identifie les machines, les étages et les vitesses nominales. Des machines identiques à commande symétrique se partagent également le débit. Des machines différentes peuvent fonctionner à plusieurs couples de vitesses pour le même débit total et les mêmes pressions. Un calcul à commandes imposées doit identifier les consignes individuelles qui fixent cette répartition, ou signaler les degrés de liberté restants. [Schmidt et al., §2.2.2](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=14) · [Domschke et al., équations de configuration](https://link.springer.com/article/10.1007/s00186-016-0533-5)

### Niveaux de modélisation

La [présentation publique de SIMONE](https://www.simone.eu/simone-simonesoftware-simulation.asp) distingue les études à compression libre, l’enveloppe générique et la simulation détaillée. GazFlow expose les trois niveaux en hydraulique à commandes fixées. La sélection est explicite. L’absence de catalogue ne transforme jamais une commande détaillée en modèle simplifié.

| Commande | Données et loi | Interprétation |
|---|---|---|
| `simplified` avec `model.kind = free` | Aucune carte. Consigne hydraulique et bornes des ports, rendement unitaire. | Puissance réversible idéale. |
| `simplified` avec `model.kind = generic` | Rendement adiabatique fixe dans ]0, 1]. Courbes de débit massique minimal et maximal et de puissance maximale à l’arbre. | Puissance mécanique d’une unité équivalente, sans consommation de son entraînement. |
| `in_service` | Configuration installée, étages, vitesses, limites, entraînements et auxiliaires du catalogue. | Points des machines et calcul du combustible selon les lois renseignées. |

Pour les modèles simplifiés, le rapport est celui des pressions internes après prise en compte des pertes aux ports. La hauteur H et la température sont calculées par la loi de compression à l’aspiration de la [fiche machine](04-stations.md). La puissance vaut `m H / η` en W. Aucun soutirage de combustible n’est modélisé. Le débit livré est alors le débit entrant. Les valeurs d’enveloppe sont interpolées linéairement entre deux rapports consécutifs. Le premier rapport doit valoir 1. Le dernier est une limite de commande. Pour les itérés hors grille, les valeurs terminales prolongent la résolution, tandis que les marges de rapport et de hauteur conservent leur signe. Un débit sous le minimum est signalé hors enveloppe. Il n’y a pas de recyclage automatique.

Un identifiant de configuration distingue chaque jeu d’hypothèses dans le bilan. Seule la consigne d’une configuration inchangée peut être interpolée. Un changement de modèle exige une transition par palier. Les commandes de vitesse et les commandes auxiliaires sont réservées au catalogue. Le format CSV v1 ne transporte pas la commande simplifiée. La recherche et la vérification NoVa l’écartent pour éviter d’attribuer un coût ou une faisabilité machine à une puissance de préétude.

### Stations de réseau en parallèle

Plusieurs stations dont les ports d'aspiration et de refoulement occupent les mêmes deux zones après contraction forment un groupe si leur consigne de pression absolue ou de rapport est identique. Le premier identifiant parmi les stations qui régulent conserve la consigne de pression. Le résidu de commande des autres impose `ṁ_i = w_i·Σ_j ṁ_j`, en débit massique d'entrée. Chaque station peut déclarer un poids relatif positif `load_sharing` dans sa commande. Le poids par défaut vaut 1. Le calcul normalise les poids sur les stations qui portent le partage à l'itération courante, et conserve le même nombre de lignes.

Une station arrêtée, en by-pass ou dont une limite pilote l'équation de commande reprend sa propre loi de station. Les autres stations se partagent le débit de compression restant. Le rapport `station_load_sharing` publie le meneur et les poids normalisés lorsque deux stations au moins partagent un débit. Dans NoVa, une configuration discrète déclare quelles stations sont en service. Le NLP impose la répartition sur ce groupe avant de rejouer le point avec sa consigne de pression commune.

À la coïncidence d’une borne de débit et d’une consigne, plusieurs répartitions peuvent annuler toutes les équations locales. Le groupe conserve une ligne de pression. Il réintègre dans le partage pondéré une station dont la part demandée est strictement sous sa capacité et renormalise les poids après retrait des stations saturées. La capacité est ici la borne supérieure de débit ou celle déduite de la limite de puissance générique pour la hauteur de l’itéré. À 6 kg/s demandés et deux poids égaux, une limite à 4 kg/s laisse le partage à 3 et 3. À 12 kg/s demandés, les débits deviennent 4 et 8.

Le partage concerne les stations du réseau. Dans `GasLib-582.cs` (SHA-256 `cbeba2ec201f00839c2653e4ec8e43b2fb37793f1eabc356dd68f21f5cdf98df`), `compressorStation_5/config_3` place dans le même étage `compressor_2` (piston, arbre `drive_2`) et `compressor_1` (turbo-compresseur, arbre `drive_1`). Deux cartes différentes et deux arbres indépendants permettent plusieurs répartitions sous la seule consigne de pression. Le calcul à commandes imposées exige une vitesse sur l'un des arbres et utilise l'autre pour tenir la consigne de station. Les vitesses nominales du fichier servent à initialiser les machines. [Configurations GasLib](https://gaslib.zib.de/testData.html) · [Données de stations](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=14)

## Régions et frontières de commande

Les marges sont mises à l'échelle par leur unité et une référence positive déclarée dans le calcul. Une limite supérieure disponible est positive. Au point contraint, la marge de la limite active est nulle. Les limites atteintes simultanément sont toutes restituées. Le résidu numérique et les marges physiques se contrôlent séparément.

| Situation | Équation active ou statut | Observation à vérifier |
|---|---|---|
| Arrêt forcé | Débit à travers la station nul | Chaque port conserve sa pression réseau. Puissance et carburant nuls. |
| By-pass natif forcé disponible, sens passant | Égalité des pressions : le by-pass de station est sans perte | Débits d'entrée et de sortie égaux. Machines arrêtées. |
| By-pass natif contre une pression aval supérieure | Clapet fermé | Débit, puissance et carburant nuls. |
| By-pass ouvert sur une station importée de GasLib | Pressions égales, débit signé dans les bornes et le sens des décisions choisies | Passage inverse possible machines arrêtées, débit carburant nul. [Décision de modélisation](../../architecture/adr/l5c-bypass-station-gaslib.md) |
| Consigne de refoulement, ou refoulement maximal, inférieur à l'aspiration | By-pass si installé, sinon arrêt de la compression signalé | Aucune hauteur machine négative. |
| Consigne ou limite de pression inatteignable à débit positif (pression aval tenue plus haut que la consigne par le réseau, aspiration imposée sous le minimum) | Station fermée par la loi : `0 ≤ ṁ ⟂ −min(marges) ≥ 0` donne débit nul | Mode arrêtée, limite en cause nommée par l'équation active, aucun débit inverse, puissance et carburant nuls. [Table de vérité](station-local-law.md) |
| Consigne d'aspiration, de débit ou de vitesse dont le point en service exigerait une pression de refoulement inférieure à l'aspiration | Au stationnaire, la boucle d’états ferme la station et recalcule le réseau | Débit nul et équation active `below_suction`. Le résultat conserve la consigne d’origine. |
| Pression de consigne atteignable | Pression réseau aval égale à la consigne | Marges de vitesse, puissance et enveloppe admissibles. |
| Puissance disponible épuisée avant la consigne | Puissance à l'arbre égale à la puissance disponible de l'entraînement concerné | Pression aval inférieure à la consigne. |
| Aspiration au minimum | Pression d'aspiration égale à sa borne basse | L'augmentation de charge de la station s'arrête à cette limite. |
| Vitesse maximale, étouffement ou refoulement maximal | Marge nulle sur la limite correspondante | Les autres marges et la consigne non honorée restent visibles. |
| Pompage ou vitesse basse, recyclage disponible | Débit de recyclage et marge basse complémentaires | Débit net fourni, débit machine et recyclage publiés séparément. |
| Point sous la limite basse sans recyclage | Hors enveloppe avec le nom de la limite | Le point ne peut pas servir de témoin de faisabilité. |
| Chemin externe ouvert sans perte autour de la station | Les deux ports ont la même pression dans le groupe contracté | Signaler toute circulation indéterminée. Un taux de compression incompatible ne peut pas produire un débit circulant publiable. |

Une station qui draine son gaz carburant sur un troisième nœud explicitement déclaré doit représenter le prélèvement sur ce nœud. Le fermer simultanément au port d'aspiration compterait deux fois le combustible. Les fichiers de station et de réseau sont conservés séparément pour distinguer la recette machine et le routage effectif.

### Fermeture stationnaire sur inversion de pression

Le calcul direct stationnaire traite la fermeture en dehors des itérations de Newton. Deux pressions imposées aux ports permettent de décider avant l’assemblage. Dans les autres cas, un point convergé dont le refoulement est plus bas que l’aspiration déclenche un nouveau calcul avec station arrêtée. La fermeture exige un écart supérieur à la tolérance relative du solveur appliquée à la plus grande pression de port. La réouverture d’une station fermée exige en plus un refoulement supérieur à l’aspiration d’une marge relative de 1e-6 de celle-ci, pour que le bruit du solveur ne fasse pas osciller le mode. La boucle admet au plus 32 bascules de mode, indépendamment des itérations de Newton. Une suite de modes qui se répète, ou cette borne atteinte, est signalée comme mal posée. Si une fermeture rend le réseau mal posé, aucun résultat convergé n’est publié pour ce calcul.

### Fermeture sur inversion en transitoire

Le transitoire applique la même règle (mêmes stations candidates, mêmes critères de fermeture et de réouverture) hors de Newton, après chaque essai convergé et sur les pressions de fin d'intervalle. L'ensemble des stations arrêtées par cette règle est porté par l'état transitoire (`logic_stopped_stations`, absent des anciens fichiers de reprise donc vide, initialisé depuis les stations du résultat stationnaire dont l'équation active est `BelowSuction`). Si l'ensemble change, le même intervalle est refait avec ces stations forcées à `Stopped` dans les conditions de fin d'intervalle et de stade intermédiaire, au plus deux fois par pas ; au-delà, le calcul est signalé mal posé et nomme les stations en cause. Une fermeture ou une réouverture est un saut de débit : elle arme la reprise par pas d'Euler comme un saut déclaré du calendrier. Le résultat publié d'une station fermée garde la consigne d'origine et l'équation `BelowSuction`, comme en stationnaire. Cas d'école : C10 de la [fiche des organes pilotés](10-organes-pilotes.md), test `transient_station_closure.rs`. La date de fermeture n'est pas localisée dans le pas : elle est connue au pas près. En pas adaptatif, la rupture de pente de la rampe reste soumise à la limite décrite dans les limitations.

Une rampe de marche ou d'arrêt (`ramp_fraction`, [fiche des organes pilotés](10-organes-pilotes.md) section 5.3) cohabite avec cette règle sans la modifier : la règle d'inversion ne lit que les pressions, jamais la fraction, et ne s'applique qu'aux consignes amont, de débit ou de vitesse. Pour une consigne de pression aval ou de rapport, la fermeture à `w` faible est faite par la complémentarité de la loi locale (marge de consigne négative), pas par cette règle. Pour une consigne amont ou de débit, les deux mécanismes peuvent agir ; ce cas n'est pas couvert par un test de rampe (le cas C8 utilise une consigne aval).

Lorsqu’un échec survient avec des organes dont l’équation active ne relie plus les pressions, le diagnostic stationnaire examine les composantes de pression au dernier itéré et nomme les nœuds en demande sans référence et les ouvrages qui délimitent leur zone. Il décrit l’état du calcul au moment de l’échec.

## Observation des stations en transitoire

Le [bilan](../../../back/crates/gazflow-core/src/transient/balance.rs) lit le rapport déjà calculé à la fin de chaque pas accepté, avant le filtrage des sorties. Il ignore les essais rejetés et les étapes internes de l’intégrateur. Le stockage est borné par le nombre de stations, de modes et de contraintes distinctes dans l’étude.

- Par station, les extrema datés concernent le débit de refoulement réel et le débit de combustible, en kg/s. Le combustible peut provenir d’un autre nœud. Utiliser le débit de sortie du modèle évite de le soustraire deux fois. Une intégrale de consommation nécessiterait aussi les étapes internes.
- Par configuration, équation, sujet et unité, le minimum est celui de la marge signée dans son unité physique. À égalité on conserve le premier instant. Les compteurs de butée et de dépassement proviennent des listes du modèle. Par exemple, une limite responsable d’une fermeture à débit nul peut avoir une marge négative sans violation. Le premier dépassement observé est daté à la fin du pas.
- Pour le résumé global, chaque marge est divisée par son échelle positive de résolution avant comparaison. Ce rapport sans dimension sert au diagnostic numérique. L’amplitude d’une réserve physique doit être lue dans le détail par contrainte. L’ensemble inclut la consigne.
- Une station sans marge évaluable rend la couverture globale des marges partielle si une autre station en fournit, indisponible si aucune n’en fournit. Une contrainte applicable sur quelques pas seulement garde son propre compteur. Ni l’état initial ni une période dépourvue de rapport ne valent une observation nulle.

[Essais et témoins B06](../validation/stations/b06.md)

## Dérivées et mélange des températures

La loi de station utilise les mêmes propriétés du gaz que les conduites. Pour une table thermique, les dérivées en pression et en température proviennent des polynômes interpolés. Une table isotherme rejette une température d'étage différente de sa référence. Pour une EOS directe, le noyau utilise le gradient de masse volumique de l'EOS, puis des différences centrées pour les dérivées manquantes de κ et de l'enthalpie. Les pas relatifs sont ε^(1/3) au premier ordre et ε^(1/4) au second, où ε est la précision du type flottant. La fiche de thermodynamique donne le point NIST reproduit avec cette interface.

Le mélange détermine T à la pression de sortie pour que la somme des débits d'enthalpie entrants soit égale au débit d'enthalpie sortant. Les pressions des flux entrants peuvent être différentes. Le test gaz parfait vérifie la température et ses deux dérivées en débit. Le test méthane GERG vérifie le bilan sur deux arrivées à 60 et 30 bar, détendues à 25 bar. Le test de table vérifie les dérivées de hauteur en température au milieu d'une maille. [Essais du mélange et de la hauteur](../../../back/crates/gazflow-core/tests/station_state.rs)
