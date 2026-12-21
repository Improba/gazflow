# Jusqu’où peut-on aller avec des données publiques ?

**Décision au 21 décembre 2026.** Les [23 usages](plan-implementation-simone.md#registre-des-23-usages)
ont été examinés. Les 22 témoins existants et les six lots partiels sur 54
restent au même niveau de qualification. Aucune des quatre familles ne
satisfait encore sa recette de remplacement. Le [tableau des écarts](ecarts-simone.md)
décrit les fonctions que l’éditeur rend publiques et les critères de sortie.

[Résultats des six chantiers et conditions de décision](six-chantiers.md)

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
| R03 Manœuvre | En [réseau avec cuve](../science/validation/transient/manoeuvres40/README.md), la pointe maintenue à 7 kg/s est refusée sur trois grilles. Une réduction à 5 s permet de servir les 68 kg révisés. | Faire varier le frottement et la dynamique de commande, puis vérifier les dates sur un autre transitoire. |
| R04 Compression | La [station 5 du 582](../science/validation/planning/actif40/README.md) économise 150,967 kg de combustible avec une hausse quotidienne de consigne. Les débits livrés restent égaux à chaque pas sur 48 h. | Comparer sur plusieurs stations actives avec limites de carte et changements de qualité du gaz. |
| R05 Autonomie | Le [couplage conduite, régulateur, cuve](../science/validation/transient/manoeuvres40/README.md) retrouve le contact à 5,556 s. Après réduction de demande, la butée survient à 5,172 s et la régulation reprend à 13,781 s sur la grille fine. | Comparer les délais à une référence instrumentée avec une course réelle du détendeur. |
| R06 Rapport | [Écart à la pointe](../testing/passation40/rejeu.md), valeur, nœud, instant et couverture contrôlés dans Chromium et dans le rapport. | Faire expliquer sans aide la décision à partir du seul dossier réouvert. |

### F2 · Planifier et dimensionner

| Usage | Vérification et décision | Prochain contrôle |
|---|---|---|
| R07 Mélanges | [CH₄ et H₂](../science/validation/h2-binary-thermophysics/README.md), 62 densités sur 391 en dehors de l’incertitude publiée. | Séparer biais thermodynamique, transport et mesure en réservant des compositions entières. |
| R08 Échelle | Le [4 197 complet modifié](../science/validation/transient/c05/echelle40/README.md) dessert les secteurs 28 et 110. La variante retenue ramène les écarts aux limites d’origine de 59 à 39. Même après modification des 39 limites, deux pressions passent sous le minimum à 4 h 25. Les 2 859 cas stricts restent exclus à l’équilibre. | Vérifier les minima sous demande variable et les sens interdits sur une autre commande. Une limite élargie après calcul ne qualifie aucun ouvrage. |
| R09 Coût | [Trois plans de 48 h](../science/validation/planning/actif40/README.md) sur le 582. À prix fixe la hausse quotidienne gagne 75,48 € face au maintien. Avec les deux matins majorés le maintien gagne 5,62 €. | Éprouver le classement sur des prix publics réservés et des trajectoires à plusieurs compresseurs. |
| R10 Capacité | [Distribution maillée](../science/validation/distribution/e05/cascade/README.md), le diamètre change le verdict de livraison au même débit. | Ajouter défaillance de machine et profils de pointe, compter le service perdu par client. |
| R11 J et J+1 | [Quatorze jours sur le 135](../science/validation/transient/b13/pointes/campagne/stock/quinzaine.md), sortie de bande à J8 puis retour à J9 après replanification. Sur le [582 avec compression](../science/validation/planning/actif40/README.md), la révision J2 économise 2,81 € face à deux hausses quand seul le second matin est majoré. | Reprendre depuis une estimation datée avec mesures retardées, sans connaître à l’avance la demande de J2. |

### F3 · Exploiter des observations

| Usage | Vérification et décision | Prochain contrôle |
|---|---|---|
| R12 Estimer | [Trente cycles](../testing/surveillance40.md) sur conduite, 27 estimations disponibles. Sur 26 prévisions à une minute la veille donne 1,654 kg/s d’erreur moyenne absolue contre 0,231 par persistance. | Évaluer le choix de prévision sur des pointes inédites, avec changements de régime. |
| R13 Replanifier | [Deux plans à cinq minutes](../testing/surveillance40.md) par cycle disponible, 18 propositions nominales, neuf réduites et trois indisponibles. | Raccorder l’estimation à une étude de plusieurs jours, avec contrôle du passé déjà livré. |
| R14 Alerter | [Compteur indépendant et miroir](../testing/surveillance40.md), deux alertes reçues sur quatre pertes, dont une ambiguë. Un biais commun reproduit le signal de perte lors de la contre-épreuve. | Mesurer le délai depuis le début physique, traiter les pannes communes et compter les abstentions. |
| R15 Continuité | [File bornée et reprise du producteur](../testing/surveillance40.md), 30 reçus uniques dans l’ordre malgré un accusé perdu. Le collecteur reste en mémoire. | Perdre puis restaurer aussi le collecteur. Contrôler la durabilité du journal et borner le coût de reprise. |

### F4 · Extensions

| Usage | Vérification et décision | Prochain contrôle |
|---|---|---|
| R16 Formation | [Séance isolée](../testing/formation-e01.md), horloge et débriefing. | Deux personnes, décisions libres, pauses et évaluation indépendante de la reprise. |
| R17 Racleur | [Deux passages de Delft](../science/validation/racleur-e02/README.md), retard de 1,48 s à vitesse calculée sur la densité amont. | Tester un modèle de vitesse variable sur un autre trajet avec frottement documenté. |
| R18 H₂ et CO₂ | [Propriétés pures](../science/validation/special-gas/e03/README.md), 14 densités H₂ sur 151 hors incertitude. | Réserver des états proches des limites, tester explicitement les refus de phase et les équipements. |
| R19 Énergie | [Rapport Foothills](../science/validation/comptage-e04/foothills/README.md), 16 jours compatibles avec les arrondis, 15 désaccords après décalage. | Établir la traçabilité distincte du PCS, des volumes et de l’énergie avant de qualifier le comptage. |
| R20 Distribution | [Six études de cascade](../science/validation/distribution/e05/cascade/README.md), inversion et saturation vérifiées face à la solution indépendante. | Passer du régime permanent à la fermeture puis à la reprise avec une dynamique de détendeur documentée. |
| R21 Accident | Le [tube en acier](../science/validation/transient/e06/detente/thermique40/README.md) retrouve 42 passages sur azote et 13 absences. Le [réseau ramifié](../science/validation/transient/e06/rupture40/README.md) reste limité au gaz parfait et sans validation expérimentale après réflexion. | Conserver le refus du moteur. Éprouver séparément ouverture, régime sonique et réflexions sur des données réservées. |
| R22 Installation | [Linux en conteneur](../testing/deploiement-e07.md) et [API vierge protégée](../testing/passation40/rejeu.md). | Répéter installation, montée de version et retour arrière sur chaque cible retenue. |
| R23 Hydrates | [Deux séries de dissociation](../science/validation/hydrates-e08/validation40/README.md), 22 mesures compatibles dans le domaine, six en zones exclues et neuf hors pression. La rosée est sous-estimée de plus de 4 K sur deux points. | Maintenir les exclusions et la rosée fournie. Réserver de nouvelles mesures d’eau sur mélange. |

## Ordre de poursuite avec les données ouvertes

1. **R11 et R13.** Faire démarrer le second jour depuis les données reçues à la clôture du premier. Un rejeu à calendrier intégralement connu ne mesure pas l’effet d’une observation tardive.
2. **R12 à R15.** Comparer systématiquement la prévision à la persistance. Vérifier la défaillance simultanée du producteur et du destinataire. Une file sans perte de message peut livrer une alarme trop tard.
3. **R03, R05 et R08.** Garder les seuils d’origine visibles et distinguer l’infaisabilité d’une commande de l’échec numérique. Tester une nouvelle loi de commande sur une trajectoire réservée.
4. **R21 et R23.** Chercher une seconde expérience instrumentée avant d’ajuster de nouveaux paramètres. Les comparaisons de maillage seules ne qualifient ni un accident ni un changement de phase.

## Ce qui demande un tiers

La passation F1 et l’exercice de formation F4 peuvent se faire sur le corpus
public. Leur intérêt dépend de décisions humaines indépendantes. Les jeux
d’exploitation datés, les caractéristiques propres des installations et
la chaîne de mesure sont nécessaires pour qualifier un usage chez un opérateur
précis. Une comparaison directe des temps avec SIMONE exige les mêmes
réseaux, commandes, tolérances, sorties et ressources sur les deux moteurs.
Les chiffres ci-dessus ne supposent aucun accès à ces éléments.
