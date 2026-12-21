# Jusqu’où peut-on aller avec des données publiques ?

**Décision au 21 décembre 2026.** Les [23 usages](plan-implementation-simone.md#registre-des-23-usages)
ont été examinés. Les 22 témoins existants et les six lots partiels sur 54
restent au même niveau de qualification. Aucune des quatre familles ne
satisfait encore sa recette de remplacement. Le [tableau des écarts](ecarts-simone.md)
décrit les fonctions que l’éditeur rend publiques et les critères de sortie.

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
| R03 Manœuvre | Le [cas initial](../science/validation/transient/r03-web/reproduction.md) échoue à 64 mailles. La [reprise en Euler](../science/validation/transient/r03-web/raffinement/README.md) explique l’écart à 8 s. Les six nouvelles trajectoires respectent les seuils numériques. | Tester la réflexion et les changements de mode sur réseau actif. Le manque de pression en aval subsiste. |
| R04 Compression | [Station sur le 40](../science/validation/transient/b14/r04_station40.md) et [station 5 sur le 582](../science/validation/planning/decision38/README.md) à service imposé. | Tester passage en butée et reconfiguration série ou parallèle face à une carte indépendante. |
| R05 Autonomie | [Cuve couplée](../science/validation/transient/r05/pipe/day24/README.md), limite et reprise sur 24 h. | Porter l’épreuve dans le parcours réseau, dater la première limite, comparer au témoin à trois résolutions. |
| R06 Rapport | [Écart à la pointe](../testing/passation40/rejeu.md), valeur, nœud, instant et couverture contrôlés dans Chromium et dans le rapport. | Faire expliquer sans aide la décision à partir du seul dossier réouvert. |

### F2 · Planifier et dimensionner

| Usage | Vérification et décision | Prochain contrôle |
|---|---|---|
| R07 Mélanges | [CH₄ et H₂](../science/validation/h2-binary-thermophysics/README.md), 62 densités sur 391 en dehors de l’incertitude publiée. | Séparer biais thermodynamique, transport et mesure en réservant des compositions entières. |
| R08 Échelle | [Trois changements minimaux](../science/validation/transient/c05/repair/README.md) pour le secteur 110, 51 vérifications hydrauliques locales sur 17 scénarios. | Résoudre un réseau dérivé explicite avec ses décisions modifiées. Garder le refus des cycles d’origine et distinguer le déstockage sur 24 h. |
| R09 Coût | [Régulateur 21](../science/validation/planning/decision38/README.md), le tarif horaire inverse le classement à service inchangé. Le calcul à 150 s exige de resserrer Newton pour passer le bilan. | Étendre les commandes, avec bornes de coût et recherche de configurations réalisables. |
| R10 Capacité | [Distribution maillée](../science/validation/distribution/e05/cascade/README.md), le diamètre change le verdict de livraison au même débit. | Ajouter défaillance de machine et profils de pointe, compter le service perdu par client. |
| R11 J et J+1 | [Stock sur sept jours](../science/validation/transient/b13/pointes/campagne/stock/README.md), retour à 24 h puis déficit cumulé de 1 719 t. [Sept consignes ajustées](../science/validation/transient/b13/pointes/campagne/stock/grilles.md), déficit final inférieur à 350 kg et rejeu de la semaine en 37,25 s. La [seconde semaine](../science/validation/transient/b13/pointes/campagne/stock/quinzaine.md) respecte la cible avec une extrapolation à demande prévue. La pointe imprévue de J8 fait sortir le stock de la bande. La replanification le rétablit à J9 sans modifier le passé simulé. | Reprendre depuis un état estimé et vérifier les bilans de masse et d’énergie sur plusieurs jours avec compression active. |

### F3 · Exploiter des observations

| Usage | Vérification et décision | Prochain contrôle |
|---|---|---|
| R12 Estimer | [Débit moyen reconstruit](../science/validation/series/h2-simnet-transfert/stock-horodate/README.md), erreur maximale 0,1294 kg/s sur le témoin daté. Le débit instantané H₂-SimNet reste en échec. | Exiger les horloges de mesure et de réception pour une série indépendante. Tester aussi le jour atypique. |
| R13 Replanifier | [D08](../testing/transport-plan-d08.md) démarre depuis l’estimation d’une conduite à l’ouverture de J. | Geler une coupure plus tardive et contrôler tout le passé après reprise du calcul sur réseau actif. |
| R14 Alerter | [Stocks indépendants](../testing/r14-inventaires.md), six pertes détectées sur neuf, une fausse alerte, 240 s au pire pour une cible de 120 s. Maintenir le mode expérimental. | Distinguer défaut de débit et perte avec une deuxième voie réellement indépendante ou signaler l’ambiguïté. |
| R15 Continuité | [Reprise D09](../testing/continuite-d09.md) en environnement simulé. | Coupler l’admission, la file, la détection et la publication avec interruption. Mesurer le délai jusqu’au destinataire de test. |

### F4 · Extensions

| Usage | Vérification et décision | Prochain contrôle |
|---|---|---|
| R16 Formation | [Séance isolée](../testing/formation-e01.md), horloge et débriefing. | Deux personnes, décisions libres, pauses et évaluation indépendante de la reprise. |
| R17 Racleur | [Deux passages de Delft](../science/validation/racleur-e02/README.md), retard de 1,48 s à vitesse calculée sur la densité amont. | Tester un modèle de vitesse variable sur un autre trajet avec frottement documenté. |
| R18 H₂ et CO₂ | [Propriétés pures](../science/validation/special-gas/e03/README.md), 14 densités H₂ sur 151 hors incertitude. | Réserver des états proches des limites, tester explicitement les refus de phase et les équipements. |
| R19 Énergie | [Rapport Foothills](../science/validation/comptage-e04/foothills/README.md), 16 jours compatibles avec les arrondis, 15 désaccords après décalage. | Établir la traçabilité distincte du PCS, des volumes et de l’énergie avant de qualifier le comptage. |
| R20 Distribution | [Six études de cascade](../science/validation/distribution/e05/cascade/README.md), inversion et saturation vérifiées face à la solution indépendante. | Passer du régime permanent à la fermeture puis à la reprise avec une dynamique de détendeur documentée. |
| R21 Accident | [Méthane et argon](../science/validation/transient/e06/detente/groves/README.md), 53 points de forme, extérieurs au solveur. Les échecs sur azote demeurent. | Exiger une ouverture mesurée, des pressions synchronisées et une référence couvrant le régime sonique. Conserver le refus du produit. |
| R22 Installation | [Linux en conteneur](../testing/deploiement-e07.md) et [API vierge protégée](../testing/passation40/rejeu.md). | Répéter installation, montée de version et retour arrière sur chaque cible retenue. |
| R23 Hydrates | [Semenov](../science/validation/hydrates-e08/semenov/README.md), six mesures compatibles sur six encadrées, six hors pression. | Tester séparément la rosée et les frontières triphasées sur de nouveaux mélanges. Garder les exclusions. |

## Ordre de poursuite avec les données ouvertes

1. **R11, R04 et R09.** Le pas affiné tient sur le 135, qui fonctionne en dérivation. Le choix économique tient sur le 582, avec compression. Une preuve commune doit conserver les mêmes demandes par client, intégrer les achats par créneau et restituer masse et énergie sur plusieurs jours avec compression. Arrêter le classement au premier bilan refusé.
2. **R12 à R15.** Réunir les témoins sur une même horloge. Une perte sans observations ne permet pas de garantir une localisation. Mesurer séparément retard de données, détection et publication. Compter aussi les abstentions, les ambiguïtés et les faux positifs.
3. **R03, R05 et R20.** Reprendre les commandes en réseau avec le réservoir et la régulation en butée. Figer les dates et les tolérances sur un nouveau scénario avant son exécution. Le changement de maillage exploratoire ne constitue pas un essai à l’aveugle.
4. **R08, R17, R18, R21 et R23.** Vérifier les conditions aux limites, les propriétés et l’instrumentation avant tout calcul long. Écarter les données utilisées pour ajuster une loi de sa validation indépendante.

## Ce qui demande un tiers

La passation F1 et l’exercice de formation F4 peuvent se faire sur le corpus
public. Leur intérêt dépend de décisions humaines indépendantes. Les jeux
d’exploitation datés, les caractéristiques propres des installations et
la chaîne de mesure sont nécessaires pour qualifier un usage chez un opérateur
précis. Une comparaison directe des temps avec SIMONE exige les mêmes
réseaux, commandes, tolérances, sorties et ressources sur les deux moteurs.
Les chiffres ci-dessus ne supposent aucun accès à ces éléments.
