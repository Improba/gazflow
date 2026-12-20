# B13 · Résidus de conduite pendant les essais de Newton

Sur le [témoin GasLib-135](reemploi.md), 6 673 assemblages de 3 533 cellules
représentent 23 575 709 évaluations locales sur 24 h. Une recherche de pas
évalue le résidu de chaque cellule pour décider si elle accepte le nouvel état.
Elle n’utilise alors ni le gradient local ni ses positions dans la matrice creuse.

## Données écrites et contrôles conservés

Le [calcul de cellule](../../../../../back/crates/gazflow-core/src/assembly/system/transient.rs)
écrit dans un tableau contigu quatre nombres par cellule valide, soit 32 octets de
valeurs avant le codage des erreurs. Ce sont les résidus de quantité de mouvement
et de continuité et les deux échelles du bilan de masse. Les contributions des
deux extrémités au bilan nodal sont relues directement dans le vecteur d’état
de l’essai, dans le même ordre de cellules et avec la même orientation.

Les huit dérivées et les [termes spatiaux](reemploi.md) restent dans un tableau
distinct. Un essai scalaire évite de les réécrire. L’[assemblage du réseau](../../../../../back/crates/gazflow-core/src/assembly/system.rs)
invalide leur usage pour le contrôle de rang et l’étage suivant avant de commencer
ses calculs. Seul un assemblage différentié réussi sur toutes les cellules peut les
rendre à nouveau disponibles. L’essai courant peut toujours utiliser les termes
spatiaux précédents aux conditions d’identité du maillage, du gaz et des quatre
valeurs SI aux ports. La matrice globale est remise à zéro à chaque assemblage.

## Vérification

Les [tests de réemploi](../../../../../back/crates/gazflow-core/src/assembly/system/reuse_tests.rs)
comparent bit à bit un calcul parallèle sur tableaux réutilisés et un calcul
séquentiel sur tableaux neufs. Ils font varier la densité historique puis chaque
inconnue d’un pas de représentation. Sur ces états, les deux modes d’évaluation,
avec et sans dérivées, doivent donner les mêmes résidus et les mêmes échelles de
bilan. Un essai où deux cellules échouent vérifie l’ordre des erreurs et le
retrait des données devenues invalides.

Le contrôle Docker à deux CPU a exécuté 125 tests avec succès dans la
bibliothèque et les suites `transient_box`, `transient_network`,
`transient_restart` et `transient_station`. Trois essais désactivés par défaut
restent hors décompte, deux comparaisons d’estimateurs et un diagnostic de
convergence des stations.

La diminution des écritures locales ne donne pas directement le gain en temps
de simulation. Le [protocole D14](README.md) mesure la journée complète à nombre
de pas, contrôles et restitutions inchangés. La cible de 2 s porte sur cette
intégration complète.
