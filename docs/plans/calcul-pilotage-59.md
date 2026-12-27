# Calcul et pilotage, suite du 27 décembre 2026

Le [bilan précédent](calcul-validation-27.md) fixe les témoins. Les six lots
partagent le même budget local de deux parts de deux CPU. Chaque essai garde
ses entrées, la version du moteur, son horizon et ses éventuels refus. Les
chronométrages sur poste partagé restent indicatifs.

## Bilan des six lots

| Lot | Implémentation et vérification | Limite principale |
|---|---|---|
| 1 | [Fenêtres et étude 1590](../science/validation/transient/c05/fenetre59/README.md), [masses molaires et fusion](../science/model/sensibilite59.md). Écart temporel maximal 3,561 Pa avec classes à 0,001. | Le raffinement temporel seul a échoué. Le regroupement des parcelles doit encore être caractérisé sur d'autres réseaux. |
| 2 | [Départ thermique](../science/model/demarrage59.md). Les deux départs atteignent 20 s avec remaillage et proposition initiale explicite. | 311 rejets pour le démarrage brutal. |
| 3 | [Newton Auto](../science/model/newton59.md). Les 80 paires mesurées gardent la trajectoire de référence dans chaque configuration. | Option de bibliothèque qualifiée sur ce cas passif uniquement. |
| 4 | [Commande stock](../science/validation/planning/stock59/README.md). Cible initiale ou absolue, vérification à froid puis à pas plus fin. | Rejet maintenu sur un témoin Euler. |
| 5 | [SDIRK2](../science/model/radial59.md) avec sous-pas, bilan, reprise et repli aux contacts raides. | L'ordre deux concerne le sous-système radial à conditions imposées. |
| 6 | [Pilotage multisource](../science/model/pilotage59.md). Sensibilités locales, saturation, limites physiques et révision de la prévision. | La réutilisation accélérée du préfixe reste limitée aux études admissibles C12. |

Les essais de pilotage utilisent des témoins analytiques indépendants.
La qualification industrielle sur un réseau instrumenté et la restitution
automatique de la 1590 avec ce nouveau pilote restent ouvertes.

## 1. Pression sur GasLib-4197

Reproduire la journée 1590 en relaxation avec un pas maximal de 75 s.
Observer autour de 19 h la conduite 2239 et le groupe de nœuds raccordés
à la sortie 704. Conserver les commandes, les contrôles de pression, de
débit et de masse et les deux lois du banc précédent. Le nouveau diagnostic
porte sur la seule série 1590 en relaxation qui dépassait encore 5 Pa sur
la dernière paire.

Comparer les 4 197 pressions horaires des trajectoires à 150 et 75 s.
Repérer les intervalles dont le maximum dépasse 5 Pa. Raffiner ces
intervalles en gardant la loi de frontière et les vrais instants de
commande. Contrôler une journée entière et mesurer à part l'effet de
l'historique en reprenant le même état à 17 h. Sur la fenêtre de trois
heures, comparer 75, 37,5, 18,75 et 9,375 s sous réserve de CFL. Utiliser
les résultats plus fins comme contrôles, sans en déduire une solution
exacte ni déplacer les instants de sortie pour réduire l'écart.

## 2. Démarrage thermique

Reproduire les refus à 100 et 10 m. Distinguer la mise en service brusque
du départ en équilibre thermique. Recalculer le permanent sur chaque
nouvelle grille, vérifier les bilans et chaque estimation jusqu'à 20 s.
Expliciter les coûts et plafonds du raffinement. Un refus ne valide pas
une trajectoire et aucune tolérance d'erreur ne doit être relâchée.

## 3. Newton automatique

Comparer référence, prédiction et sélection automatique. Séparer les
historiques des étages et les types de pas, vérifier la perte de contraction,
les reprises, les contextes exclus et la désactivation de l'optimisation.
Sur D14, alterner référence et mode automatique après chauffe, à deux fils,
sur les deux lois et les deux estimateurs. Comparer les échantillons, les
bilans, les pas et les coûts. Garder la référence pour les usages non
qualifiés et conserver les résultats négatifs.

## 4. Restitution automatique du stock

Permettre de fixer une cible en kg, un horizon et une tolérance. Distinguer
la variation de stock du résidu de conservation. Mesurer les sensibilités
sur le réseau étudié, vérifier le préfixe et les contraintes à chaque
rejeu. Confirmer la commande figée depuis l'origine et sur un pas plus fin.
Conserver les cas où le pas fin invalide une proposition admissible au pas
de réglage.

## 5. Conduction multicouche

Ajouter une intégration implicite d'ordre supérieur et un choix de
sous-pas thermiques. Démontrer l'ordre à forçage fixé par une référence
indépendante. Vérifier inertie, bilans gaz et solides, raideur et reprise.
Distinguer précision du sous-système radial et précision du couplage
hydraulique. Conserver le modèle historique.

## 6. Répartition multisource et replanification

Pondérer les corrections par les capacités déclarées, contrôler la
saturation des sources et les bornes du réseau, refuser une demande
irréalisable. Comparer à un cas de répartition prédéterminée puis changer
la demande. Vérifier la commande accessible depuis la ligne de commande,
ses diagnostics, ses codes de sortie et la conservation des décisions déjà
prises. La qualification d'une politique d'exploitation reste propre aux
données et scénarios validés.
