# Parcours ordonné des colonnes de transport

Le [banc de mélange](../lu42/README.md) fournit le cas, les deux distributions
de parcelles, le chronomètre et la comparaison des sorties. Les deux versions
utilisent déjà la réutilisation de la LU. Seul le fichier
[`transport.rs`](../../../../../../back/crates/gazflow-core/src/quality/transport.rs)
change entre les mesures.

## Vérification de l’ordre

Les quatre entrées de transport appellent `advance_with_sources`.
Avant chaque avance, `validate_storage` vérifie que les clés des colonnes
correspondent exactement aux conduites de stockage de la topologie.
`FluxPlan::new` parcourt la même table ordonnée et conserve toutes les
conduites, même à débit nul. Les transferts directs restent séparés.
Pendant les déplacements des fronts et la relaxation thermique, seules
les valeurs des colonnes changent.

Le calcul du prochain front, le mélange aux nœuds et le déplacement des
parcelles parcourent donc les colonnes et les flux dans le même ordre.
Pour chacune de ces trois opérations, l’accès aux colonnes passe de
O(P log P) à O(P) par front sur P conduites. Cette estimation exclut la
résolution du mélange, les opérations sur les parcelles et les traitements
facultatifs de thermique et de provenance. L’ordre des additions, les
contrôles et les seuils restent identiques.

Le [test de transport](../../../../../../back/crates/gazflow-core/tests/transient_transport.rs)
`ordered_columns_keep_idle_pipes_and_skip_direct_links_across_fronts` vérifie
le passage de l’hydrogène dans deux conduites dont la seconde est orientée
à contre-courant. Il intercale une conduite inactive et une liaison directe,
puis vérifie le refus d’une reprise qui conserve le nombre de colonnes
mais remplace un identifiant.

## Mesure

Reprendre les [montages et le script de mesure](../lu42/reproduction.md)
dans un conteneur limité à deux CPU. Monter sous `/ref` la version précédant
le parcours ordonné, sous `/app` la version avec ce parcours et sous `/work`
un répertoire de résultats neuf. Remplacer la vérification des sources de
l’ancien banc par les commandes suivantes, sans changer le reste du protocole.

```sh
q=back/crates/gazflow-core/src/quality
sha256sum -c <<'END'
76d00b4c629fad1333f5c14ad790766b7cf4c549763a4025f6e9e89e46228103  /ref/back/crates/gazflow-core/src/quality/transport.rs
39d2cde93fd760cc52f42fb138adff1dc14936b31ae3a93ed1e37bf64c00b897  /ref/back/crates/gazflow-core/src/quality/mixing.rs
298639b7e0f54e13e76473961d53f29529a780a4c1ae58118a62138d55b2c839  /app/back/crates/gazflow-core/src/quality/transport.rs
END
cmp "/app/$q/mixing.rs" "/ref/$q/mixing.rs"
```

Le script du banc écrit `/work/rapport.json`. Le [lecteur](comparer.py)
contrôle les empreintes des données et des résultats des deux cas par
rapport à l’archive. Il vérifie les médianes et distingue les paires
selon l’ordre des deux passages.

```sh
python3 -B /app/docs/science/validation/transient/c05/colonnes45/comparer.py /work/rapport.json
```

La réduction de durée compare les deux médianes. La réduction appariée
est la médiane des dix valeurs `100 × (1 − candidat / référence)`. Une
valeur négative indique un ralentissement. Le banc couvre 150 s à débits
fixes. La [journée pilotée](../pilotage42/README.md#stock-publié) fournit
un contrôle séparé des sorties complètes avec sommation compensée.
