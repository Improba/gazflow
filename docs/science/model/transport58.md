# Mélange à débits fixes et fronts de composition

À chaque phase hydraulique, les débits aux deux extrémités des conduites
sont fixés. Une conduite apporte la composition de la parcelle visible à
sa sortie. Un organe sans stockage relie instantanément les deux nœuds.
Le [plan de flux](../../../back/crates/gazflow-core/src/quality/transport/plan.rs)
distingue ces deux dépendances.

## Équations et ordre du calcul

Pour une espèce, $b_i$ désigne le flux molaire apporté au nœud $i$ par
les conduites et les injections en mol/s, $Q_i$ le débit massique total
reçu en kg/s et $q_{ji}$ le débit reçu de $j$ après les prélèvements
éventuels. Sur un nœud alimenté, la concentration $c_i$ en mol/kg vérifie

$$
c_i = b_i / Q_i + \sum_j (q_{ji}/Q_i)c_j .
$$

Le [calcul direct](../../../back/crates/gazflow-core/src/quality/transport/forward.rs)
ordonne les nœuds du graphe des organes sans stockage en amont puis en
aval. Les conduites peuvent former des boucles. Une boucle d'organes
sans stockage demande la [résolution matricielle](../../../back/crates/gazflow-core/src/quality/mixing.rs).
Cette dernière reste aussi active en présence de thermique, d'audit
des livraisons, de flux sources subnormaux ou de moins de deux recettes
d'injection distinctes. Cette dernière condition conserve le traitement
exact d'un réseau homogène. Un sommet sans origine identifiable garde
sa recette initiale sous la tolérance hydraulique du solveur.

Avec une seule alimentation, les fractions reçues sont conservées.
Aux jonctions, le calcul convertit les concentrations en fractions molaires,
puis vérifie les débits molaires à partir des fractions effectivement
transportées. La tolérance relative par constituant reste de 10⁻¹⁰ avec
le plancher d'arrondi des nombres subnormaux. L'ordre des additions peut
différer de la factorisation creuse, en particulier après une bifurcation.

Une sortie peut changer après retrait d'une parcelle entière ou fusion
dans la seule parcelle restante. La [colonne](../../../back/crates/gazflow-core/src/quality/batches.rs)
signale ces cas, y compris si une vidange est suivie d'un remplissage.
Le calcul réévalue alors les nœuds alimentés par les sorties de cette
conduite et leurs descendants sans stockage. Aucune valeur mémorisée ne
survit à l'intervalle de débits fixes. L'inventaire, les échanges aux
frontières et le contrôle des défauts hydrauliques restent calculés.

## Fusion isotherme avec réduction de parcelles

Pour deux masses $m_a$ et $m_b$ de masses molaires $M_a$ et $M_b$, la
part molaire du second apport est
$w_b=m_b M_a/(m_a M_b+m_b M_a)$. La [fusion](../../../back/crates/gazflow-core/src/quality/batches.rs)
utilise les masses rapportées à leur somme. Elle calcule directement le
poids du plus petit apport molaire et interpole depuis le plus grand.
Ainsi deux fractions identiques gardent leur valeur et un faible apport
reste représentable lorsque le poids du plus grand s'arrondit à un.
Le contrôle des classes et des seuils protégés s'applique aussi après
fusion. Aucune nouvelle tolérance de fusion n'est introduite.

## Contrôles

Les [essais de transport](../../../back/crates/gazflow-core/tests/transient_transport.rs)
couvrent un front à travers une conduite inversée et deux branches parallèles,
les échanges de deux pseudo-constituants de masses molaires différentes,
une recirculation avec combustible et les vidanges bilatérales. Le front
traverse 4 kg à 2 kg/s, puis les débits instantanés de 0,5 et 1,5 kg/s se
rejoignent. Sur cinq secondes, la sortie restitue 6 kg de dihydrogène et
9 kg de méthane. Les deux injections permutent à la phase suivante.
Ces solutions prédéterminées contrôlent le transport aux débits fournis.
La [campagne sur réseau](../validation/transient/c05/convergence58/README.md)
porte sur le calcul couplé.
