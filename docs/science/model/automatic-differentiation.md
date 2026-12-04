# Dérivation automatique des éléments

Le noyau évalue les équations d'un élément avec `f64`, `Dual<N>` ou `Dual2<N>`. `N` est le
nombre de variables locales de l'élément. `Dual<N>` stocke les `N` dérivées premières et
`Dual2<N>` ajoute un Hessien dense de `N × N` doubles. Les dérivées sont indexées dans l'ordre
des variables initialisées avec `variable(valeur, indice)`. Une évaluation renvoie la valeur et
toutes les dérivées demandées. Le stockage des scalaires et le calcul des dérivées emploient des
tableaux de taille statique, sans allocation sur le tas. [Implémentation et tests analytiques](../../../back/crates/gazflow-core/src/real.rs#L527)

## Choix pour Rust 1.88

`num-dual` propose `DualSVec` et `Dual2SVec` pour le calcul statique des gradients et des
Hessiens. Leur stockage à dimensions constantes répond au besoin local. La version 0.15.1
exige Rust 1.89 et les types vectoriels passent par la fonctionnalité `nalgebra`. Une version
0.13.x constitue une option sous réserve de figer et de vérifier sa résolution complète des
dépendances avec Rust 1.88. La version 0.13.7 introduisait déjà un trait pour les types de taille
statique et la version 0.14.0 a relevé la version minimale de Rust à 1.89.
[Types vectoriels de num-dual](https://docs.rs/num-dual/latest/num_dual/)
[Manifeste 0.15.1](https://raw.githubusercontent.com/itt-ustutt/num-dual/v0.15.1/Cargo.toml)
[Version 0.13.7](https://github.com/itt-ustutt/num-dual/releases/tag/v0.13.7)
[Version 0.14.0](https://github.com/itt-ustutt/num-dual/releases/tag/v0.14.0)

Le lot L1 retient une arithmétique en tableaux Rust, sans nouvelle dépendance. Le premier
ordre coûte un espace et un temps proportionnels à `N` par opération scalaire. Le second ordre
coûte un espace et un temps proportionnels à `N²`. L'intérêt est de dériver une expression locale
complète en une passe, puis de reporter ses contributions dans le système global. Le test
instrumente l'allocateur de son seul binaire et mesure zéro allocation pendant une évaluation
à douze variables, y compris l'injection d'une fonction externe. [Test d'allocation](../../../back/crates/gazflow-core/tests/ad_no_alloc.rs#L44)

## Équations et contraintes

`Element<N, E, C>` déclare `residual` pour les `E` équations de la simulation et `constraints`
pour les `C` lignes de la formulation NLP. Les contraintes portent une expression d'égalité,
une expression non négative ou une paire complémentaire. Un élément dont une forme est vide
choisit une taille nulle pour cette forme. [Contrat et test générique](../../../back/crates/gazflow-core/src/elements.rs)

Pour le Newton semi-lisse, `Real::min` et `Real::max` sélectionnent la branche d'après la
valeur et conservent le premier opérande en cas d'égalité. `Real::project` propage la dérivée de
la borne active à l'extérieur et celle de l'entrée à l'intérieur, limites comprises. La dérivée
rapportée aux points anguleux est celle de cette branche. Elle s'interprète suivant la convention
du solveur semi-lisse. Les primitives lisses propagent les dérivées sur leur domaine de définition.
[Test des branches](../../../back/crates/gazflow-core/src/real.rs#L616)

## Injection d'une fonction externe

`lift` reçoit la valeur de `F` aux arguments primaux `a(x)`, ses premières dérivées partielles
et la matrice complète de ses secondes partielles dans l'ordre des arguments. Pour une EOS
externe, les valeurs et dérivées doivent donc correspondre au même état. En notant `J_a` le
Jacobien des arguments et `H_{a_k}` leurs Hessiens, les règles appliquées sont

```text
∇(F ∘ a) = J_aᵀ ∇F
H(F ∘ a) = J_aᵀ H_F J_a + Σ_k (∂F/∂a_k) H_{a_k}
```

La référence utilise deux arguments non linéaires et une fonction externe avec une seconde
partielle mixte non nulle. Le Hessien attendu est calculé par différentiation de l'expression
polynomiale, avec des contributions des deux termes de la règle de chaîne.
[Test de composition](../../../back/crates/gazflow-core/src/real.rs#L560)
