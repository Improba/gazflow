# Sensibilité du couplage aux masses molaires des sources

Dans le [couplage prédit](06a-transient-quality-coupling.md#prédire-la-composition),
chaque étage compare les débits utilisés pour déplacer les lots aux débits
obtenus par la résolution hydraulique. Pour chaque point de conduite,
l’[indicateur de correction](../../../back/crates/gazflow-core/src/transient/quality/prediction.rs)
vaut

$$
e = \left(\frac{w_{\max}}{w_{\min}} - 1\right)
    \frac{(q_{\rm résolu} - q_{\rm prédit})\,\tau}{m_{\min}}.
$$

Les débits sont en kg/s, la durée de prédiction $\tau$ en secondes et
$m_{\min}$ est le plus petit stock adjacent prédit, en kg. Le poids $w$
vaut la masse molaire $M$ à température commune ou $M/T$ avec le transport
thermique. Les extrema portent sur les lots de la conduite et ses deux nœuds.
Lorsqu’une extrémité commence à recevoir du gaz, le calcul étend les extrema
aux nœuds, lots et injections actives du réseau.

La [boucle de correction](../../../back/crates/gazflow-core/src/transient/study/coupling.rs)
s’arrête si le maximum des $|e|$ est inférieur ou égal à $10^{-5}$.
Le critère estime le contraste de masse volumique par la loi du gaz parfait.
Il ne borne ni l’écart de masse volumique de l’équation d’état réelle ni
l’erreur de pression. Par exemple, deux sources de même masse molaire
peuvent avoir des propriétés pseudo-critiques différentes.

## Choix des masses et contrôle de permutation

Les [constituants du transport](../../../back/crates/gazflow-core/src/quality/constituents.rs)
fixent $M=\sum_k x_k M_k$. Une case représente une espèce pour une recette
GERG et une source pour un gaz décrit par grandeurs globales (`SourceGas`).
Auparavant, l’indicateur attribuait toujours les masses GERG aux cases.
Ainsi, la deuxième source recevait la masse molaire de l’azote pour ce seul
calcul. Le transport des quantités de matière utilisait déjà les masses
des sources.

Le test `sensitivity_follows_source_masses_when_slots_are_permuted` prend
un stock de 1 kg, une durée de 1 s et une correction de débit de 0,0001 kg/s.
Pour deux gaz de 18 et 18,9 g/mol, les deux extrémités doivent donner
$0{,}05\times 10^{-4}=5\times 10^{-6}$. Le test permute la deuxième source
avec une troisième et vérifie cette valeur pour une entrée déjà alimentée
puis pour une nouvelle entrée. Avec les anciennes masses, les mêmes cases
donnaient environ $7{,}46\times 10^{-5}$ et $1{,}74\times 10^{-4}$,
de l’autre côté du seuil.

## Arrondi lors de la fusion de lots

L’essai `classes75` de la nomination 1590, avec des classes de largeur
$10^{-4}$ et une capacité de 8 192 lots, s’est arrêté sur `pipe_409`
entre 28 527,395975290 et 28 536,041950555 s. La somme affichée vaut
1,000000000001. En double précision, son écart à un vaut environ
$1{,}000089\times10^{-12}$, au-dessus du seuil de $10^{-12}$. La trace
ne contient pas les deux compositions ayant précédé le refus.

Le [test de fusion](../../../back/crates/gazflow-core/src/quality/batches.rs)
reproduit ce cas numérique avec deux compositions synthétiques de trois
sources, de masses respectives 3 et 1 kg. La somme des fractions de chacun
des deux lots est 1,0000000000009999. L’interpolation directe des fractions
arrondit la somme au flottant suivant, hors tolérance.

Pour une fusion isotherme avec réduction, si et seulement si cette
interpolation échoue sur la somme, le moteur recalcule les concentrations
molaires par kilogramme à partir des deux lots. Pour chaque constituant $k$,

$$
c_k=\frac{m_a}{m_a+m_b}\frac{x_{a,k}}{M_a}
    +\frac{m_b}{m_a+m_b}\frac{x_{b,k}}{M_b},
\qquad x_k=\frac{c_k}{\sum_j c_j}.
$$

Chaque part massique est calculée séparément pour conserver les traces.
Le lot résultant garde la masse $m_a+m_b$ et les quantités de matière
$(m_a+m_b)c_k$ à l’arrondi près. Le test vérifie les deux ordres d’arrivée
et chaque inventaire molaire. Les recettes fournies restent intactes.
La validation des fractions, la vérification des classes et les seuils
protégés restent en vigueur. Ce repli conserve le calcul antérieur pour
toutes les interpolations valides.

## Raffinement spatial des classes de composition

La [réduction de parcelles](../../../back/crates/gazflow-core/src/quality/transport.rs)
compare, pour chaque fraction molaire $x_i$, les indices
$\lfloor x_i / w \rfloor$ des deux lots candidats à la fusion.
La méthode Rust `TransportState::enable_refined_parcel_reduction` accepte
la politique globale et un `ParcelRefinement` contenant un ensemble non
vide de conduites de stockage et un entier $n \geq 2$. Sur ces conduites,
la largeur est $w/n$. Ailleurs elle reste $w$. L'option est désactivée par
défaut. La capacité, les seuils de livraison protégés, les règles de
provenance et le calcul des quantités molaires sont communs. Une conduite
inconnue ou une largeur inférieure à l'epsilon machine provoque un refus.

La reprise enregistre les deux paramètres et interdit de changer la
politique déjà appliquée. Activer le raffinement en cours de calcul ne
permettrait pas de séparer des lots déjà mélangés. Pour comparer deux
politiques, repartir de la même distribution initiale de gaz.

Le [test de transport](../../../back/crates/gazflow-core/tests/transient_transport.rs)
injecte deux lots à 20,15 % et 20,35 % de H₂ dans deux conduites en
parallèle. À 1 kg/s dans 8 kg de gaz, la première impulsion arrive à
8 s. La conduite affinée garde sa composition, y compris après reprise.
Le [banc 1590](../validation/transient/c05/pilotage60/README.md)
mesure ensuite les écarts de pression sur le réseau. La sélection des
conduites appartient au protocole d'essai et dépend du scénario.

## Reproductibilité

La correction de sensibilité concerne les simulations transitoires avec `SourceGas` et
`composition_coupling = "predicted"`. Il peut modifier le nombre de
corrections, leur pondération, les pas retenus et l’historique des lots.
La règle de fusion, les seuils et les bilans de transport restent identiques.
Les résultats de [la nomination 1590](../validation/transient/c05/fenetre59/README.md)
obtenus avant le correctif restent attachés à leur moteur. Pour isoler
l’effet du changement, rejouer les deux grilles depuis l’origine avec
le même moteur corrigé en gardant les commandes et les classes de fusion.
Une reprise sur un état ancien conserve les effets des choix antérieurs.
Le test de permutation seul ne quantifie aucun gain en pascals sur ce réseau.

Depuis la racine du dépôt, exécuter les contrôles suivants.

```sh
docker compose run --rm --no-deps -T back cargo test --locked --profile validation \
  -p gazflow-core --lib sensitivity_follows_source_masses_when_slots_are_permuted
docker compose run --rm --no-deps -T back cargo test --locked --profile validation \
  -p gazflow-core --lib reduced_merge_rebuilds_moles_if_interpolation_exhausts_sum_tolerance
docker compose run --rm --no-deps -T back cargo test --locked --profile validation \
  -p gazflow-core --test transient_global_gas --test transient_composition_prediction \
  --test transient_quality_coupling --test transient_transport
```
