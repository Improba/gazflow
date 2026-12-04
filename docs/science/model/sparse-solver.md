# Solveur linéaire creux du noyau v2

`gazflow_core::linalg::SparseSolver` sépare l’analyse d’un motif, la factorisation de ses coefficients et la résolution de (Ax=b). `CscPattern` représente une matrice carrée en stockage creux par colonne (CSC). Les indices de ligne sont strictement croissants dans chaque colonne. Une entrée peut passer par zéro en conservant sa position dans le motif.

`FaerSparseLu` utilise l’ordre de colonnes COLAMD puis la LU simpliciale de faer 0.22.6 avec pivotage partiel des lignes. L’analyse peut être recyclée avec de nouveaux coefficients tant que les indices sont les mêmes. Une modification du motif exige une nouvelle analyse. Le pivotage des lignes est recalculé à chaque factorisation. Les facteurs d’une matrice donnée peuvent aussi servir pour plusieurs seconds membres. L’implémentation utilise un fil pour ces opérations.

Une singularité détectée dans la structure, un échec numérique et des coefficients non finis remontent sous forme d’erreurs distinctes. Faer 0.22.6 déclenche un `panic` sur un pivot numérique exactement nul dans sa LU simpliciale. Le noyau intercepte ce cas avec le mode de dépilement standard de Rust et abandonne les facteurs locaux. Le mode `panic = "abort"` ne permet pas cette récupération.

## Banc Criterion

Le banc assemble un arbre binaire de (m+1) sommets et (m) conduites, puis fixe la pression de la racine en supprimant sa ligne d’incidence. Dans l’ordre parent-enfant, la matrice d’incidence réduite (B) est triangulaire avec une diagonale unité. Le système de selle

\[
A=\begin{pmatrix}0 & B\\ B^\mathsf{T} & -D\end{pmatrix}
\]

est donc de rang plein. (D) est diagonale et positive. Dans le système homogène, (Bq=0) impose (q=0), puis (B^\mathsf{T}p=0) impose (p=0). Le banc mesure 10 000 et 100 000 inconnues et vérifie la solution avec un second membre calculé par les équations d’incidence et de conduite à partir d’un vecteur attendu.

L’assemblage est effectué avant chronométrage. Le banc mesure l’analyse COLAMD, une nouvelle factorisation avec l’analyse déjà disponible, puis une résolution avec des facteurs déjà disponibles. Les deux dernières mesures incluent les vérifications et allocations de leur appel public.

Depuis `back/`, dans le conteneur `gazflow-noyau-ci:1.88` et avec les dépendances en cache, la commande suivante reproduit le banc sur le CPU logique 1. Choisir un CPU disponible sur la machine de mesure.

```sh
export CARGO_PROFILE_BENCH_LTO=false
export CARGO_PROFILE_BENCH_CODEGEN_UNITS=16
taskset -c 1 cargo bench --offline -p gazflow-core --bench sparse_saddle
```

Le remplissage est le rapport entre le nombre de positions stockées dans (L) et (U), en comptant la diagonale une seule fois, et le nombre de positions stockées dans (A). Le volume CSC des facteurs inclut leurs deux diagonales, les valeurs, les indices de ligne et les pointeurs de colonnes. Le banc rapporte aussi la taille de l’espace de travail demandé par faer. Les capacités excédentaires de l’allocateur, les permutations et la mémoire du processus sont exclues de ce volume.

## Mesure initiale

Intel Core Ultra 7 155H, Linux x86-64, Rust 1.88.0, faer 0.22.6 et Criterion 0.5.1. Le conteneur est épinglé au CPU logique 1. Criterion utilise 20 échantillons par opération, avec 2 s d’échauffement et une cible de 4 s de mesure. Chaque temps donne l’estimation centrale et l’intervalle de confiance à 95 % affichés par Criterion.

| Inconnues | Analyse COLAMD | Factorisation sur analyse réutilisée | Résolution sur facteurs réutilisés |
| ---: | ---: | ---: | ---: |
| 10 000 | 1,619 ms [1,486 à 1,770] | 0,957 ms [0,906 à 1,007] | 0,0886 ms [0,0869 à 0,0905] |
| 100 000 | 17,202 ms [16,490 à 18,064] | 9,233 ms [8,926 à 9,529] | 1,130 ms [1,031 à 1,253] |

| Inconnues | Positions dans A | Positions dans L/U | Remplissage | Volume CSC des facteurs | Espace de travail de factorisation | Erreur absolue maximale sur la solution |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 10 000 | 24 996 | 25 034 | 1,001520 | 720 560 octets | 320 000 octets | 2,398 × 10⁻¹⁴ |
| 100 000 | 249 996 | 250 048 | 1,000208 | 7 200 784 octets | 3 200 000 octets | 5,773 × 10⁻¹⁵ |

Une exécution distincte du binaire Criterion avec le filtre `100000 --test` a atteint un pic RSS de 41 000 Kio (40,0 Mio). La mesure vient de `resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss` sous Linux, après lancement du binaire via `subprocess.run`. Elle inclut la construction des matrices et les allocations du banc.

En multipliant le nombre d’inconnues par dix, le nombre de positions dans les facteurs est multiplié par 9,99 sur cette famille d’arbres. Le résultat établit un point de départ pour le noyau. L’effet des cycles, du maillage transitoire et des organes dépendra de leurs propres matrices.
