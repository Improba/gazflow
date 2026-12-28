# Calcul et validation, lots 61 à 66

## Décisions et critères avant essais

Le témoin est le commit `3c6fa3e8`. Les [résultats du lot 60](qualification-60.md)
et les journées brutes servent à contrôler les régressions. Chaque conteneur
utilise deux CPU au plus, quatre au total. Respecter les
[quotas du projet](../testing/cpu-budget.md). Garder les refus, les dépassements
et les chronométrages défavorables. Les délais de 2 s sur D14, 300 s par
journée sur GasLib-4197 et 3 600 s pour la recherche de consigne sont distincts.

| Lot | Implémentation | Contrôle |
|---|---|---|
| 61 | Limiter le pas au départ puis après les sauts de commande. Comparer les grilles 75 et 37,5 s avec plafonds respectifs de 18,75 et 9,375 s sur les 300 premières secondes. Garder les commandes et les seuils du banc. | Comparer les pressions horaires de tous les nœuds et les huit sondes aux dates communes sans interpolation. Viser moins de 5 Pa sur chaque ensemble. Vérifier phase, amplitude, bilan et heures sans observation. Mesurer aussi le démarrage thermique brutal de 20 s à réglages inchangés. |
| 62 | Conserver en mémoire à 23 h l'état et le contrôleur du réglage à 75 s. Réutiliser uniquement pour les sondes et propositions compatibles. | Retrouver les huit trajectoires et les décisions. Exiger une confirmation depuis zéro et un contrôle à pas fin depuis zéro. Mesurer les pas réellement évités et le temps complet. |
| 63 | Refaire le profil sur la journée combinée 1590 en relaxation. Mesurer mélange, déplacement, inventaire et Newton. Tester le parcours indexé sur le même scénario. | Comparer les sorties et les bilans hors temps et mémoire avant d'interpréter le gain. |
| 64 | Classer les conduites du permanent par produit du débit massique absolu et de l'écart de pression absolu. Retenir le premier centile et les alimentations qui les atteignent en moins de 24 h. | Règle exploratoire choisie sur 1590, figée avant le test sur 2476. Aucun identifiant de conduite imposé. Comparer aux classes fines, en séparant effet de largeur et effet du temps. |
| 65 | Comparer série et parallélisme borné sur les colonnes indépendantes. Conserver un seul ordre de cumul des bilans et un chemin de référence. | Contrôler le nombre effectif de travailleurs et l'identité des états. Garder le calcul parallèle facultatif si le gain est incertain. |
| 66 | Réserver la nomination 2476 au transfert. Ajouter une bifurcation à réponse analytique avec inversion et réexaminer des données expérimentales indépendantes. | Publier les contre-exemples. Un accord entre deux discrétisations ne mesure pas l'erreur par rapport à un gazoduc instrumenté. |

La sonde 1758 donne un écart de 51,033 Pa à 75 s entre les grilles
du lot 60, pour un maximum horaire de 3,793 Pa sur le réseau. Le seuil
de 5 Pa est un critère de comparaison numérique interne. Un échec du
critère ne signifie pas que les limites physiques sont dépassées.

## Essai additionnel décidé après la paire 1590

Avec la sélection a priori de 270 conduites et le plafond au quart,
l'écart aux sondes atteint encore 11,007 Pa à 18,75 s et 6,439 Pa
à 37,5 s. Le maximum horaire vaut 3,384 Pa. Avant la lecture de la
paire 2476, ajouter un essai à un seizième du pas sur les 300 premières
secondes, soit 4,6875 et 2,34375 s, pour les deux nominations.
Conserver le plafond au quart pour la comparaison avec les classes
fines uniformes. Garder les deux résultats temporels et le seuil de 5 Pa.

Les quatre essais au seizième sont refusés sur les mailles de 2 km
par le plancher du schéma. Avec le plafond au quart sur 2476, le seul
dépassement horaire se situe à 2 h. Deux expériences complémentaires
séparent donc les questions. Sur les 300 premières secondes, recalculer
le permanent avec des mailles de 500 m et comparer les pas au seizième
sur cette même discrétisation. Sur les journées complètes à 2 km, conserver
le même départ de 9,375 s pendant 300 s, puis diviser par deux les plafonds
globaux jusqu'à 2 h. La comparaison de ces journées ne qualifie pas le
départ partagé. La fenêtre de 2 h est choisie après lecture de 2476.

Le croisement des deux essais à 2 km et 500 m donne jusqu'à 84,47 Pa
sur les sondes de 2476. Pour isoler la sensibilité à la discrétisation
spatiale, figer le pas à 9,375 s et la liste de classes locales choisie
à 500 m. Comparer les mailles de 2 km, 1 km, 500 m, 250 m et 125 m sur
300 s. Distinguer permanent, pression absolue, excursion depuis le départ
et changement de régime des organes. Garder les 4 197 nœuds.

## Résultats

| Lot | Décision |
|---|---|
| 61 | [Plafonds et démarrage](../science/validation/transient/c05/calcul66/README.md). Les mailles de 2 km refusent les pas au seizième. Sur 300 s à 500 m, les deux nominations passent le contrôle temporel sur tous les nœuds. Une pression initiale commune dans la poche sans stockage rend les écarts spatiaux décroissants sur les cinq grilles. Le [curseur thermique](../science/model/demarrage61.md) conserve les dix trajectoires et réduit le temps moyen de 10,66 % sur le CPU fixe. |
| 62 | [Pilote de stock](../science/validation/transient/c05/reprise62/README.md). Les huit observations sont reproduites. La session évite 5 630 pas. Les deux campagnes prennent 4 785 puis 2 258 s au mur. Seule la deuxième tient l'heure. |
| 63 | [Profil de transport](../science/model/transport63.md). Déplacement et mélange consomment 83 % du temps d'avancement des parcelles. Le gain du parcours indexé dépend de la paire. Maintien du parcours historique par défaut. |
| 64 | [Sélection a priori](../science/validation/transient/c05/calcul66/README.md#journées-à-commandes-fixes). Les écarts aux classes fines restent sous 5 Pa sur 1590 et 2476 pour la grille testée. |
| 65 | Les deux blocs de transport donnent les mêmes trajectoires et prennent 12,9 % de plus sur le passage comparatif. Le parallélisme interne reste facultatif. Sur [D14](../science/validation/benchmarks/d14-full-networks/pool66/README.md), 42 trajectoires identiques, aucun passage sous 2 s. |
| 66 | [Bifurcation](../science/validation/transient/independant66/README.md). Les fenêtres couvrant la propagation passent les contrôles avec 8,93 % d'étages en moins. La réanalyse de 24 délais expérimentaux sur l'air conserve les désaccords au petit orifice. |

La [matrice](../science/validation/README.md#lots-61-à-66) délimite
chaque preuve. Les seuils restent inchangés. Aucun calcul de journée
GasLib-4197 de cette campagne ne tient 300 s.
