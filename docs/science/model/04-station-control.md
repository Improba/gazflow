# Commandes et bilans d'une station

Cette fiche fixe les grandeurs observables et les cas de validation du lot L5c. Les lois de hauteur, de puissance et de température figurent dans la [fiche machine](04-stations.md).

## Débits et pressions

Une station orientée de l'aspiration vers le refoulement a deux ports réseau. Le débit d'entrée est positif dans ce sens. Le bilan au nœud amont compte le débit d'entrée et celui du nœud aval compte le débit de sortie. Dans le modèle avec prélèvement à l'aspiration, leur différence est le débit massique de gaz carburant. Le prélèvement utilise la puissance combustible et le PCI massique du gaz consommé. Une branche de recyclage est interne à la station. Son débit s'ajoute au débit qui traverse la machine et ne s'ajoute à aucun débit net de frontière. La puissance, la température et les marges de la machine utilisent son débit traversant. Le mélange de retour doit conserver masse et enthalpie à l'aspiration. [Plan §4.5](../../plans/plan-noyau-v2.md) · [Koch et al., chapitre 2](https://www.ifam.uni-hannover.de/fileadmin/ifam/ordner/steinbach/publications/final/MO-21-Chapter-2.pdf)

Dans un étage, les machines parallèles ont les mêmes pressions d'aspiration et de refoulement. Le débit de l'étage est la somme de leurs débits. En série, le port de sortie d'un étage alimente le suivant. Les températures se propagent avec les états de refoulement et les refroidisseurs déclarés. La configuration GasLib identifie les machines, les étages et les vitesses nominales. Des machines identiques à commande symétrique se partagent également le débit. Des machines différentes peuvent fonctionner à plusieurs couples de vitesses pour le même débit total et les mêmes pressions. Un calcul à commandes imposées doit identifier les consignes individuelles qui fixent cette répartition, ou signaler les degrés de liberté restants. [Schmidt et al., §2.2.2](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=14) · [Domschke et al., équations de configuration](https://link.springer.com/article/10.1007/s00186-016-0533-5)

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
| Consigne d'aspiration, de débit ou de vitesse dont le point en service exigerait une pression de refoulement inférieure à l'aspiration | Station fermée par la loi : marge de port `p₂ − p₁ ≥ 0` dans `0 ≤ ṁ ⟂ −min(marges) ≥ 0` | Mode arrêtée, débit nul, limite en cause `NonnegativeHead`, aucun débit inverse, aucune hauteur machine négative. [Table de vérité](station-local-law.md) |
| Pression de consigne atteignable | Pression réseau aval égale à la consigne | Marges de vitesse, puissance et enveloppe admissibles. |
| Puissance disponible épuisée avant la consigne | Puissance à l'arbre égale à la puissance disponible de l'entraînement concerné | Pression aval inférieure à la consigne. |
| Aspiration au minimum | Pression d'aspiration égale à sa borne basse | L'augmentation de charge de la station s'arrête à cette limite. |
| Vitesse maximale, étouffement ou refoulement maximal | Marge nulle sur la limite correspondante | Les autres marges et la consigne non honorée restent visibles. |
| Pompage ou vitesse basse, recyclage disponible | Débit de recyclage et marge basse complémentaires | Débit net fourni, débit machine et recyclage publiés séparément. |
| Point sous la limite basse sans recyclage | Hors enveloppe avec le nom de la limite | Le point ne peut pas servir de témoin de faisabilité. |
| Chemin externe ouvert sans perte autour de la station | Les deux ports ont la même pression dans le groupe contracté | Signaler toute circulation indéterminée. Un taux de compression incompatible ne peut pas produire un débit circulant publiable. |

Une station qui draine son gaz carburant sur un troisième nœud explicitement déclaré doit représenter le prélèvement sur ce nœud. Le fermer simultanément au port d'aspiration compterait deux fois le combustible. Les fichiers de station et de réseau sont conservés séparément pour distinguer la recette machine et le routage effectif.

## Dérivées et mélange des températures

La loi de station utilise les mêmes propriétés du gaz que les conduites. Pour une table thermique, les dérivées en pression et en température proviennent des polynômes interpolés. Une table isotherme rejette une température d'étage différente de sa référence. Pour une EOS directe, le noyau utilise le gradient de masse volumique de l'EOS, puis des différences centrées pour les dérivées manquantes de κ et de l'enthalpie. Les pas relatifs sont ε^(1/3) au premier ordre et ε^(1/4) au second, où ε est la précision du type flottant. La fiche de thermodynamique donne le point NIST reproduit avec cette interface.

Le mélange détermine T à la pression de sortie pour que la somme des débits d'enthalpie entrants soit égale au débit d'enthalpie sortant. Les pressions des flux entrants peuvent être différentes. Le test gaz parfait vérifie la température et ses deux dérivées en débit. Le test méthane GERG vérifie le bilan sur deux arrivées à 60 et 30 bar, détendues à 25 bar. Le test de table vérifie les dérivées de hauteur en température au milieu d'une maille. [Essais du mélange et de la hauteur](../../../back/crates/gazflow-core/tests/station_state.rs)
