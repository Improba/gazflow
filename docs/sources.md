# Sources des données et des modèles

[Accueil](../README.md) · [Fonctionnalités](fonctionnalites.md) · [Dossier scientifique](science/README.md) · [Matrice de validation](science/validation/README.md)

Cette page regroupe les sources principales. Chaque fiche de validation garde
ses références détaillées, avec la page ou la figure lue. Les gros jeux de
données ne sont pas dans le dépôt : des scripts les téléchargent.

## Réseaux et nominations

| Source | Contenu utilisé | Licence ou accès |
|---|---|---|
| [GasLib](https://gaslib.zib.de/data.html), Zuse Institute Berlin. Schmidt et al., *GasLib, A Library of Gas Network Instances*, [Data 2(4), 40, 2017](https://doi.org/10.3390/data2040040) | Réseaux de 11, 24, 40, 135, 582 et 4 197 nœuds, stations et nominations | CC BY 3.0 |
| [GasLibE-39](https://doi.org/10.5281/zenodo.22141135), Felix Hennings, et [sa thèse](https://doi.org/10.14279/depositonce-18303) | Réseau de 39 nœuds et dix nominations | CC BY 3.0 |
| [TRR154](https://www.trr154.fau.de/transient-data/), [dépôt des auteurs](https://github.com/TRR154/InstationaryGasNetworks) | États initiaux et conditions aux limites transitoires sur GasLib-11 et 40 | Données académiques |
| [SciGRID_gas IGGIELGN](https://zenodo.org/records/4767098) | Extrait de tracés pour l’essai de l’import cartographique | Voir la licence jointe au téléchargement |

Scripts : [fetch_gaslib.sh](../scripts/fetch_gaslib.sh),
[fetch-import-corpus.sh](../scripts/fetch-import-corpus.sh) et
[fetch_test_corpus.sh](../scripts/fetch_test_corpus.sh).

## Consommation

| Source | Contenu utilisé |
|---|---|
| ODRÉ, [distribution nationale](https://odre.opendatasoft.com/explore/dataset/conso-jour-nat-eldgrd-grt/), [distribution régionale](https://odre.opendatasoft.com/explore/dataset/courbe-de-charge-eldgrd-regional-grtgaz-terega/) et [centrales](https://odre.opendatasoft.com/explore/dataset/conso-horaire-cccg-nat/) | Formes de profils et essais de prévision, sans aucune pression mesurée. [Usage](testing/forecast-d03/README.md) |
| [ENTSOG, plateforme de transparence](https://transparency.entsog.eu/) | Débits journaliers publiés, essai de prévision. [Usage](science/validation/series/entsog-d03/README.md) |

## Mesures de laboratoire et séries simulées

| Source | Usage dans GazFlow |
|---|---|
| Munkejord et al., SINTEF, 2020, [données](https://doi.org/10.5281/zenodo.3928227), CC BY 4.0 | Détente d’azote en tube. [Comparaison](science/validation/transient/e06/tube49/mesures/README.md) |
| Dutton et Coverdill, 1997, [article](https://www.ijee.ie/articles/Vol13-2/ijee924.pdf) | Décharge de cuves d’air. [Comparaison](science/validation/transient/e06/cuve/README.md) |
| Castier et al., 2020, [données](https://data.mendeley.com/datasets/7vny6sh8j2/1), CC BY 4.0, et Jawad et al., 2020, [article](https://doi.org/10.1016/j.psep.2019.11.032) | Deux réservoirs reliés, repère pour les hypothèses. [Portée](science/validation/transient/b07-reservoir.md) |
| ThermoML, NIST, [densités CH₄/H₂](https://trc.nist.gov/ThermoML/10.1021/acs.jced.7b01125.html) | Équation d’état avec hydrogène. [Comparaison](science/validation/h2-binary-thermophysics/README.md) |
| NIST SRD 156, [équilibres d’hydrates](https://www.nist.gov/mml/acmd/trc/clathrate-hydrate-database) | Repérage d’hydrates. [Comparaison](science/validation/hydrates-e08/README.md) |
| Owuna, Chapoy, Ahmadi et Burgass, *Viscosity of Hydrogen and Methane Blends: Experimental and Modelling Investigations*, International Journal of Thermophysics 45, article 119, 2024, [article](https://doi.org/10.1007/s10765-024-03394-4), CC BY 4.0 | Quinze mesures de viscosité au capillaire (CH₄, mélanges CH₄/H₂, H₂). [Comparaison](science/validation/cases/viscosity-owuna/README.md) |
| PRONTO, [données](https://doi.org/10.5281/zenodo.1341583) | Estimation de mesures manquantes. [Essai](science/validation/series/pronto-d02/README.md) |
| MetroPT2, [données](https://doi.org/10.5281/zenodo.7766691), CC BY 4.0 | Estimation de mesures manquantes. [Essai](science/validation/series/metropt2-d02/README.md) |
| Yuan et al., [réseau ramifié d’air](https://zenodo.org/records/13927178) | Estimation d’un débit masqué. [Essai](science/validation/series/eng2s-d02/README.md) |
| H₂-SimNet V2, Senese et al., [séries simulées](https://doi.org/10.5281/zenodo.17871393), CC BY 4.0 | Estimation d’état, pas une mesure. [Essai](science/validation/series/h2-simnet/README.md) |

## Résultats publiés de SIMONE

GazFlow n’a pas été comparé à une installation de SIMONE. Deux publications
donnent des résultats de ce logiciel.

- Triangle de trois conduites, courbes sur 24 h relues dans un article.
  [Références et écarts](science/validation/transient/osiadacz_triangle/simone.md)
- Kuzyaka et al., 2026, [Next Energy 12, 100629](https://doi.org/10.1016/j.nxener.2026.100629),
  scénarios TransHyDE. [Pressions et stock conduite par conduite](science/validation/transhyde/README.md)

## Autres logiciels de comparaison

| Logiciel | Comparaison |
|---|---|
| [pandapipes](https://github.com/e2nIEE/pandapipes) | Régimes établis de GasLib-11 à 135. [Cas](science/validation/README.md) |
| [GasModels.jl](https://github.com/lanl-ansi/GasModels.jl) | Conduite horizontale. [Cas](science/validation/cases/v4_gasmodels_horizontal/README.md) |
| [GasTranSim.jl](https://github.com/kaarthiksundar/GasTranSim.jl) | Conduite Yamal-Europe. [Cas](science/validation/transient/yamal/README.md) |
| [morgen 1.2](https://zenodo.org/records/7157808) | Conduite de 363 km en régime périodique. [Cas](science/validation/cases/v4_morgen_cha09_period/README.md) |
| [CoolProp](https://coolprop.org/) | Propriétés du gaz. [Cas](science/validation/cases/v2_coolprop_heos/README.md) |

## Articles et normes des modèles

| Sujet | Référence |
|---|---|
| Équation d’état GERG-2008 | [Kunz et Wagner, 2012](https://doi.org/10.1021/je300655b), [code du NIST](https://github.com/usnistgov/AGA8) et [monographie GERG TM15](https://www.gerg.eu/wp-content/uploads/2019/10/TM15.pdf) |
| Viscosité | [Lee, Gonzalez et Eakin, 1966](https://doi.org/10.2118/1340-PA), [Galliéro et al., 2005](https://doi.org/10.1021/ie050154t), [Owuna et al., 2025](https://doi.org/10.1021/acs.jced.5c00401) ; paramètres de Lennard-Jones complémentaires : [Svehla, NASA TR R-132, 1962](https://ntrs.nasa.gov/citations/19630012982), [Chung et al., 1988](https://doi.org/10.1021/ie00076a024) |
| Pouvoir calorifique et Wobbe | [ISO 6976:2016](https://www.iso.org/standard/55842.html) ; conditions de référence européennes : [règlement (UE) 2015/703, article 13](https://eur-lex.europa.eu/legal-content/FR/TXT/?uri=CELEX:32015R0703) |
| Corrélations Papay et AGA linéaire | [*Evaluating Gas Network Capacities* (Koch et al., éd., 2015), chapitre 10](https://www.ifam.uni-hannover.de/fileadmin/ifam/ordner/steinbach/publications/final/MO-21-Chapter-10.pdf) |
| Gaz d’essai | EN 437:2021 |
| Frottement | [Colebrook, 1939](https://doi.org/10.1680/ijoti.1939.13150) |
| Vannes à Cv | [CEI 60534-2-1:2011](https://webstore.iec.ch/en/publication/2461) |
| Stations, régulateurs et validation de nominations | [Pfetsch et al., rapport ZIB 12-41, 2012](https://optimization-online.org/2012/11/3694/), [Koch et al., chapitre 2](https://www.ifam.uni-hannover.de/fileadmin/ifam/ordner/steinbach/publications/final/MO-21-Chapter-2.pdf) |
| Schéma boîte sur réseau | [Kolb, Lang et Bales](https://link.springer.com/article/10.1007/s11075-009-9287-y), [Fokken et al.](https://www.cambridge.org/core/journals/european-journal-of-applied-mathematics/article/efficient-simulation-of-coupled-gas-and-power-networks-under-uncertain-demands/ED11027369F0BD1F57CC41D2BA680CF0) |
| Intégration TR-BDF2 | [Hosea et Shampine, 1996](https://www.sciencedirect.com/science/article/pii/0168927495001158) |
| Thermique des conduites | Osiadacz et Chaczykowski, *Chemical Engineering Journal*, 2001, [Chaczykowski, 2010](https://doi.org/10.1016/j.apm.2009.07.017) |
| Optimisation non linéaire | [IPOPT](https://coin-or.github.io/Ipopt/) |

## Ce que ces sources ne couvrent pas

Aucune ne fournit ensemble la géométrie, les commandes et les mesures datées
de pression et de débit d’un réseau de transport en exploitation. Il faut ces
données, ou un cas complet calculé par SIMONE, pour mesurer l’écart de GazFlow
sur un réseau réel.
