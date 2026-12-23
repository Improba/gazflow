# Témoins synthétiques L6

Le gaz idéal de référence a `Rₛ=500 J/(kg·K)`, `T=300 K` et une vitesse acoustique isotherme `c=√(Rₛ T)`. L'onde stationnaire dans une conduite horizontale de 1 000 m sans frottement a une pression fixée à une extrémité et un débit nul à l'autre. Sa période est `4 L/c` et sa pression à l'extrémité fermée est évaluée après un huitième de cette période. La perturbation initiale a une amplitude de 1 000 Pa. [Oracles Rust](../../../../back/crates/gazflow-core/tests/transient_acoustics.rs)

| Méthode | Erreur de pression, 8 pas | 16 pas | 32 pas |
|---|---:|---:|---:|
| Euler implicite | 24,916349 Pa | 13,051768 Pa | 6,674638 Pa |
| TR-BDF2 | 0,209876 Pa | 0,049410 Pa | 0,009111 Pa |

L'estimation temporelle utilise le même maillage de 160 mailles. Un deuxième calcul isole la troncature spatiale en imposant exactement la dérivée temporelle de l'onde manufacturée. Au passage sous le plancher inverse de Courant, le mode caractéristique de la boîte alterne de signe dans l'oracle local. Le solveur réseau refuse un pas de 0,2 s lorsque la borne est de 0,322748612 s. [Sentinelles réseau](../../../../back/crates/gazflow-core/tests/transient_network.rs)

## Vérification de l'échelle dynamique près du débit nul

Sur les pas Euler de l'onde ci-dessus, le plus grand rapport brut du défaut à la somme du module de la variation de stock et des débits de port vaut `1,394176e−10`. Le pas 2 sur 32 à la maille 160 présente ce rapport avec `Δt=0,040343576522993925 s`, une longueur de 6,25 m et les deux débits entrants dans l'identité signée `−0,0006246939756218829` et `0` kg/s. Le défaut en double précision à partir de la différence des pressions vaut `1,74186620e−13 kg/s`.

| Entrée du recalcul | Port amont | Port aval |
|---|---:|---:|
| Pression précédente, Pa abs | 3 000 999,3497982393 | 3 000 999,397960267 |
| Pression courante, Pa abs | 3 000 998,146501789 | 3 000 998,194605826 |
| Densité précédente mémorisée, kg/m³ | 20,006662331988263 | 20,006662653068446 |
| Débit courant, kg/s | −0,0006246939756218829 | 0 |

Le diamètre vaut 0,8 m et `Rₛ T=150 000 J/kg`. La marge d'arrondi de huit fois
`ε × échelle de stock` vaut `5,53490591618e−12 kg/s` dans cette maille.
Une sentinelle injecte séparément une erreur de débit de `1e−9 kg/s` à
l'amont d'une maille courte. La seule norme de stock passerait sous
`1e−12`. Le critère dynamique refuse l'état et nomme l'équation de
continuité. [Sentinelle de rejet](../../../../back/crates/gazflow-core/src/assembly/system/tests.rs)

Le test imprime un objet JSON avec les pressions aux deux dates et les densités mémorisées. Un recalcul avec 70 chiffres décimaux et les valeurs binaires exactes de cet objet donne `1,74186677098450e−13 kg/s` avec `Δp/(Rₛ T)` et `1,70099587285614e−13 kg/s` avec `p^{n+1}/(Rₛ T) − ρⁿ`. La comparaison conserve le signe, l'unité et l'échelle dynamique. Le défaut absolu du bilan global est contrôlé à `1e−8 kg` à chaque pas du témoin.

```bash
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core \
  --test transient_acoustics -- --nocapture > /tmp/onde-l6.log
sed -n 's/^Worst Euler density-difference witness //p' /tmp/onde-l6.log
```

Dans un calcul décimal, convertir chaque nombre binaire avec `Decimal.from_float`. Multiplier la somme des deux différences de densité par `π D² L/(8 Δt)` puis ajouter le débit du port aval et retrancher le débit du port amont. Pour la formule avec pressions, calculer chaque différence de pression avant la division par `Rₛ T`.

## Propagation, période et fermeture rapide

Pour l'onde sans frottement à 100 mailles et 80 pas par période, la période
mesurée entre deux passages descendants est de 10,33032146 s avec TR-BDF2 et
de 10,34900177 s avec Euler, pour une valeur analytique de 10,32795559 s.
Au bout d'une période analytique, le rapport entre amplitude numérique
et perturbation initiale vaut 0,999988 avec TR-BDF2 et 0,781865 avec Euler.
[Essai d'oscillation](../../../../back/crates/gazflow-core/tests/transient_acoustics.rs)

La fermeture instantanée du port aval d'une conduite sans frottement
initialement à 2 kg/s impose une surpression de `c Δṁ / A`, soit
1 541,011110 Pa. À la moitié du temps de parcours, le calcul avec reprise
Euler puis TR-BDF2 donne 1 541,011110 Pa au port fermé. Au port amont,
l'instant où le débit atteint le milieu des deux plateaux est de
2,59895722 s pour une valeur analytique de 2,58198890 s. Le pas est de
0,03797043 s et la maille mesure 8,33 m. L’écart de 0,01697 s est
inférieur au temps de traversée d’une maille, 0,02152 s.
[Essai de fermeture](../../../../back/crates/gazflow-core/tests/transient_acoustics.rs)

## Calendrier et inversion

La rampe de retrait de 2 à 8 kg/s sur 20 s produit cinq essais rejetés.
Les pas acceptés mesurent successivement 20, 6,0214, 6,2737, 8,5818 et
19,1230 s. L'erreur différentielle normalisée reste au plus égale à un
avec la tolérance relative de 0,005, les deux tolérances absolues de
1e−6 dans leurs unités SI et le rapport maximal de pas de quatre.

Sur une boucle à deux pressions imposées, un soutirage transformé en
injection inverse le débit d'une conduite. Inverser le sens dans
lequel cette conduite est stockée conserve les pressions à 1e−6 Pa
près et inverse les débits de port à 1e−8 kg/s près, avec Euler et
TR-BDF2. Le défaut absolu de masse reste inférieur à 1e−8 kg par
pas et le défaut cumulé à 1e−7 kg.
[Essais réseau](../../../../back/crates/gazflow-core/tests/transient_network.rs)

Pour un même retrait final, étendre la rampe de 1 h à 4 h réduit
l'écart absolu entre le débit transitoire et le débit stationnaire
à l'entrée de 5,14574e−4 à 1,28884e−4 kg/s. Le maillage et le pas
de 20 s restent constants. [Essai de cohérence](../../../../back/crates/gazflow-core/tests/transient_network.rs)
