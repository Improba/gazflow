# Fonctionnalités et modes d’usage

[Accueil](../README.md) · [Démarrage](quickstart.md) · [Choisir une étude](parcours.md) · [Sources](sources.md) · [Limites](science/limitations.md)

GazFlow calcule les pressions, les débits, le stock et, sur demande, la
température et la composition du gaz dans un réseau de transport. Il sert aux
études hors ligne, sur des conduites intactes, en gaz monophasique et en
régime subsonique.

## Modes d’usage

| Mode | Pour quoi faire | Disponibilité |
|---|---|---|
| **Web** | Interface complète dans le navigateur, archives partagées, file de calcul, rôles facultatifs | Sur `main`, avec Docker. [Démarrage](quickstart.md) · [Serveur partagé](../deployment/README.md#serveur-web) · [Accès protégé](testing/access-and-restore-d06.md) |
| **Ligne de commande** | Calcul par fichier JSON, sans serveur ni navigateur | Sur `main`. [Commandes](quickstart.md#calculer-en-ligne-de-commande) |
| **API REST** | Intégration à un autre outil, mêmes calculs que l’interface | Sur `main`. [Guide](architecture/api-v2.md) · [Contrat OpenAPI](contracts/openapi-v2.yaml) |
| **Bureau** | Même interface et même moteur, sur un poste Linux ou Windows, sans Docker | Disponible, installateurs Linux et Windows avec IPOPT. [Installation et construction](../deployment/README.md#application-de-bureau) |

La ligne de commande ne couvre pas toute l’interface.

| Commande | Étude |
|---|---|
| `gazflow-back run` | Régime stationnaire, vérification d’une nomination (avec IPOPT), transitoire |
| [`gazflow-back stock`](quickstart.md#rétablir-le-stock-par-les-consignes-des-sources) | Ajustement des rampes de pression ou de débit aux entrées pour atteindre un stock cible, puis vérification à pas plus fin. Commande locale hors mode protégé. |
| `gazflow-back vessel` | Décharge d’une cuve |
| `gazflow-back tube` | Onde de détente dans un tube d’azote isolé |
| `gazflow-back replay-shift` | Rejeu d’une relève de surveillance synthétique |
| `gazflow-back backup` et `restore` | Sauvegarde et restauration de la base |
| `gazflow-pipe` | Fermeture sur une conduite isolée |
| `tables-import`, `gaslib-to-tables`, `cartography-import` | Contrôle et conversion de réseaux |
| [`gazflow-campaign.py`](testing/campaigns-b11.md) | Dépôt et suivi de calculs en série sur un serveur démarré |

La comparaison de nominations, la capacité, les indisponibilités N-1, la
calibration et le plan J/J+1 passent par l’interface ou l’API.

## Réseau

| Fonction | Détail |
|---|---|
| Importer | GasLib (`.net`, `.cs`, `.scn`), [tables CSV](architecture/import-tables.md), [couches cartographiques](architecture/cartographic-import.md) CSV, GeoJSON ou Shapefile |
| Ouvrages | Conduites, conduites courtes, vannes, clapets, résistances, régulateurs, vannes à Cv, stations de compression |
| Voir | Carte Cesium si les coordonnées sont géographiques, schéma sinon |
| Modifier | Ajouter un ouvrage, séparer une conduite, comparer le brouillon à une [révision conservée](testing/network-editor-b08.md) |
| Exporter | Tables CSV du réseau |

## Études stationnaires

| Fonction | Ce que l’on obtient |
|---|---|
| Régime établi | Pressions absolues, débits signés, marges et mode de chaque organe |
| [Vérifier une nomination](science/model/08-nova.md) | Point vérifié par un second calcul hydraulique, impossibilité démontrée ou faisabilité indéterminée |
| Comparer deux nominations | Verdicts et marges sur le même réseau |
| Capacité à une sortie | Plus grande part testée et vérifiée, jusqu’au facteur demandé |
| Indisponibilités N-1 | Conduite, vanne, régulateur, station, machine ou entrée retirée une à une, avec commandes figées ou réajustées |
| [Calibrer](science/model/09-calibration.md) | Rugosité ou efficacité par groupe de conduites, à partir de pressions et de débits, avec intervalles et diagnostic d’identifiabilité |

Vérification de nomination, comparaison, capacité et N-1 demandent un moteur
compilé avec IPOPT, ce que fait l’image serveur.

## Stations et régulateurs

| Fonction | Détail |
|---|---|
| Commande d’une station | Arrêt, dérivation ou service |
| Consigne en service | Pression aval, pression amont, débit, rapport de pression ou vitesse d’une machine |
| [Niveau de modèle](science/model/04-station-control.md#niveaux-de-modélisation) | Libre, enveloppe générique ou catalogue détaillé : turbocompresseurs et compresseurs à piston, étages, configurations |
| [Entraînement](science/model/04a-drives.md) | Turbine à gaz, moteur à gaz ou moteur électrique, avec consommation et prélèvement de combustible |
| Régulateur | Service, dérivation, fermeture ou Cv effectif |

Les modèles libre et générique donnent une puissance de préétude, sans
consommation d’entraînement.

## Études transitoires

| Fonction | Détail |
|---|---|
| Journée ou plusieurs jours | Pas adaptatif, stock en conduite, extrema relevés à chaque fin de pas |
| Profils | Débits, pressions, compositions et températures d’injection, en paliers ou linéaires |
| Manœuvres | À une date donnée, ou sur un [seuil de pression ou de débit](testing/transient-timeline-b09.md) avec délai et réarmement |
| [Qualité du gaz](science/model/06-quality-energy.md) | Suivi des 21 constituants, origine du gaz livré, pouvoir calorifique et indice de Wobbe |
| [Composition et hydraulique](science/model/06a-transient-quality-coupling.md) | Résolues ensemble à chaque étape par défaut |
| [Thermique](science/model/05-thermal.md) | Échange avec le sol, travail de pression, refroidissement en détente, inertie facultative de la paroi et du sol |
| [Stockage des conduites](science/model/02-pipe.md#stockage-à-relaxation-thermique) | Une seule loi par défaut pour les manœuvres rapides et les journées, où l’écart de température du gaz relaxe vers la paroi : célérité adiabatique pour une manœuvre rapide, isotherme pour une variation lente, sans réglage (avec la thermique couplée, l’échange est celui de son modèle thermique) ; `pipe_storage: isothermal` ou `isentropic` en gardent les limites |
| Analyse | Courbes liées, profil le long d’un chemin, carte temporelle, liste des contraintes, table CSV |
| Comparaison | Écart entre deux journées aux instants communs, lecture du stock par tranches de 24 h |

## Planification

| Fonction | Détail |
|---|---|
| [Plan J/J+1](testing/transport-plan-c10.md) | État daté, nominations et prévision de soutirage, puis renomination ou indisponibilité à partir d’une date de coupure |
| Coût | Achats, stock, électricité et charges déclarés, comparés seulement à service et stock équivalents |
| [Calculs par lot](testing/campaigns-b11.md) | File durable, annulation et reprise après arrêt |

## Études isolées

Elles portent sur un appareil ou un tube seul, sans lien avec le réseau du
formulaire.

| Étude | Résultat |
|---|---|
| [Autonomie d’un réservoir](science/validation/transient/b07-reservoir.md) | Date du premier contact avec une limite et déficit |
| [Décharge de cuve](science/validation/transient/e06/cuve/etude/README.md) | Pression et masse, avec ou sans échange de chaleur |
| [Fermeture sur une conduite](science/validation/transient/ondes/suivi/commande.md) | Propagation du front et seuil |
| [Tube d’azote](science/validation/transient/e06/tube49/README.md) | Première onde de détente aux capteurs |
| [Fiche d’exercice de rupture](parcours.md#préparer-un-exercice-de-rupture) | Géométrie de l’incident, aucun calcul d’accident |
| [Profil d’hydrates](testing/hydrates-e08-profile.md) | Lecture d’états locaux en méthane et eau pure |

## Dossiers et traçabilité

| Fonction | Détail |
|---|---|
| Identité du calcul | Empreintes du réseau et des conditions, version du moteur, options du modèle |
| Archives | Export JSON, dossier ZIP rejouable sur une autre installation pour les transitoires |
| Approbation | Relecture et approbation d’une version en accès protégé |
| Surveillance | Lecture d’un relevé de bilans, d’alarmes et d’écarts de comptage déjà rejoué |

## Outils de recherche

Ces calculs existent en bibliothèque Rust ou en scripts. Ils n’ont pas de
formulaire dans l’interface et leurs essais restent partiels.

- [Estimation d’état](science/model/12-offline-estimation.md) sur une conduite ou un [réseau passif maillé](science/model/estimation-d02-mesh.md)
- [Prévision de la demande](testing/forecast-d03/README.md) et [anticipation](testing/anticipation-d04.md)
- [Suivi d’un racleur](science/model/pig-tracking-e02.md) à vitesse prescrite
- [Comparaison de renforcements](science/validation/nominations/c08/README.md) sur réseaux passifs
- [Comptage d’énergie](science/model/comptage-energie-e04.md) par intervalle
- [Raffinement des classes de composition](science/model/sensibilite59.md#raffinement-spatial-des-classes-de-composition) sur des conduites choisies, avec conservation du réglage à la reprise
- [Choix des conduites à partir du permanent et plafonnement du pas après manœuvre](science/model/raffinement61.md) dans l'API Rust du noyau
- [Transport de composition indexé](science/model/transport63.md) en option, en série ou sur deux blocs sous quota, lorsque le graphe des organes sans stockage le permet
- [Démarrage thermique multicouche](science/model/demarrage60.md) avec observation au fil des pas et amortissement facultatif du pas suivant
- [Pilotage de simulations externes](science/model/stock60.md) pour les études avec une initialisation ou des instruments propres au banc

## Modèles disponibles

| Sujet | Choix | Par défaut |
|---|---|---|
| [Équation d’état](science/model/01-gas.md) | GERG-2008, gaz parfait, Papay, AGA linéaire | GERG-2008 |
| [Frottement](science/model/02-pipe.md) | Colebrook-White, Hofer, Nikuradse | Colebrook-White |
| [Gaz](science/model/01-gas.md) | Méthane pur (G20), G25, gaz H, gaz B, mélanges à 10, 20, 50 et 100 % d’hydrogène, ou composition saisie | Gaz H dans les formulaires |
| [Stockage des conduites en transitoire](science/model/02-pipe.md#stockage-à-relaxation-thermique) | Relaxation thermique, isotherme, isentropique (hors thermique couplée) ; choix par `model_options.pipe_storage`, sans champ dans le formulaire | Relaxation thermique |
| [Intégration en temps](science/model/07-numerics.md) | Euler implicite, TR-BDF2 | Euler implicite dans le noyau |
| [Assemblage de Newton en transitoire](science/model/newton60.md) | Choix interne, référence imposable en Rust | Auto sur les étages TR-BDF2 admissibles à gaz fixe et GERG tabulé, référence ailleurs |
| [Couplage de la composition](science/model/00-conventions.md) | Prédite, ou en retard d’un pas pour rejouer un ancien calcul | Prédite |

## Ce que GazFlow ne fait pas

- Conduite du réseau en temps réel ou décision de sécurité.
- Rupture, écoulement sonique ou diphasique dans un réseau.
- Démarrage mécanique d’une machine ou réponse de son contrôleur.
- Comptage certifié.

Aucune comparaison à des mesures d’exploitation sur un réseau complet, ni à
une installation de SIMONE, n’a été faite. Les comparaisons à SIMONE utilisent
des [résultats publiés](sources.md#résultats-publiés-de-simone).
[Preuves par domaine](science/validation/README.md)
