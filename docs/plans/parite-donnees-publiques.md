# Jusqu’où peut-on aller avec des données publiques ?

**Décision au 21 décembre 2026.** Les [23 usages](plan-implementation-simone.md#registre-des-23-usages)
ont été examinés. Les 22 témoins existants et les six lots partiels sur 54
restent au même niveau de qualification. Aucune des quatre familles ne
satisfait encore sa recette de remplacement. Le [tableau des écarts](ecarts-simone.md)
décrit les fonctions que l’éditeur rend publiques et les critères de sortie.

[Premiers essais](six-chantiers.md) · [Nouvelles expériences et décisions](essais-reprise.md)

## Plan après contre-revue

1. **Partir des décisions de l’ingénieur.** Peut-il reprendre une étude, détecter
   une limite, approvisionner le lendemain, choisir une consigne moins chère,
   reconnaître une alarme incertaine ? Pour chaque question, prévoir aussi un cas
   où il doit écarter la décision.
2. **Tester les hypothèses fragiles avant les campagnes longues.** Rejouer une
   semaine continue quand la masse semble restaurée. Comparer les coûts à service
   identique, par client, en restituant le stock. Vérifier la joignabilité avant
   de lancer le grand réseau. Séparer chaque perte et chaque créneau négatif.
3. **Définir ce qui départage les solutions.** Une liste d’options ou une bonne
   moyenne peut masquer un échec. Conserver les échecs et les seuils initiaux.
   Distinguer une source physique, une référence analytique, une comparaison
   entre deux pas de temps et une recette de logiciel.
4. **Chronométrer la commande complète.** Cible pratique de 5 à 10 s ou moins
   pour la journée de 135 nœuds. Séparer la recherche des réglages, un rejeu et
   la lecture du fichier. Deux tâches lourdes au plus sous quota cumulé de
   quatre CPU, sans affinité exclusive. Les résultats d’un poste partagé ne
   donnent pas un rapport de vitesse avec SIMONE.

## Résultats et prochaines décisions

La deuxième colonne distingue les essais effectués et les limites déjà établies.
La troisième donne le prochain contrôle utile. Les expériences hors du moteur,
les synthèses sur données publiques et les mesures sur le produit sont distinguées
dans les fiches liées. Les données privées ne sont pas un préalable aux travaux
de logiciel, aux témoins synthétiques ou à la passation entre ingénieurs.

### F1 · Étudier un réseau

| Usage | Vérification et décision | Prochain contrôle |
|---|---|---|
| R01 Import | [GasLib-39](../science/validation/nominations/gaslib39/README.md), 60 couples scénario et ouvrage. Les minima nodaux dominent les six entrées ambiguës. Garder la revue explicite. | Faire vérifier la révision, les unités et les coordonnées après export et réimport. Seul un erratum du fournisseur peut confirmer son intention. |
| R02 Reprise | [Serveur vierge](../testing/passation40/rejeu.md), trois dossiers autonomes, un dossier incohérent et un calcul interrompu. | Confier uniquement le paquet participant à un ingénieur qui n’a pas préparé les cas. |
| R03 Manœuvre | [Vanne à course finie et frottement](../science/validation/transient/regulation42/README.md), les deux pointes maintenues sont refusées sur trois grilles. Les deux demandes réduites livrent 68 et 66 kg en seize secondes. | Tester un actionneur non linéaire et des retards de mesure face à une référence instrumentée. |
| R04 Compression | La [station 5 du 582](../science/validation/planning/actif40/README.md) économise 150,967 kg de combustible avec une hausse quotidienne de consigne. Les débits livrés restent égaux à chaque pas sur 48 h. | Comparer sur plusieurs stations actives avec limites de carte et changements de qualité du gaz. |
| R05 Autonomie | Sur le [second essai réservé](../science/validation/transient/regulation42/README.md), maintenir 7,5 kg/s épuise la marge de la cuve vers 4,31 s. Le dernier pas servi dépasse déjà le contact de référence. | Borner le contact en temps continu avant d’annoncer une durée garantie. Inclure la deuxième ouverture de la vanne et le retour de l’onde. |
| R06 Rapport | [Écart à la pointe](../testing/passation40/rejeu.md), valeur, nœud, instant et couverture contrôlés dans Chromium et dans le rapport. | Faire expliquer sans aide la décision à partir du seul dossier réouvert. |

### F2 · Planifier et dimensionner

| Usage | Vérification et décision | Prochain contrôle |
|---|---|---|
| R07 Mélanges | [CH₄ et H₂](../science/validation/h2-binary-thermophysics/README.md), 62 densités sur 391 en dehors de l’incertitude publiée. | Séparer biais thermodynamique, transport et mesure en réservant des compositions entières. |
| R08 Échelle | Sur le [4 197 modifié](../science/validation/transient/c05/pilotage42/README.md), le pilotage des sources 10 et 11 ramène les dépassements de pression de l’étude de 212 sur 302 à zéro sur 325 fins de pas. Écart de stock final +2,10 kg. Après compensation de la somme des stocks, le bilan recomposé dépasse 10⁻⁷ kg à zéro fin de pas contre 77 auparavant. Dernier passage isolé en 252,94 s. Les 38 plafonds et une limite de débit d’origine restent incompatibles. | Vérifier les disponibilités réelles, les limites d’origine et la robustesse sur une autre nomination. Mesurer les temps avant de conclure sur l’usage interactif. |
| R09 Coût | [Trois plans de 48 h](../science/validation/planning/actif40/README.md) sur le 582. À prix fixe la hausse quotidienne gagne 75,48 € face au maintien. Avec les deux matins majorés le maintien gagne 5,62 €. | Éprouver le classement sur des prix publics réservés et des trajectoires à plusieurs compresseurs. |
| R10 Capacité | [Distribution maillée](../science/validation/distribution/e05/cascade/README.md), le diamètre change le verdict de livraison au même débit. | Ajouter défaillance de machine et profils de pointe, compter le service perdu par client. |
| R11 J et J+1 | [Reprise de GasLib-582](../science/validation/planning/replan42/README.md) à minuit. Trois pressions bruitées sur un régulateur permettent de retrouver les 72 pas depuis une sauvegarde exacte à 21 h. Conserver le stock de 21 h introduit 770 kg d’erreur. | Changer le maillage et la demande de la simulation de référence. Ajouter des retards et une incertitude sur le stock initial. |

### F3 · Exploiter des observations

| Usage | Vérification et décision | Prochain contrôle |
|---|---|---|
| R12 Estimer | [Prévision sur ODRÉ](../testing/prevoir42.md), aucun des 28 cas de novembre ne passe. Sur la seconde réserve de décembre 2022, la sélection causale réduit l’erreur moyenne dans 21 cas sur 28 et franchit tous les seuils dans trois cas. | Évaluer sur une autre année avec heures de réception observées, pointes et pertes. Les 14 cas avec pertes de la seconde réserve échouent. |
| R13 Replanifier | Deux [plans physiques du lendemain](../science/validation/planning/replan42/README.md) repartent du même état reconstitué, en conservant J1. Le choix dépend du tarif annoncé à minuit. | Vérifier sur une demande inconnue à la décision, avec plusieurs consignes incertaines et des mesures tardives. |
| R14 Alerter | [Rejeu avec stocks redondants](../testing/surveillance42/README.md), trois pertes sur quatre repérées et reçues en 67 s après la première clôture. Un biais commun étendu au volume de contrôle produit deux minutes de fausse alerte sur quatorze minutes négatives. | Évaluer plusieurs origines de biais, les coupures simultanées et les délais depuis le début physique sur des trajectoires indépendantes. |
| R15 Continuité | [Journal SQLite et lecture locale](../testing/surveillance42/README.md). Après un arrêt entre réception et acquittement, 30 reçus uniques dans l’ordre et la date initiale préservée. Le collecteur et le producteur partagent le journal. | Éprouver le basculement entre sites, la perte du support et le coût de redémarrage après une longue indisponibilité. |

### F4 · Extensions

| Usage | Vérification et décision | Prochain contrôle |
|---|---|---|
| R16 Formation | [Séance isolée](../testing/formation-e01.md), horloge et débriefing. | Deux personnes, décisions libres, pauses et évaluation indépendante de la reprise. |
| R17 Racleur | [Deux passages de Delft](../science/validation/racleur-e02/README.md), retard de 1,48 s à vitesse calculée sur la densité amont. | Tester un modèle de vitesse variable sur un autre trajet avec frottement documenté. |
| R18 H₂ et CO₂ | [Propriétés pures](../science/validation/special-gas/e03/README.md), 14 densités H₂ sur 151 hors incertitude. | Réserver des états proches des limites, tester explicitement les refus de phase et les équipements. |
| R19 Énergie | [Rapport Foothills](../science/validation/comptage-e04/foothills/README.md), 16 jours compatibles avec les arrondis, 15 désaccords après décalage. | Établir la traçabilité distincte du PCS, des volumes et de l’énergie avant de qualifier le comptage. |
| R20 Distribution | [Six études de cascade](../science/validation/distribution/e05/cascade/README.md), inversion et saturation vérifiées face à la solution indépendante. | Passer du régime permanent à la fermeture puis à la reprise avec une dynamique de détendeur documentée. |
| R21 Accident | Sur [57 points en air pulsé](../science/validation/transient/e06/detente/experience42/README.md), l’échange de chaleur calculé reste inférieur à la mesure avec les hypothèses du banc. Le [réseau ramifié](../science/validation/transient/e06/rupture40/README.md) reste sans confrontation expérimentale après réflexion. | Maintenir le refus de la rupture. Vérifier les échanges, puis les réflexions et l’ouverture sur un réseau instrumenté indépendant. |
| R22 Installation | [Linux en conteneur](../testing/deploiement-e07.md) et [API vierge protégée](../testing/passation40/rejeu.md). | Répéter installation, montée de version et retour arrière sur chaque cible retenue. |
| R23 Hydrates | [Dissociation](../science/validation/hydrates-e08/validation40/README.md), 22 points compatibles dans le domaine. Les [deux nouvelles mesures de rosée](../science/validation/hydrates-e08/rosee42/README.md) donnent des écarts de −3,08 et −4,03 K. | Garder la rosée fournie et le refus des mélanges. Éprouver une fermeture d’équilibre multicomposant avant toute extension. |

## Ordre de poursuite avec les données ouvertes

1. **R11 à R13.** Mettre les deux plans à l’épreuve d’une erreur de modèle, d’une demande inconnue et de mesures tardives. Garder la persistance et la veille dans chaque comparaison.
2. **R14 et R15.** Tester la perte du journal local et la diversité effective des mesures. Mesurer la durée de redémarrage en plus du délai des alertes.
3. **R03, R05 et R08.** Encadrer l’instant où la pression franchit sa limite. Conserver séparément les contraintes d’origine et celles de l’étude. Profiler les reprises de pas sur le grand réseau.
4. **R21 et R23.** Isoler les erreurs de propriétés et de mesure avant de modifier les corrélations. Exiger une expérience des branches après réflexion pour conclure sur une rupture.

## Ce qui demande un tiers

La passation F1 et l’exercice de formation F4 peuvent se faire sur le corpus
public. Leur intérêt dépend de décisions humaines indépendantes. Les jeux
d’exploitation datés, les caractéristiques propres des installations et
la chaîne de mesure sont nécessaires pour qualifier un usage chez un opérateur
précis. Une comparaison directe des temps avec SIMONE exige les mêmes
réseaux, commandes, tolérances, sorties et ressources sur les deux moteurs.
Les chiffres ci-dessus ne supposent aucun accès à ces éléments.
