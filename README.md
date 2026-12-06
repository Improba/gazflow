# GazFlow

GazFlow `1.0.0-rc` est un simulateur de réseaux de gaz pour les études de transport et de distribution. Le moteur v2 calcule pressions, débits et linepack à partir d’un réseau typé, de conditions aux limites et des commandes d’ouvrages. Il conserve les hypothèses, les références de comptage et les diagnostics avec les résultats. [Modèle scientifique et validation](docs/science/README.md)

## Études et interface

- **Études** propose le calcul stationnaire et la validation de nominations (NoVa). Le calcul stationnaire demande une référence de pression absolue et des injections massiques signées. NoVa distingue une nomination vérifiée par un rejeu hydraulique, une infaisabilité prouvée et une recherche sans point vérifié. Dans l’exemple `nominated_study`, qui explore pour chaque station le service, le by-pass forcé et l’arrêt, la démo du jour aboutit à un point vérifié par le rejeu hydraulique ; la page d’étude du front y propose, pour chaque station, la commande publiée et le by-pass forcé. La démo du jour (débits modérés) n’est vérifiée qu’avec les deux stations en by-pass forcé : en service, les machines tombent en pompage à ce débit. La démo de pointe (débits élevés, 46 barg minimum à `exit01`) n’a plus de point vérifié depuis la marge `NonnegativeHead` des consignes de vitesse (verdict `not_found`, quelle que soit l’ancre), alors qu’elle en avait un avec les deux stations en service avant cette marge ; écart ouvert. Une configuration avec une station arrêtée qui isole une composante n’est pas assemblable par le NLP (écart ouvert). Le rapport NoVa liste chaque configuration examinée et la raison de son rejet.
- **Transitoire** intègre le système d’Euler 1D, en isotherme ou avec suivi de température et de composition. La vue reçoit les pas acceptés, puis l’état de fin ou d’arrêt du calcul. Les résultats incluent la pression absolue et le linepack.
- **Carte** et **Espace d’étude** affichent le réseau et les résultats archivés dans Cesium et en schéma. L’édition d’un réseau vérifie l’empreinte de la version ouverte.
- **Outils** couvre les imports GasLib et cartographiques, l’étude N-1, la capacité, le calage sur des mesures, la comparaison, les études en série et les archives. Chaque calcul v2 publie son identifiant et son estampille. Les archives JSON historiques restent consultables avec leur indication de version.

[Parcours de démarrage](docs/quickstart.md) · [Guide de l’API v2](docs/architecture/api-v2.md) · [Contrat OpenAPI](docs/contracts/openapi-v2.yaml)

## Positionnement

GazFlow vise les études hors ligne et l’analyse comparative. Son périmètre couvre les conduites intactes, le gaz monophasique, les commandes algébriques des organes et les cas de validation documentés. Les décisions d’exploitation, la conduite en temps réel et les certifications demandent des outils et des éléments de vérification adaptés. [Limites du modèle](docs/science/limitations.md)

| Périmètre | GazFlow | SIMONE, capacités annoncées par l’éditeur |
|---|---|---|
| Hydraulique stationnaire et transitoire | Études isothermes ou couplées à la température et à la qualité, avec bilans et archives. | Simulation stationnaire et dynamique, réseau et équipements étendus. |
| Thermique et composition | Sol à température imposée, suivi de tranches, mélange nodal, PCS et Wobbe aux références déclarées. | Dynamique avec capacité thermique du milieu environnant, suivi de qualité et applications de comptage d’énergie. |
| Planification et conduite | Validation de nominations, capacités et indisponibilités par étude, avec rejeu indépendant du chercheur. | Planification et optimisation, conduite et estimation d’état en ligne, interfaces SCADA. |

[SIMONE Research Group, simulation](https://www.simone.eu/simone-simonesoftware-simulation.asp) · [SIMONE Research Group, simulation en ligne](https://www.simone.eu/simone-simonesoftware-onlinesimulation.asp) · [Validation de GazFlow et portée des comparaisons](docs/science/validation/README.md)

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

Le workspace Rust contient `gazflow-core` pour les calculs, `gazflow-io` pour les formats et `gazflow-server` pour l’API Axum. L’interface utilise Vue, Quasar et Cesium. Les commandes Cargo et npm se lancent dans les conteneurs. Les mesures de performance, y compris les cas hors budget, font partie de la validation. [Procédures de test](docs/testing/README.md) · [Numérique et performances](docs/science/model/07-numerics.md)

## Documentation

- [Architecture et contrat REST](docs/architecture/api-v2.md)
- [Équations et liens vers le code](docs/science/README.md)
- [Import cartographique](docs/architecture/cartographic-import.md)
- [Plan du noyau v2](docs/plans/plan-noyau-v2.md)
- [Archives du noyau 0.2.x](docs/archive/v1/README.md)

## Licence

Le code est publié sous la [GazFlow Public License v1.0](LICENSE). Son utilisation non commerciale par les particuliers et le monde académique est gratuite. Toute entreprise ou organisation doit obtenir une licence commerciale. [Licences et conditions](LICENSING.md) · [Licence commerciale](COMMERCIAL-LICENSE.md)
