# B13. Témoin SIMD de la continuité d’une cellule

Dans l’[assemblage implicite](../../../../../back/crates/gazflow-core/src/assembly/system/transient.rs),
les cellules de conduite partagent une loi de continuité. Avant de former
le résidu, la voie générale choisit la loi de gaz, évalue les densités,
applique les corrections d’historique et traite les erreurs. Elle doit
aussi calculer la quantité de mouvement et, sur demande, les dérivées.
Le report dans les lignes communes aux cellules comporte des additions
ordonnées. Vectoriser le parcours complet confondrait ces opérations, le
rangement des états et le calcul local.

Le [témoin indépendant](../../../../../back/crates/gazflow-core/examples/b13_simd.rs)
isole donc la partie sans dépendances entre cellules du
[résidu d’Euler](../../../../../back/crates/gazflow-core/src/transient/pipe.rs),
pour une histoire sans correction. Les colonnes contiennent le
demi-volume divisé par la durée du pas, les densités actuelles et passées
aux deux extrémités, puis les deux débits orientés actuels. Pour chaque
cellule, soustraire la densité ancienne de la densité actuelle à chacune
des extrémités. Additionner les deux variations puis multiplier par le
demi-volume par seconde et ajouter le débit sortant moins le débit
entrant. Aucun regroupement entre cellules. Pas de modification du
solveur, des seuils ni du traitement des erreurs.

## Ce que l’on vérifie

Le jeu synthétique comprend 3 533 cellules horizontales sans frottement
de longueurs et de diamètres variés, gaz idéal à 300 K, pas de 20 s.
Le nombre de cellules reprend la taille de D14, sans aucune donnée
GasLib. Les débits sont positifs, négatifs ou nuls. Les ordres de parcours
sont identiques. Les deux programmes doivent reproduire **bit à bit** les
résidus de continuité de la fonction publique `euler_box` sur les 3 533
cellules. Les tailles de 0 à 17 et les voisinages de 64 et 128 vérifient
aussi les petits lots, les queues de boucle et l’absence d’écriture hors
du préfixe. L’empreinte porte sur les nombres binaires 64 bits en ordre
petit-boutiste.

Le code sûr Rust de la boucle est commun aux deux exécutables. Une
compilation interdit la vectorisation des boucles et la vectorisation
SLP. L’autre garde les réglages LLVM usuels. Les dépendances restent
identiques. Le [contrôle](verify.py) isole le corps de `continuity_batch`
dans la représentation intermédiaire LLVM et l’assembleur x86-64.
Il exige les soustractions, multiplications et additions scalaires pour
le premier bras, et des opérations vectorielles en double précision pour
le second. Il refuse les indices de contraction ou de réassociation. Si
le compilateur ne vectorise pas la boucle, ou si la cible ou la forme
des symboles ne permettent pas cette vérification, aucune accélération
SIMD n’est attribuée.

## Résultat exploratoire sur un seul fil

Le compilateur Rust 1.88.0 avec LLVM 20.1.5 a produit les deux exécutables
pour Linux x86-64. Tous les passages ont été épinglés au processeur
logique 0. La médiane de chaque voie porte sur quatre mesures alternées
après une paire de chauffe. Un passage répète 2 000 fois le lot de 3 533
cellules déjà rangées en colonnes.

| Voie | Arithmétique observée dans la boucle | Temps médian par cellule |
|---|---|---:|
| Scalaire | Addition, soustraction et multiplication scalaires | 0,976260 ns |
| Autovectorisée | Deux doubles par addition, soustraction et multiplication SIMD | 0,624259 ns |

La durée médiane de **cette boucle isolée** diminue de 36,1 %. Le contrôle
du code LLVM et de l’assembleur a confirmé les deux formes attendues de
la boucle. Chaque passage a reproduit les résidus de la fonction publique
`euler_box` bit à bit, y compris les essais sur les lots incomplets. Les dix
passages, chauffe comprise, ont donné la même empreinte SHA-256 des
3 533 résultats, `4120094b69a7097e592bdd42bfb67b99593179ed7a8e252a20f7a80ea62cb48d`.

Le coût du rangement en colonnes est exclu du chronométrage. La mesure
ne démontre donc aucun gain sur le moteur complet, sur la journée D14
ou sur une exécution parallèle. La [synthèse](summary.json) conserve les
médianes, le nombre de voies observé et les empreintes des programmes, de
la source, du journal et des résultats. Les fichiers de compilation et
le journal brut restent hors du dépôt.

## Reproduction

Dans le conteneur de développement Linux x86-64 après
[réservation CPU](../d14-full-networks/README.md), depuis `/app/back`,
prévoir un répertoire parent de résultats inscriptible et exécutable.
Les dépendances Rust doivent déjà être présentes. Garder les mêmes
réglages de compilation, sans option externe de calcul approché.
Le dossier de sortie doit être neuf. Les tests Python n’exécutent
aucune compilation ni mesure.

```sh
D=../docs/science/validation/benchmarks/b13-simd
python3 -B -m unittest discover -s "$D"
sh "$D/run.sh" /results/continuity
python3 -B "$D/verify.py" /results/continuity
```

Le [lanceur](run.sh) conserve la version de Rust, l’empreinte de la source,
les deux exécutables et les sorties LLVM et assembleur. L’exécution
séquentielle épingle chaque enfant au même CPU autorisé. Une paire de
chauffe précède quatre paires alternées. Le journal conserve les passages
bruts. Le rapport donne les médianes de temps en nanosecondes par cellule,
sur 2 000 évaluations de chaque lot par passage.

Ce temps exclut la préparation des colonnes, l’évaluation du gaz, les
contrôles d’identité, la dérivation, l’écriture des lignes communes et
le reste de Newton. Les lots sont réutilisés en mémoire. Ce témoin ne
mesure ni l’intérêt de convertir la disposition actuelle des données,
ni la simulation TR-BDF2 complète, ni le gain à plusieurs fils. Une
intégration éventuelle exigerait de chronométrer aussi le rangement,
de préserver les erreurs de chaque cellule et de refaire les contrôles
d’identité et les mesures alternées sur l’étude complète.
