# Jusqu’où peut-on aller avec des données publiques ?

**Thermique du 22 décembre.** C03 corrige le [biais des contacts successifs](../science/validation/transient/paroi53/README.md).
E06 ajoute l’[échange fini en cuve](../science/validation/transient/e06/cuve/echange53/README.md).
Sur [vingt branches](../science/validation/transient/e06/branches53/README.md),
les 24 passages tardifs écartent la loi testée dans cette configuration.
La rupture en réseau reste hors du domaine validé.

**Décision au 22 décembre 2026.** Les [23 usages](plan-implementation-simone.md#registre-des-23-usages)
ont été examinés. On compte **22 parcours reproductibles sur 23 usages**.
Six des 54 lots restent partiels. Aucune des quatre familles ne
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
   pour la journée de 135 nœuds et de moins de 5 min par simulation sur grand
   réseau avec entrées préparées. Séparer la recherche des réglages, un rejeu et
   la lecture du fichier. Deux tâches lourdes au plus sous quota cumulé de
   quatre CPU, sans affinité exclusive. Les résultats d’un poste partagé ne
   donnent pas un rapport de vitesse avec SIMONE.

## Résultats et prochaines décisions

La première colonne indique si un témoin permet de reproduire une décision.
Ce témoin peut être un banc ou un refus physique. Pour R21, la reproduction
du refus logiciel ne couvre pas la physique de la rupture.
La deuxième colonne distingue les essais effectués et les limites déjà établies.
La troisième donne le prochain contrôle utile. Les expériences hors du moteur,
les synthèses sur données publiques et les mesures sur le produit sont distinguées
dans les fiches liées. Les données privées ne sont pas un préalable aux travaux
de logiciel, aux témoins synthétiques ou à la passation entre ingénieurs.

### F1 · Étudier un réseau

| Usage | Vérification et décision | Prochain contrôle |
|---|---|---|
| R01 Import · témoin | [GasLib-39](../science/validation/nominations/gaslib39/README.md), 60 couples scénario et ouvrage. Les minima nodaux dominent les six entrées ambiguës. Les [six décisions de pression](../architecture/import-tables.md#transmettre-les-minima-de-pression-revus) restent lisibles après export et réimport des tables avec leur annexe. | Faire vérifier la révision, les unités et les coordonnées après export et réimport. Seul un erratum du fournisseur peut confirmer son intention. |
| R02 Reprise · témoin | [Serveur vierge](../testing/passation40/rejeu.md), trois dossiers autonomes, un dossier incohérent et un calcul interrompu. | Confier uniquement le paquet participant à un ingénieur qui n’a pas préparé les cas. |
| R03 Manœuvre · témoin | [Vanne à course finie et frottement](../science/validation/transient/regulation42/README.md), les deux pointes maintenues sont refusées sur trois grilles. Les deux demandes réduites livrent 68 et 66 kg en seize secondes. | Tester un actionneur non linéaire et des retards de mesure face à une référence instrumentée. |
| R04 Compression · témoin | La [station 5 du 582](../science/validation/planning/actif40/README.md) économise 150,967 kg de combustible avec une hausse quotidienne de consigne. Les débits livrés restent égaux à chaque pas sur 48 h. | Comparer sur plusieurs stations actives avec limites de carte et changements de qualité du gaz. |
| R05 Autonomie · témoin | Après [repli du soutirage](../science/validation/transient/regulation47/README.md), les 68 et 66 kg sont servis en 16 s sur les deux témoins synthétiques. Le maintien de la pointe reste refusé. | Sur [28 scénarios avec retards](../science/validation/transient/regulation49/README.md), 22 tiennent 24 s. Vérifier les délais sur des actionneurs et des courbes de vanne mesurés. |
| R06 Rapport · témoin | [Écart à la pointe](../testing/passation40/rejeu.md), valeur, nœud, instant et couverture contrôlés dans Chromium et dans le rapport. | Faire expliquer sans aide la décision à partir du seul dossier réouvert. |

### F2 · Planifier et dimensionner

| Usage | Vérification et décision | Prochain contrôle |
|---|---|---|
| R07 Mélanges · témoin | [CH₄ et H₂](../science/validation/h2-binary-thermophysics/README.md), 62 densités sur 391 en dehors de l’incertitude publiée. | Séparer biais thermodynamique, transport et mesure en réservant des compositions entières. |
| R08 Échelle · témoin | Sur le [4 197 modifié](../science/validation/transient/c05/pilotage42/README.md), le pilotage des sources 10 et 11 ramène les dépassements de pression de l’étude de 212 sur 302 à zéro sur 325 fins de pas. Écart de stock final +2,10 kg. Après compensation de la somme des stocks, le bilan recomposé dépasse 10⁻⁷ kg à zéro fin de pas contre 77 auparavant. [Parcours des colonnes](../science/validation/transient/c05/colonnes45/README.md#journée-pilotée) en 186,34 et 153,08 s au lieu de 252,09 et 267,78 s à sorties identiques hors mesures machine. Sur quatre [commandes avec amorce préparée](../science/validation/transient/c05/stabilite46/README.md), médianes de 144,51 s à deux threads et 140,95 s à quatre avec les mêmes résultats. Les 38 plafonds et une limite de débit d’origine restent incompatibles. Le [transfert du réglage à trois nominations](../science/validation/transient/c05/nomination50/README.md) révèle des limites de pression ou de débit dans chaque cas. | Vérifier les disponibilités réelles, les limites d’origine et la robustesse sur une autre nomination. Vérifier la marge entre les instants observés. |
| R09 Coût · témoin | [Trois plans de 48 h](../science/validation/planning/actif40/README.md) sur le 582. À prix fixe la hausse quotidienne gagne 75,48 € face au maintien. Avec les deux matins majorés le maintien gagne 5,62 €. | Éprouver le classement sur des prix publics réservés et des trajectoires à plusieurs compresseurs. |
| R10 Capacité · témoin | [Distribution maillée](../science/validation/distribution/e05/cascade/README.md), le diamètre change le verdict de livraison au même débit. | Ajouter défaillance de machine et profils de pointe, compter le service perdu par client. |
| R11 J et J+1 · témoin | [Reprise de GasLib-582](../science/validation/planning/replan42/README.md) à minuit. Trois pressions bruitées sur un régulateur permettent de retrouver les 72 pas depuis une sauvegarde exacte à 21 h. Conserver le stock de 21 h introduit 770 kg d’erreur. Le [rejeu sur deux grilles temporelles](../science/validation/planning/replan50/README.md) garde la décision initiale avant comparaison. Une [décision à 6 h](../science/validation/planning/matin55/README.md) après un report de pointe était confirmée par la réalisation simulée en stockage isotherme ; en relaxation thermique, la comparaison est refusée (stocks de clôture différents). | La [reprise avec retard et demande inconnue](../science/validation/planning/replan49/README.md) améliore le stock sur deux cas avec la même grille. Changer le maillage spatial et les paramètres de la référence. |

### F3 · Exploiter des observations

| Usage | Vérification et décision | Prochain contrôle |
|---|---|---|
| R12 Estimer · témoin | De janvier à mars 2023, le [recalage](../testing/prevoir47.md) réduit l’erreur pendant les coupures dans 13 cas sur 14 face à Prévoir 46, avec 11 cas sur 28 conformes au total. D’octobre à décembre, le [déclenchement sur retard observé](../testing/prevoir47b.md) réduit cette erreur dans 1 cas sur 14, avec 4 cas sur 28 conformes. | Garder les essais séparés par réserve et vérifier les pointes avec assez de mesures datées et des réceptions réelles. |
| R13 Replanifier · témoin | Deux [plans physiques du lendemain](../science/validation/planning/replan42/README.md) repartent du même état reconstitué, en conservant J1. Le choix dépend du tarif annoncé à minuit. Le [rejeu à pas de 150 s](../science/validation/planning/replan50/README.md) confirme les choix sur le profil initial. Avec la pointe décalée, le classement passe depuis le [report du défaut de masse](../science/validation/planning/report55/README.md). | Les [mesures tardives](../science/validation/planning/replan49/README.md) laissent une erreur de demande. Élargir le choix de commandes et tester une demande indépendante. |
| R14 Alerter · témoin | Les [35 rejeux](../testing/surveillance47/README.md) donnent 58 alarmes localisées sur 70 pertes et un écart secondaire pour chacune des 12 autres. Un biais commun donne aussi deux faux écarts. | Vérifier les sources indépendantes, décaler les défauts, mesurer les temps de réception avec des horloges distinctes. |
| R15 Continuité · témoin | [Journal SQLite et lecture locale](../testing/surveillance42/README.md). Après un arrêt entre réception et acquittement, 30 reçus uniques dans l’ordre et la date initiale préservée. La [copie en service](../testing/reprise49/README.md) conserve 12 reçus après perte du support. Le [secours après transfert](../testing/reprise50/README.md) retrouve 30 reçus après perte du support primaire, sur un même hôte. [Quatre arrêts d’export](../testing/reprise50/interruption.md) vérifient le rôle de la marque finale. | Perte du site en cours de transfert et basculement entre sites. |

### F4 · Extensions

| Usage | Vérification et décision | Prochain contrôle |
|---|---|---|
| R16 Formation · témoin | [Séance isolée](../testing/formation-e01.md), horloge et débriefing. | Deux personnes, décisions libres, pauses et évaluation indépendante de la reprise. |
| R17 Racleur · témoin | [Deux passages de Delft](../science/validation/racleur-e02/README.md), retard de 1,48 s à vitesse calculée sur la densité amont. | Tester un modèle de vitesse variable sur un autre trajet avec frottement documenté. |
| R18 H₂ et CO₂ · témoin | [Propriétés pures](../science/validation/special-gas/e03/README.md), 14 densités H₂ sur 151 hors incertitude. | Réserver des états proches des limites, tester explicitement les refus de phase et les équipements. |
| R19 Énergie · témoin | [Rapport Foothills](../science/validation/comptage-e04/foothills/README.md), 16 jours compatibles avec les arrondis, 15 désaccords après décalage. | Établir la traçabilité distincte du PCS, des volumes et de l’énergie avant de qualifier le comptage. |
| R20 Distribution · témoin | [Six études de cascade](../science/validation/distribution/e05/cascade/README.md), inversion et saturation vérifiées face à la solution indépendante. | Passer du régime permanent à la fermeture puis à la reprise avec une dynamique de détendeur documentée. |
| R21 Accident · ouvert | La [fiche de formation](../science/validation/transient/e06/README.md#préparer-le-tracé-dun-exercice) contrôle le tracé et l’orifice. Les [temps de passage de cuve](../science/validation/transient/e06/cuve/etude/README.md) sont accessibles depuis le navigateur et la CLI. Les [retours d’onde sur air](../science/validation/transient/e06/retours47/README.md) révèlent des désaccords après réflexion. Le [tube isolé](../science/validation/transient/e06/tube49/README.md) permet de confronter la détente idéale au [banc avec paroi](../science/validation/transient/e06/tube49/paroi/README.md) sur 16 capteurs. Les [délais mesurés sur vingt branches](../science/validation/transient/e06/branches50/README.md) restent en désaccord sur 11 cas sur 24 en adiabatique, puis [12 cas sur 24](../science/validation/transient/e06/branches51/README.md) avec une section effective plus petite. | Garder le refus de rupture en conduite. Acquérir les conditions d’ouverture et les séries synchronisées de pression et de température sur branches en détente forte. |
| R22 Installation · témoin | [Linux en conteneur](../testing/deploiement-e07.md) et [API vierge protégée](../testing/passation40/rejeu.md). | Répéter installation, montée de version et retour arrière sur chaque cible retenue. |
| R23 Hydrates · témoin | [Dissociation](../science/validation/hydrates-e08/validation40/README.md), 22 points compatibles dans le domaine. Les [deux nouvelles mesures de rosée](../science/validation/hydrates-e08/rosee42/README.md) donnent des écarts de −3,08 et −4,03 K. La [comparaison sur 48 équilibres CH₄ et CO₂](../science/validation/hydrates-e08/melanges50/README.md) maintient le refus des mélanges. | Garder la rosée fournie et le refus des mélanges. Éprouver une fermeture d’équilibre multicomposant avant toute extension. |

## Ordre de poursuite avec les données ouvertes

1. **R11 à R13.** Faire varier les paramètres et le maillage de la référence, avec une demande inconnue et des mesures tardives. Garder la persistance et la veille dans chaque comparaison.
2. **R14 et R15.** Exercer la reprise entre sites, avec une source indépendante pour les événements postérieurs à la copie. Tester la diversité effective des mesures.
3. **R03, R05 et R08.** Encadrer l’instant où la pression franchit sa limite. Conserver séparément les contraintes d’origine et celles de l’étude. Contrôler le scénario de grande taille sur une autre nomination.
4. **R21 et R23.** Isoler les erreurs de propriétés et de mesure avant de modifier les corrélations. Exiger une expérience des branches après réflexion pour conclure sur une rupture.

## Ce qui demande un tiers

La passation F1 et l’exercice de formation F4 peuvent se faire sur le corpus
public. Leur intérêt dépend de décisions humaines indépendantes. Les jeux
d’exploitation datés, les caractéristiques propres des installations et
la chaîne de mesure sont nécessaires pour qualifier un usage chez un opérateur
précis. Une comparaison directe des temps avec SIMONE exige les mêmes
réseaux, commandes, tolérances, sorties et ressources sur les deux moteurs.
Les chiffres ci-dessus ne supposent aucun accès à ces éléments.
