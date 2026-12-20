# GazFlow

GazFlow `1.0.0-rc` est un simulateur de réseaux de gaz pour les études de transport et de distribution. Le moteur v2 calcule pressions, débits et linepack à partir d’un réseau typé, de conditions aux limites et des commandes d’ouvrages. Il conserve les hypothèses, les références de comptage et les diagnostics avec les résultats. [Modèle scientifique et validation](docs/science/README.md)

## Études et interface

Pour repérer les tronçons où des hydrates sont possibles, ouvrir
**Dossiers → Archives d’étude** et charger le [profil de 20 km](docs/science/validation/hydrates-e08/profil.json).
Le filtre des cas indéterminés distingue les mesures manquantes des
désaccords expérimentaux. La [préparation du profil](docs/science/validation/hydrates-e08/README.md#localiser-les-états-sur-le-réseau)
nécessite des états locaux en méthane et eau pure. Ce repérage ne prédit
pas une obstruction.

Pour examiner la propagation d’une fermeture, ouvrir **Étude transitoire**,
puis **Fermeture sur une conduite isolée**. Charger l’exemple de fermeture, modifier
le seuil si nécessaire et calculer. Vérifier séparément la limite basse,
l’instant de fermeture et le stock final. Cette [méthode par caractéristiques](docs/science/validation/transient/ondes/suivi/commande.md)
concerne une conduite idéale au repos. Le solveur de réseau reste distinct.

Pour comparer deux journées, retenir un calcul comme référence puis sélectionner le nœud observé dans la variante. Le [rapport de comparaison](docs/testing/etude-b14.md) conserve le plus grand écart aux instants publiés en commun.

Le [mode protégé](docs/testing/access-and-restore-d06.md) demande un jeton personnel à l’ouverture. Le rôle apparaît dans le volet de navigation. Dans **Archives**, l’équipe peut examiner puis approuver la version exacte d’un résultat. Par défaut, une base neuve est locale et anonyme. Réserver son accès à un environnement isolé.

Depuis le résultat de la nomination, **Ouvrir dans les archives** retrouve directement l’étude. La liste des études récentes accepte le repère abrégé affiché à l’écran, un fragment ou l’identifiant complet.

Le champ JSON des **Archives d’étude** permet aussi de consulter la synthèse déclarative du lecteur indépendant pour la [comparaison GasLib-40 à demande inchangée](docs/science/validation/transient/b14/choix40.md).

La navigation regroupe les questions de faisabilité, la planification, les opérations sur le réseau et les dossiers. Sur petit écran, le menu en haut à gauche se superpose à l’étude et la page garde toute sa largeur. La sélection du réseau de travail est commune aux pages dans cet onglet. Seul son identifiant passe d’un formulaire à l’autre. Les résultats restent attachés à leur révision.

- **Étude de réseau** propose le calcul stationnaire et la validation de nominations (NoVa). Le calcul stationnaire demande une référence de pression absolue et des conditions de débit explicites. NoVa distingue une nomination vérifiée par un rejeu hydraulique, une infaisabilité prouvée et une recherche sans point vérifié. Le journal de l’étude donne les décisions évaluées et leurs diagnostics. L’option de combustible permet à l’entrée de référence de couvrir aussi le gaz combustible des stations calculé au rejeu. Pour reproduire les deux démonstrations GasLib-11, sélectionner **G20, méthane pur** et suivre le [parcours de démarrage](docs/quickstart.md#4-valider-une-nomination).
- Depuis le résultat de **Étude de réseau**, **Simuler une journée** ouvre le même réseau dans l’étude transitoire, y compris après réouverture depuis les archives. Le calcul demande une nouvelle configuration.
- **Comparer les nominations**, **Capacité par sortie** et **Indisponibilités N-1** utilisent les nœuds, les nominations et les ouvrages du réseau. Les pressions des champs guidés sont affichées en bar absolus. La configuration JSON reste disponible en unités de l’API. [Parcours et vérifications](docs/testing/parcours-etude.md).
- Les [stations de compression](docs/science/model/04-station-control.md#niveaux-de-modélisation) peuvent utiliser une consigne libre, une enveloppe générique ou un catalogue détaillé. Les puissances simplifiées excluent la consommation de l’entraînement.
- La [chronologie transitoire](docs/testing/transient-timeline-b09.md) traduit une journée locale en secondes écoulées. Elle accepte des profils de débit et de pression, des compositions, des manœuvres programmées et des déclenchements sur seuil.
- Dans **Étude transitoire → Options avancées → Paramètres physiques et numériques**, préciser le gaz, la température, le maillage et les pas lorsque l’étude le demande. **Appliquer les paramètres** met à jour le modèle de la journée. L’éditeur JSON conserve l’accès aux autres options. [Saisie et recette](docs/testing/transient-timeline-b09.md#paramétrer-le-modèle-sans-json)
- **Étude transitoire** intègre le système d’Euler 1D, en isotherme ou avec suivi de température et de composition. Par défaut, la vue et l’archive conservent tous les pas acceptés. Le champ **Résultats à conserver** permet de choisir des sorties régulières ou l’état final seul. Les résultats incluent la pression absolue et le linepack. Dupliquer une journée permet de modifier le soutirage et de comparer les pressions aux mêmes instants. Le bilan localise aussi les extrema des pas acceptés entre deux sorties. Le panneau **Stations sur les pas acceptés** distingue débit livré, débit de combustible et minima par contrainte, y compris hors grille. La vue calcule les marges aux bornes du réseau sur les seules sorties publiées. Les bornes de nomination sont examinées séparément dans la recette GasLib-11. Le [parcours ODRÉ](docs/quickstart.md#comparer-deux-journées) illustre la différence sur une conduite fictive. Le dossier d’étude ZIP permet le rejeu hydraulique sur une installation vierge. [Produire les trois dossiers de démonstration](docs/science/validation/demo/README.md)
- Le volet **Autonomie d’un réservoir** de l’étude transitoire calcule le premier contact avec une limite, la variation de stock et le déficit de soutirage d’un réservoir idéal autonome. Le dossier local permet de relire les paramètres et de relancer le calcul. [Hypothèses et témoin R05](docs/science/validation/transient/b07-reservoir.md)
- Dans **Carte et révisions → Éditer**, ajouter des ouvrages, séparer une conduite et comparer le brouillon aux [révisions conservées sur le serveur](docs/testing/network-editor-b08.md). Deux onglets permettent de travailler sur les connexions ou les coordonnées.
- Dans **Planification → Plan de transport J/J+1**, charger un état daté et les nominations. Une prévision D03 émise avant le début de J peut compléter les soutirages. Geler la référence, puis essayer une renomination ou l’indisponibilité d’un ouvrage. Vérifier que tous les pas concordent jusqu’à la coupure. Si une ancienne étude ne permet pas cette vérification, rejouer les plans avant de comparer leurs coûts. Avec un état stationnaire en qualité et des données économiques déclarées, l’écart C09 est disponible quand le service de chaque client et le stock sont comparables. Le dossier exporté conserve les variantes et la révision pour le rejeu. [Recette du plan](docs/testing/transport-plan-c10.md)
- Le volet **Comparer deux plans sur 49 h** du plan J/J+1 lit le rapport GasLib-40 et son empreinte transmise séparément. Il montre la coupure, le service contrôlé, les stocks, le combustible et le motif du coût indisponible. [Produire le rapport de reprise](docs/science/validation/planning/plan49.md#relire-le-rapport-dans-gazflow)
- Le plan J/J+1 accepte l’état estimé sur la conduite du banc D04 après rejeu D07. Un plan convergé peut être archivé pour décision dans le catalogue. [Recette sur état estimé](docs/testing/transport-plan-d08.md)
- Dans [Analyse des résultats](docs/testing/transient-analysis-b10.md), sélectionner un dépassement pour retrouver son instant et son ouvrage. Les vues par chemin, les courbes XY, la carte temporelle et la table CSV utilisent les sorties détaillées disponibles.
- Dans **Étude transitoire → Journées avec compression**, charger le fichier vérifié de la campagne B14 ou B14-BIS et choisir l’un des trois scénarios synthétiques sur GasLib-11, 40 ou 135. Le volet indique la campagne et affiche les consignes horaires. Pour B14-BIS, il indique aussi le réglage de chaque étude. Lire le diagnostic d’équilibre initial, le statut, les marges et le dernier stock disponible. Transmettre les ZIP et le fichier de campagne d’origine pour que le second ingénieur puisse retrouver la variante à partir des entrées archivées, y compris après un refus. Après le rejeu, l’adresse permet de rouvrir le résultat sur le même serveur. Joindre de nouveau le fichier `.b14` après rechargement pour retrouver la variante. [Guide de contrôle et de rejeu B14](docs/testing/etude-b14.md)
- Avec le fichier B14 v1 vérifié sur GasLib-11, **Précision renforcée** permet d’essayer la tolérance relative de 1e-10. Le résultat et son rejeu indiquent ce réglage. Les critères du banc s’appliquent à chaque calcul. [Guide B14](docs/testing/etude-b14.md)
- Le fichier **B14-SERVICE** propose trois journées sur GasLib-11. Sur la pointe, **Consignes horaires et provenance** affiche aussi le profil de vitesse de CS02. Pour retrouver le réglage de la journée après rejeu du ZIP, joindre le fichier de cette campagne. [Guide B14](docs/testing/etude-b14.md)
- **Carte et révisions** affiche le réseau et les résultats archivés dans Cesium et en schéma. Le schéma s’ouvre automatiquement si des coordonnées géographiques manquent. L’édition d’un réseau vérifie l’empreinte de la version ouverte.
- Les rubriques **Réseau**, **Faisabilité**, **Planification** et **Dossiers** couvrent les imports GasLib, cartographiques et [par tables CSV](docs/architecture/import-tables.md), le réexport des tables, l’étude N-1, la capacité, le calage sur des mesures, la comparaison, les études en série et les archives. Chaque calcul v2 publie son identifiant et son estampille. Les archives JSON historiques restent consultables avec leur indication de version.
- Les minima d’entrée GasLib déclarés à 0 bar sont présentés pour décision avant l’import. La revue liée au fichier d’origine est exportable et les valeurs appliquées sont conservées dans la révision du réseau. [Recette GasLib-39](docs/testing/corpus/README.md#gaslib-39-diagnostic-des-bornes-à-zéro)
- En mode protégé, les commandes de calcul, d’enregistrement et d’approbation suivent les droits indiqués par le serveur. Les pages de préparation et les résultats restent consultables. [Rôles et accès](docs/testing/access-and-restore-d06.md)

[Parcours de démarrage](docs/quickstart.md) · [Guide de l’API v2](docs/architecture/api-v2.md) · [Contrat OpenAPI](docs/contracts/openapi-v2.yaml)

Les [campagnes transitoires](docs/testing/campaigns-b11.md) peuvent être lancées en ligne de commande via le serveur local. La file SQLite garde les entrées, les blocs et les bilans. La reprise après perte du processus vérifie le préfixe par recalcul.

## Positionnement

GazFlow vise les études hors ligne et l’analyse comparative. Son périmètre couvre les conduites intactes, le gaz monophasique, les commandes algébriques des organes et les cas de validation documentés. Les décisions d’exploitation, la conduite en temps réel et les certifications demandent des outils et des éléments de vérification adaptés. En validation de nominations, les démonstrations GasLib-11 (jour et pointe avec G20 dans l’interface) et la nomination publiée de GasLib-40 obtiennent un point vérifié. Les nominations publiées de GasLib-135 et de GasLib-582 (`mild_618`) restent sans point vérifié.

Sur GasLib-4197, la [journée de transport sans réduction](docs/science/validation/transient/c05/README.md#journée-sans-réduction-du-17-décembre-2026)
atteint 24 h sous des commandes d’étude. À la fin, 701 pressions nodales
restent hors limites. La variante plafonnée à 256 parcelles par conduite
s’arrête avant 24 h. Le service reste à démontrer. [Limites du modèle](docs/science/limitations.md)

| Périmètre | GazFlow | SIMONE, capacités annoncées par l’éditeur |
|---|---|---|
| Hydraulique stationnaire et transitoire | Études isothermes ou couplées à la température et à la qualité, avec bilans et archives. | Simulation stationnaire et dynamique, réseau et équipements étendus. |
| Thermique et composition | Sol à température imposée, suivi de tranches, mélange nodal, PCS et Wobbe aux références déclarées. | Dynamique avec capacité thermique du milieu environnant, suivi de qualité et applications de comptage d’énergie. |
| Planification et conduite | Validation de nominations, capacités et indisponibilités par étude, avec rejeu indépendant du chercheur. | Planification et optimisation, conduite et estimation d’état en ligne, interfaces SCADA. |

[SIMONE Research Group, simulation](https://www.simone.eu/simone-simonesoftware-simulation.asp) · [SIMONE Research Group, simulation en ligne](https://www.simone.eu/simone-simonesoftware-onlinesimulation.asp) · [Validation de GazFlow et portée des comparaisons](docs/science/validation/README.md)

Les [comparaisons publiques avec SIMONE](docs/science/validation/benchmarks/reperes-publics.md)
distinguent les courbes sur 24 h et les essais sur conduites d’hydrogène.
La [documentation scientifique](docs/science/README.md) relie les hypothèses,
le code et les contrôles de chaque modèle.

## Installation et vérification

Docker et Docker Compose suffisent pour le parcours local.

```bash
./scripts/fetch_gaslib.sh GasLib-11
./scripts/dev.sh
```

L’interface est accessible à `http://localhost:9000` et le serveur à `http://localhost:3001`. Les routes de calcul sont sous `/api/v2`. La sonde de déploiement est `GET /api/health`. L’image serveur installe IPOPT et active `nlp-ipopt` pour NoVa, la capacité et N-1.

```bash
./scripts/fetch-import-corpus.sh
./scripts/fetch_test_corpus.sh
./scripts/ci.sh
./scripts/validation.sh validation
```

Le workspace Rust contient `gazflow-core` pour les calculs, `gazflow-io` pour les formats, `gazflow-study` pour préparer et exécuter les études transitoires à commandes fixées et `gazflow-server` pour l’API Axum. L’interface utilise Vue, Quasar et Cesium. Les commandes Cargo et npm se lancent dans les conteneurs. Les mesures de performance, y compris les cas hors budget, font partie de la validation. [Procédures de test](docs/testing/README.md) · [Numérique et performances](docs/science/model/07-numerics.md)

## Documentation

- [Architecture et contrat REST](docs/architecture/api-v2.md)
- [Équations et liens vers le code](docs/science/README.md)
- [Import cartographique](docs/architecture/cartographic-import.md)
- [Import par tables CSV](docs/architecture/import-tables.md)
- [Plan du noyau v2](docs/plans/plan-noyau-v2.md)
- [Archives du noyau 0.2.x](docs/archive/v1/README.md)

## Licence

Le code est publié sous la [GazFlow Public License v1.0](LICENSE). Son utilisation non commerciale par les particuliers et le monde académique est gratuite. Toute entreprise ou organisation doit obtenir une licence commerciale. [Licences et conditions](LICENSING.md) · [Licence commerciale](COMMERCIAL-LICENSE.md)
