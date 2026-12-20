# Modèle scientifique de GazFlow v2

La [matrice de validation](validation/README.md) relie chaque comparaison à son cas d’entrée, à son oracle et à son seuil. Les [limites du modèle](limitations.md) précisent la portée des résultats. L’[audit de décembre 2026](audit-2026-12.md) conserve les constats sur le moteur 0.2 et les essais qui contrôlent leur remplacement.

## Lire les preuves

| Question | Où vérifier | Limite principale |
|---|---|---|
| Quelles options le noyau applique-t-il par défaut ? | [Conventions et réglages sérialisés](model/00-conventions.md) et [test Rust](../../back/crates/gazflow-core/tests/foundations.rs) | Un scénario peut remplacer ces valeurs. |
| Quelles sorties sont confrontées à SIMONE ? | [Triangle sur 24 h](validation/transient/osiadacz_triangle/simone.md) et [hydrogène TransHyDE](validation/transhyde/README.md) | Tracés numérisés ou calculs par conduite avec des données imposées. |
| Le moteur tient-il les délais ? | [Campagnes sur 135 nœuds](validation/benchmarks/d14-full-networks/README.md), [sensibilité au pas](validation/transient/b13/README.md) et [cas sur 582 nœuds](validation/benchmarks/temoin-582/README.md) | Pas de chronométrage commun avec SIMONE. |
| Quels cas restent hors domaine ? | [Détente d’azote](validation/transient/e06/detente/gaz_reel.md), [limites du réseau](limitations.md) et [contraintes GasLib-4197](../../scripts/r08-4197/structural.md) | Une expérience autonome ne modifie pas les refus du moteur. |

La [procédure de mise à jour](validation/coherence.md) décrit les contrôles
automatisés et les vérifications scientifiques qui restent à faire lors
d’une modification.

## Des équations au code

| Phénomène ou méthode | Équations et conventions | Implantation |
|---|---|---|
| Stock et temps de tenue d’un réservoir isotherme | [Modèle de réservoir](model/11-reservoir.md) | [Calcul et franchissement](../../back/crates/gazflow-core/src/reservoir.rs) |
| Unités, pressions absolues, volumes aux conditions de référence | [Conventions](model/00-conventions.md) | [Types de grandeur et conversions](../../back/crates/gazflow-core/src/units.rs) |
| Composition molaire, densité, enthalpie, dérivées et viscosité | [État du gaz](model/01-gas.md) | [GERG-2008](../../back/crates/gazflow-core/src/gas/eos/gerg.rs), [tables](../../back/crates/gazflow-core/src/gas/table.rs), [viscosité](../../back/crates/gazflow-core/src/gas/transport.rs) |
| PCS, PCI et Wobbe aux conditions de comptage | [ISO 6976](model/calorific-iso6976.md) | [Sommes molaires et conversions](../../back/crates/gazflow-core/src/gas/calorific.rs) |
| Stock de gaz et quantité de mouvement dans une conduite | [Conduites stationnaires et transitoires](model/02-pipe.md) | [Résidu en pression au carré](../../back/crates/gazflow-core/src/elements/pipe.rs), [frottement](../../back/crates/gazflow-core/src/elements/friction.rs), [bilan aux deux ports](../../back/crates/gazflow-core/src/transient/pipe.rs) |
| Vannes, clapets et régulateurs | [Lois algébriques](model/03-elements.md), [vanne à coefficient Cv](model/03-cv.md) | [Complémentarité](../../back/crates/gazflow-core/src/elements/complementarity.rs), [clapet](../../back/crates/gazflow-core/src/elements/check_valve.rs), [régulateur](../../back/crates/gazflow-core/src/elements/regulator.rs), [Cv compressible](../../back/crates/gazflow-core/src/elements/cv_valve.rs) |
| Hauteur, rendement et puissance de compression | [Thermodynamique](model/04-stations.md), [turbocompresseur](model/turbo-gaslib.md), [piston](model/piston-gaslib.md), [entraînement](model/04a-drives.md) | [Fermetures thermodynamiques](../../back/crates/gazflow-core/src/elements/station/thermo.rs), [carte turbo](../../back/crates/gazflow-core/src/elements/station/turbo.rs), [piston](../../back/crates/gazflow-core/src/elements/station/piston.rs), [entraînements et combustible](../../back/crates/gazflow-core/src/elements/station/drive.rs) |
| Consignes et limites de station | [Commandes réseau](model/04-station-control.md), [loi locale](model/station-local-law.md) | [Sélection du mode](../../back/crates/gazflow-core/src/elements/station/state.rs), [équation active](../../back/crates/gazflow-core/src/elements/station/law.rs) |
| Énergie en conduite et aux nœuds | [Température et enthalpie](model/05-thermal.md), [couplage transitoire](model/05b-transient-thermal-coupling.md) | [Profil stationnaire](../../back/crates/gazflow-core/src/thermal/pipe.rs), [mélange nodal](../../back/crates/gazflow-core/src/thermal/mixing.rs), [échange thermique par tranche](../../back/crates/gazflow-core/src/thermal/parcel.rs), [bilan énergétique transitoire](../../back/crates/gazflow-core/src/quality/transport/thermal.rs) |
| Composition locale, livraison d’énergie et fronts de qualité | [Bilans par constituant](model/06-quality-energy.md), [phases du pas hydraulique](model/06a-transient-quality-coupling.md) | [Mélange stationnaire](../../back/crates/gazflow-core/src/quality/mixing.rs), [tranches](../../back/crates/gazflow-core/src/quality/batches.rs), [transferts aux ports](../../back/crates/gazflow-core/src/quality/transport.rs) |
| Résidus, dérivées, factorisation et pas de temps | [Numérique et performances](model/07-numerics.md), [différentiation automatique](model/automatic-differentiation.md), [solveur creux](model/sparse-solver.md) | [Scalaires différentiés](../../back/crates/gazflow-core/src/real.rs), [algèbre creuse](../../back/crates/gazflow-core/src/linalg.rs), [Newton](../../back/crates/gazflow-core/src/steady/newton.rs), [intégrateur](../../back/crates/gazflow-core/src/transient/integrator.rs), [contrôle du pas](../../back/crates/gazflow-core/src/transient/step_control.rs) |
| Faisabilité d’une nomination, capacité d’une sortie, indisponibilité | [Formulation et qualification des verdicts](model/08-nova.md) | [Problème non linéaire](../../back/crates/gazflow-core/src/nova/nlp.rs), [rejeu](../../back/crates/gazflow-core/src/nova/verify.rs), [preuves structurelles](../../back/crates/gazflow-core/src/nova/proof.rs), [capacité](../../back/crates/gazflow-core/src/nova/capacity.rs), [études d’indisponibilité](../../back/crates/gazflow-core/src/nova/contingency.rs) |
| Organes pilotés : consigne, limites, sélection du mode, recyclage, marche et arrêt par rampe | [Organes pilotés](model/10-organes-pilotes.md) | [Régulateur](../../back/crates/gazflow-core/src/elements/regulator.rs), [station](../../back/crates/gazflow-core/src/elements/station/law.rs), [contrôle du pas](../../back/crates/gazflow-core/src/transient/step_control.rs) |
| Ajustement des paramètres, sensibilités et incertitude | [Calibration](model/09-calibration.md) | [Résidus pondérés et estimation](../../back/crates/gazflow-core/src/calibration.rs), [opérateurs de mesure](../../back/crates/gazflow-core/src/calibration/measurements.rs), [sensibilités du système](../../back/crates/gazflow-core/src/assembly/system/calibration.rs) |
