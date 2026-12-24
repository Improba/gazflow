# D02 · Estimation hors ligne sur un réseau passif maillé

## Quand deux compteurs cessent de transmettre

La [reconstruction par pressions imposées](../validation/estimation54/README.md)
est une option du solveur instantané sur réseau maillé passif. Elle
remplace chaque injection inconnue par une pression mesurée au même
nœud et requiert aussi une pression actuelle à la référence. Le solveur
construit une forêt dont chaque arbre a une racine à pression imposée.
Les débits de liaison satisfont les différences de pression au carré
et la conservation de masse aux autres nœuds. Aux racines, la somme
algébrique des débits donne les injections à reconstituer.

La méthode `MeshEstimator::estimate_with_pressure_recovery` distingue les
injections reconstruites des mesures et conserve l’indication de perte.
Les autres manomètres servent de contrôles. Un conflit rejette la
reconstruction. Sans pression redondante, aucun contrôle indépendant
n’est possible. Les perturbations des entrées chiffrent une sensibilité
locale, sans garantie de couverture en exploitation.

## Estimation de référence

Le module `gazflow_study::state_estimation::mesh` étend la [reconstruction en conduite unique](12-offline-estimation.md). Il utilise un `Network` de GazFlow, une configuration `MeshModel` figée, des `EstimationOptions` et les observations déjà reçues dans le [rejeu D01](../../testing/replay-d01.md). La [recette à une boucle](../../testing/estimation-d02-mesh.md) et le [témoin à boucles couplées](../../testing/estimation-d02-multiloop.md) masquent deux pressions et tous les débits de conduite. Le [code Rust](../../../back/crates/gazflow-study/src/state_estimation/mesh.rs) renvoie un état ou un diagnostic de refus à chaque instant.

## Domaine et observabilité

Le réseau actif est horizontal, connexe, constitué de conduites passives. Il peut être arborescent ou comporter plusieurs boucles partageant des conduites. Chaque conduite reçoit un coefficient connu strictement positif `K` en Pa²/(kg/s)². Les diamètres et longueurs décrivent la topologie d’essai, le module ne déduit pas `K` de la géométrie. Le statut des conduites reste fixe sur tout le rejeu, fenêtre historique incluse. Une modification de topologie impose de séparer les périodes et de recommencer l’historique.

Pour chaque nœud, on déclare exactement un rôle d’injection externe. Le nœud de référence équilibre le réseau. Aux autres nœuds, l’injection est soit nulle par construction, soit mesurée en kg/s, positive si le gaz entre. Les instruments de pression absolue constituent un registre distinct. Le module vérifie la position déclarée par chaque capteur et son unité canonique. Les nœuds de mélange sans soutirage doivent être explicitement identifiés. Une injection inconnue ne devient jamais un zéro implicite.

La conservation fixe les débits d’un arbre. Pour un réseau connexe à N nœuds et M conduites, elle laisse M − N + 1 circulations libres. Les lois de perte fixent ces circulations ensemble. La pression au carré reste alors définie à une constante additive près. Une mesure de pression absolue ponctuelle suffit à l’identifier dans le modèle exact. La méthode temporelle peut extrapoler cette constante via la pression de référence si le dernier ancrage est assez récent. Cette extrapolation est signalée. Une mesure d’injection manquante bloque les deux méthodes, même si d’autres méthodes inverses pourraient exploiter une redondance de pressions. Le module n’infère aucune injection manquante.

Une conduite hors service est retirée avant la construction de l’arbre. Si un îlot est séparé du nœud de référence, la construction échoue en citant un nœud de l’îlot. Les ouvrages actifs et les variations d’altitude restent exclus. Ces restrictions délimitent la méthode et ne constituent pas une analyse générale du rang d’un réseau instrumenté.

## Calcul des débits et des pressions

