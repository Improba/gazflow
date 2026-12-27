# Raffiner des intervalles sans modifier les commandes

Deux calculs préalables échantillonnent les mêmes pressions aux mêmes dates.
Pour chaque date $t_i$, l'indicateur est le maximum sur les nœuds de la
valeur absolue de la différence de pression en Pa. L'utilisateur fixe le
seuil et le plafond du pas fin en secondes. Le
[constructeur](../../../back/crates/gazflow-core/src/transient/windows.rs)
marque l'intervalle de $t_{i-1}$ inclus à $t_i$ exclu lorsque le maximum
est strictement supérieur au seuil. Le premier intervalle commence à zéro.
Deux intervalles marqués adjacents sont fusionnés.

```rust
use gazflow_core::transient::{TransientConfig, pressure_refinement};

let mut config = TransientConfig::new(hydraulic);
config.step_windows = pressure_refinement(&observations, 5., 18.75)?;
```

Le contrôleur impose un arrêt aux deux extrémités de chaque fenêtre.
Aucun nœud de commande, saut de frontière ou redémarrage Euler n'est ajouté.
Le plafond local s'applique à la proposition, à la répartition des pas
restants et aux nouvelles tentatives. En mode adaptatif, la réduction
commence en amont si le rapport entre pas successifs l'exige. Lors des
rejeux sur une grille affinée, le premier pas proposé et les plafonds
locaux sont bornés par le nouveau plafond de l'étude. Une fois la fenêtre terminée, la
croissance du pas est encore limitée par le rapport autorisé. Les bornes
absolues, les estimateurs d'erreur et la CFL inverse restent en vigueur.
Un plancher supérieur au plafond ou un intervalle impossible à découper
peut donc entraîner un refus. Le mode de reprise C12 exclut cette option.

Les fenêtres sont une option du noyau Rust. Archiver les indicateurs, le
seuil et les fenêtres en complément de l'estampille du modèle. La liste
vide conserve le comportement initial. La
[recette 1590](../validation/transient/c05/fenetre59/README.md)
emploie des dates horaires, un plafond global imposé et deux nouveaux
calculs complets dont les pas sont divisés par deux. Le maximum initial
sert uniquement à sélectionner des intervalles. Il ne borne ni l'erreur
par rapport à la solution exacte, ni les fluctuations entre observations.
Un effet de mémoire, une discontinuité de composition ou une bascule
peuvent déplacer le maximum hors des fenêtres retenues. Il faut donc
contrôler à nouveau tout l'horizon.
