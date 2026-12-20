# R12 · Provenance de deux scénarios perturbés `down`

**Les deux cas restent exclus de la qualification indépendante de R12.** Conserver `constant_segment/leakG3` sous réserve pour un essai de transfert si la commande effectivement exécutée est documentée. Pour `constant_segment/startdelayC1`, le modèle déposé ne montre aucun retard de C1. Un modèle ou un journal de lancement spécifique est nécessaire pour réexaminer ce cas. [Point de départ R12](../README.md) · [Périmètre du scénario `down`](../../../h2-simnet/README.md)

## Éléments traçables

| Cas | Description générale dans le ReadME | Commande inscrite dans le modèle perturbé `down` | Lien entre commande et membre de données |
| --- | --- | --- | --- |
| `constant_segment/leakG3` | Fuite forte G3, indication `4000s`, régime établi | Restriction 213 passée de fixe à variable, alimentée par le bloc 541. Ce bloc passe de 10⁻¹⁰ à 0,001 m² à **1 s**. L’aire finale correspond à l’aire fixe nominale. | Le mécanisme est identifiable dans le schéma générique. L’horodatage et les valeurs effectivement appliqués au cas restent à établir. |
| `constant_segment/startdelayC1` | Retard du démarrage C1, indication `1000s`, phase de démarrage | La rampe 241 pilote toujours la source 239, avec un départ à **10 s** et les mêmes paramètres dans les deux modèles. La rampe aval 439 du sous-système 12 est également inchangée. | Le ReadME décrit une famille d’essais. La commande correspondant à ce membre `constant_segment` reste à établir. |

Le [certificat](provenance.json) conserve les empreintes des modèles `down` et des scripts lus. Les connexions de PS2 et PS7 de part et d’autre de la source 239 et celles de MFS4 à l’entrée de P6 aboutissent aux mêmes variables simulées dans les deux modèles. L’exporteur MATLAB fourni relie ces variables au CSV nominal. L’inventaire contient sept scripts `.m` ou `.asv`, avec un lanceur pour les variantes nominales. Les deux noms cibles sont absents de ces scripts et aucun manifeste structuré d’exécution par cas n’a été repéré. Les paramètres de solveur enregistrés dans les SLX diffèrent. Le lanceur nominal impose `ode14x` et un pas de 0,9 s à l’exécution, cohérents avec ceux enregistrés dans le SLX perturbé. La configuration réellement utilisée pour les deux membres demeure inconnue.

Le catalogue central confirme pour chaque cas les versions bruitée et propre en CSV et Parquet. Il contient également un autre `leakG3` sous `start_transient`. Les deux formats et les deux niveaux de bruit sont des variantes à garder groupées. L’identité de préparation ou de réalisation reste une hypothèse tant qu’un identifiant de simulation documenté ne les relie. Les CRC relevés sont ceux du catalogue, sans vérification de la charge utile. La taille de l’archive est vérifiée et l’empreinte globale déclarée par D01 est citée. Le lecteur ouvre seulement le ReadME, les scripts autorisés, les modèles et les XML nécessaires. [Dépôt H₂-SimNet, Senese et al., CC BY 4.0](https://doi.org/10.5281/zenodo.17871393)

## Conditions de réservation

Un manifeste fourni par les auteurs doit relier le chemin exact et l’empreinte du membre à une exécution reproductible. Il doit identifier la version du modèle et du solveur, les conditions initiales, les commandes réellement appliquées avec leur origine temporelle, ainsi que l’export, le rééchantillonnage et l’ajout de bruit. La période effectivement perturbée doit être fixée par ces commandes. Les faits nouveaux permettraient de réserver un essai de transfert sur un même banc simulé, avec les cibles scellées avant développement, un comptage par réalisation et des résultats distincts sur les segments communs et perturbés.

## Rejeu local

Le lecteur utilise Python 3.10+ et sa bibliothèque standard. Depuis ce dossier, définir `SIMNET_ZIP` avec le chemin de l’archive publiée.

```sh
nice -n 18 python3 -B audit.py "$SIMNET_ZIP" > provenance-rejouee.json
cmp provenance.json provenance-rejouee.json
nice -n 18 python3 -B -m unittest discover -s . -p 'test_audit.py'
```