Pour une conduite orientée de `i` vers `j`, la loi est `p_i² − p_j² = K q |q|`. À chaque nœud, la somme des débits sortants moins les débits entrants égale l’injection externe. Les pressions sont absolues en Pa. Les débits signés suivent les orientations du réseau.

### Construire les circulations

Un parcours en largeur depuis la référence donne un arbre couvrant.
Le calcul remonte les injections des feuilles jusqu’à la racine pour obtenir
un débit particulier `q₀`, en laissant à zéro les débits des conduites hors
arbre. Chacune de ces conduites ferme une boucle avec le chemin de retour
dans l’arbre. Le vecteur `cⱼ` vaut +1 ou −1 sur ce trajet selon le sens de
parcours et zéro ailleurs. Le code mémorise uniquement les coefficients
non nuls. Les conduites sont triées par identifiant avant le parcours.

Ces vecteurs préservent les bilans aux nœuds et sont indépendants, car
chaque boucle possède sa propre conduite hors arbre. Tout débit équilibré
s’écrit `q = q₀ + Σⱼ xⱼ cⱼ`. Le modèle passif revient à minimiser le
potentiel strictement convexe et coercif

```text
Φ(q) = Σᵢ Kᵢ |qᵢ|³ / 3
∂Φ/∂xⱼ = Σᵢ cⱼᵢ Kᵢ qᵢ |qᵢ| = 0 à l’équilibre.
```

