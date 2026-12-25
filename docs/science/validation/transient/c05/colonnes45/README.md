# Parcours des colonnes sur GasLib-4197

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

Sur **150 s de transport à débits imposés**, le temps médian de calcul
diminue de **37,68 %** avec du méthane homogène et de **33,28 %** avec
des fronts de mélange. Les deux versions produisent les mêmes états et
bilans sérialisés à l’octet près.

| Cas | Médiane initiale (ms) | Parcours ordonné (ms) | Réduction des médianes | Réduction appariée médiane | Paires plus rapides |
|---|---:|---:|---:|---:|---:|
| Méthane homogène | 191,02 | 119,05 | 37,68 % | 39,40 % | 10/10 |
| 24 parcelles alternées | 209,68 | 139,89 | 33,28 % | 36,76 % | 10/10 |

Le calcul parcourt les 3 537 conduites et leurs colonnes de gaz dans
le même ordre. À chaque front, il évite les recherches par identifiant
pour repérer le prochain événement, lire les compositions et déplacer
les parcelles. Les deux versions réutilisent déjà la
[factorisation du mélange](../lu42/README.md).

## Portée de la mesure

Le [banc](../lu42/essai.rs) reprend les 4 197 nœuds et 4 466 liaisons
du [point stationnaire modifié](../echelle40/README.md). Il mesure
`TransportState::advance` à débits constants. Le premier cas utilise du
méthane pur. Le second alterne du méthane et un mélange à 10 % molaire
d’hydrogène dans `pipe_1103`. Le chronomètre inclut le mélange et les
contrôles de bilan. Il exclut la préparation de l’état, la sérialisation
et la résolution hydraulique. Ces résultats ne donnent donc pas le gain
sur une journée complète.

Les [durées brutes](rapport.json) proviennent de dix paires alternées
après échauffement, sous Docker avec un quota de deux CPU partagés et
le profil Rust `validation` optimisé au niveau 2. Le parcours ordonné
est plus rapide dans les cinq paires où il passe en premier et les cinq
où il passe en second, dans les deux cas. Les réductions les plus faibles
sont respectivement de 28,29 % et 19,32 %. La charge du poste peut varier.
Les durées de la campagne historique sur la LU ne servent pas de témoin.

Le [comparateur du banc](../lu42/compare.py) compare les fichiers produits
à l’échauffement, puis vérifie leurs empreintes à chaque répétition.
Les deux empreintes concordent également avec celles de l’archive.
Les écarts absolus de bilan restent inférieurs à 1,68 × 10⁻¹⁰ kg pour
la masse et à 3,25 × 10⁻⁷ mol pour chaque constituant.

[Reproduction, vérification de l’ordre et lecture des mesures](reproduction.md)

## Journée pilotée

Sur le même réseau modifié, le moteur intègre 24 h avec deux sources
pilotées et 325 fins de pas. Le tableau donne les secondes écoulées
pendant l’intégration (`day.elapsed_s`), hors calcul stationnaire.

| Ordre des calculs | Avant (s) | Après (s) | Réduction |
|---|---:|---:|---:|
| Nouveau puis témoin | 252,09 | 186,34 | 26,08 % |
| Témoin puis nouveau | 267,78 | 153,08 | 42,83 % |

Les quatre sorties ont [la même empreinte](journees.json) une fois
retirés les deux chronomètres et le maximum de mémoire résidente.
Le stock final dépasse de 2,10 kg le stock initial de 34,32 millions de kg.
Aux 325 fins de pas, les pressions respectent les limites de l’étude
et le bilan recomposé reste sous 10⁻⁷ kg en valeur absolue.
Les 38 plafonds de pression et le minimum de débit du jeu initial
restent enfreints. Deux paires mesurées sur le même poste sous Docker
avec un quota de deux CPU partagés ne suffisent pas à prédire la durée
sur un autre scénario. La charge du poste a varié. Le terminal de suivi
s’est fermé pendant le dernier passage, qui s’est poursuivi dans le
même conteneur jusqu’à son terme. La [campagne suivante](../stabilite46/README.md)
mesure la commande complète avec un objectif de moins de cinq minutes
pour les grands réseaux.

Suivre la [reproduction du calcul](../pilotage42/README.md#reproduction-du-calcul)
avec les mêmes entrées et les exécutables `echelle40` en profil
`release`. Pour le témoin, utiliser la révision `54f9318`. Les mesures
emploient le binaire conservé de `db42df4`, de même code de calcul.
Pour la version modifiée, utiliser la révision portant ce dossier.
Conserver les exports complets dans l’ordre du tableau et lancer depuis
la racine de la version modifiée la commande suivante.

```sh
d=docs/science/validation/transient/c05/colonnes45
python3 -B "$d/journees.py" apres1.json avant1.json avant2.json apres2.json
```

Le [contrôle](journees.py) vérifie séparément les stocks publiés et les
autres champs de la référence avant de calculer les gains.