La dérivée est la somme orientée des pertes de pression au carré dans la
boucle. L’unique minimum donne les débits du modèle. La positivité des
pressions après ancrage reste à contrôler. Voir la formulation passive de
[Singh et Kekatos, § IV.A, équation 7](https://arxiv.org/pdf/1906.01711#page=4).
GazFlow minimise ici suivant les circulations successives, sans relaxation
des équations de perte.

### Fermer toutes les boucles sur le même état

Pour modifier la circulation j de `δ`, on remplace q par `q + δ cⱼ`.
La dérivée suivant cette direction est strictement croissante en δ.
À `−max |qᵢ|` et `+max |qᵢ|`, calculés sur la boucle, tous les termes
orientés sont respectivement négatifs ou nuls et positifs ou nuls.
Une dichotomie de 64 itérations au maximum situe la racine, y compris si
le débit change de sens. Aucun calcul ne divise par le débit.

Si deux boucles partagent une conduite, le réglage de la seconde peut
rouvrir le bilan de la première. Après chaque passage sur toutes les
boucles, on vérifie donc **simultanément** pour chaque boucle j

```text
|Σᵢ cⱼᵢ Kᵢ qᵢ |qᵢ|| ≤ 64 ε max(1 Pa², Σᵢ |cⱼᵢ| Kᵢ qᵢ²)
```

Ici ε = 2⁻⁵² en double précision. Cette tolérance numérique dépend des
pertes sur la boucle, avec un plancher pour les pertes quasi nulles.
Chaque passage coûte au plus 64 évaluations par terme de boucle, plus
les contrôles. Les boucles très couplées peuvent converger lentement.
Après 256 passages sans fermeture, le calcul refuse l’état avec
`InvalidHydraulicState`. Ce refus s’applique aussi aux résolutions
nécessaires aux sensibilités. Il ne prouve aucune impossibilité physique.

Les [tests de répartition](../../../back/crates/gazflow-study/tests/mesh_estimation.rs)
contrôlent le partage entre deux conduites parallèles, le retrait de l’une
d’elles et le refus lorsque deux dérivations de faible résistance sont
couplées par une branche très résistante.

### Ancrer les pressions

En suivant l’arbre, on calcule `Δ_i = p_ref² − p_i²`. Chaque sonde utilisable
fournit une estimation de référence `sqrt(p_mes² + Δ_i)`. La pression de
référence est ajustée par la fonction de Huber du module D02, puis
éventuellement par sa régression linéaire locale causale. Les pressions
reconstruites valent `sqrt(p_ref² − Δ_i)`.

Le résultat fournit le débit d’équilibrage, les pressions aux nœuds, les
débits des conduites actives et les résidus maximaux des bilans nodaux et
des lois de conduite. Les seuils de la recette contrôlent ces résidus sur
le banc. Une pression reconstruite non positive ou non finie entraîne un
refus de l’état entier.

## Qualité et incertitude

Le rejeu applique les révisions selon leur date de réception. La fenêtre ne prend que des dates où une pression et toutes les injections mesurées coexistent. Les valeurs mauvaises, manquantes ou agrégées sont exclues. Une pression d’incertitude nulle est également exclue, de même qu’une injection mesurée sans écart-type déclaré : elle figure dans `excluded_sensors` et l’instant est refusé avec `FlowMissing`, au lieu d’annuler sa contribution à l’intervalle. En reconstruction par pressions imposées, une telle injection est traitée comme non observée. Les sondes suspectes reçoivent un écart-type triplé. La liste `excluded_sensors` porte sur l’instant courant. L’âge porte sur le dernier ancrage effectivement calculable.

Pour chaque injection mesurée, deux résolutions avec perturbations opposées d’un écart-type donnent les variations de débit et de perte de pression au carré. On additionne les plus grandes amplitudes par capteur. Pour une transformation `p' = sqrt(p² ± Δ)`, l’échelle propagée vaut `(p σ_p + σ_Δ/2)/p'`. La référence robuste utilise les réglages D02, Huber à 1,5 et discordance à quatre écarts-types combinés. Une discordance élargit l’intervalle et reste visible pour toute fenêtre qui l’utilise. Le seuil de 4σ n’est pas corrigé pour le nombre de comparaisons. La probabilité d’une fausse alerte de conflit dans une fenêtre croît donc avec son nombre d’ancrages (voir la [conduite unique](12-offline-estimation.md#observabilité-et-estimation)). La régression de fenêtre corrige le carré moyen des résidus par `n/(n − 2)`. Sur la recette à une boucle, la demi-largeur moyenne de la fenêtre passe ainsi de 1 305,965 à 1 312,604 Pa (+0,51 %) et la maximale de 2 580,927 à 2 591,176 Pa (+0,40 %). Sur la [série D02 dynamique](../validation/series/d02-dynamic/README.md), la hausse médiane par trame vaut +0,8 % et atteint +8,4 % sur une trame, car le facteur est plus grand quand la fenêtre compte peu d’ancrages. Sept trames y reçoivent le diagnostic `wide_interval`. Les erreurs, les refus, la couverture et les verdicts ne changent pas. L’âge ajoute une échelle linéaire réglable.

Ces sensibilités locales et les demi-largeurs nominales de 1,96 fois l’échelle ne sont ni des bornes rigoureuses ni une covariance calibrée. Elles sont très conservatrices. Les amplitudes par capteur s’additionnent au lieu de se combiner en quadrature. L’échelle d’un ancrage reste une moyenne pondérée des σ des sondes et ne décroît pas avec leur nombre. Une couverture d’au moins 90 % est un critère unilatéral. Elle écarte des intervalles trop étroits mais ne détecte pas des intervalles trop larges : elle ne valide pas leur largeur. Pour la [reconstruction de plusieurs injections](../validation/estimation54/README.md), la demi-largeur moyenne vaut environ dix fois l’erreur moyenne, 0,204 kg/s pour 0,020 kg/s, et 163,8 Pa pour 9,4 Pa. Les incertitudes sur les coefficients, le modèle et la topologie ne sont pas estimées. Les offsets sont supposés corrigés avant le rejeu si une calibration indépendante existe. La recette laisse le biais injecté sans correction pour observer le comportement robuste. Aucune calibration des conduites ou des capteurs n’est apprise pendant cette estimation.

Le calcul ne modélise ni variations de stock, ni dynamique thermique ou de qualité, ni consignes de stations. Les bornes d’exploitation des équipements ne sont pas évaluées. La preuve se limite à l’étude synthétique hors ligne.
