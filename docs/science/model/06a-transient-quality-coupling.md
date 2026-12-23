# Couplage hydraulique de la qualité transitoire

Le [parcours des fronts](../validation/transient/c05/colonnes45/README.md)
associe chaque conduite de stockage à sa colonne par ordre d’identifiant.
Le moteur vérifie l’égalité des ensembles de clés avant de former le plan.
Les conduites à débit nul gardent leur place et les transferts directs ne
créent pas de colonne. Les trois parcours par front deviennent linéaires
en nombre de conduites. Le coût du calcul des mélanges reste distinct.

Le maillage hydraulique décrit une conduite par les pressions et débits de
ses points. La file de lots suit la matière le long de la conduite, dans
son orientation déclarée et en coordonnée de masse. Sur chaque maille,
le solveur calcule la composition moyenne en intégrant les concentrations
molaires des lots entre ses deux bornes de masse. Pour la maille `j`,
l'intervalle de masse commence à la somme des stocks hydrauliques des
mailles précédentes. Les bornes sont ramenées à la masse totale de la
file pour tenir compte de l'écart de résolution déclaré. Cette mise à
l'échelle des bornes ne modifie aucun lot.

## Factorisation du mélange à débits fixes

Pendant un intervalle hydraulique, le passage d’un front change les apports
connus aux nœuds. Pour chaque constituant, la matrice du bilan amont garde
une diagonale unité avant transfert. Chaque transfert direct de i vers j
soustrait, à la ligne j et à la colonne i, le rapport entre le débit reçu
et le débit total entrant en j, si j est alimenté. Un nœud inactif conserve
sa composition de référence. Un débit significatif dépourvu de référence
amont provoque toujours un refus.

Le [transport](../../../back/crates/gazflow-core/src/quality/transport.rs)
limite le réemploi de la [factorisation LU](../../../back/crates/gazflow-core/src/quality/mixing.rs)
à un plan de flux immuable. Chaque nouvelle résolution recalcule les nœuds accessibles
depuis les apports, prépare les seconds membres et résout les systèmes.
Un changement de cet ensemble impose une nouvelle factorisation. Le plan
est détruit à la fin de l’intervalle. Aucune solution de mélange
n’est reprise comme solution du plan suivant.

Le [banc de transport sur 4 197 nœuds](../validation/transient/c05/lu42/README.md)
mesure séparément ce travail sur des instantanés de 150 s. Son gain ne
s’applique pas au temps de la résolution hydraulique ni au calcul de la
journée entière.

### Conditions de réemploi du mélange

Dans le cas isotherme sans audit de livraison, le plan fixe les débits,
les injections, les constituants et la topologie. La seule entrée variable
du mélange est la composition à chaque port par lequel de la matière
quitte une conduite. Le premier calcul reste obligatoire. À chaque front,
le moteur compare les fractions molaires à ces ports avant et après le
déplacement des parcelles, y compris les deux extrémités d’une conduite
en déstockage. La comparaison porte sur les bits des nombres flottants,
y compris le signe des zéros.

Avec des entrées identiques, les apports et les nœuds accessibles sont
identiques. Les nœuds sans apport gardent leur composition. Les équations
et le contrôle local par constituant ont donc déjà été évalués sur les
mêmes valeurs. La solution reste utilisable au front suivant ou au dernier
échantillon. Dès qu’une fraction change, tout le mélange est recalculé.
La fusion de deux parcelles peut changer une fraction sans changer le nombre
de parcelles. Les tests exercent cette situation dans les deux sens.

Le bilan des échanges, les défauts de débit, les masses et les contrôles
de fin d’intervalle restent calculés. Le réemploi s’arrête à chaque
nouvelle avance hydraulique. Les modes thermiques et de suivi de provenance
recalculent le mélange à chaque front. Le [banc et les journées pilotées](../validation/transient/c05/stabilite46/README.md)
distinguent le gain à débits imposés et le temps du scénario entier.

## Composition et stocks hydrauliques

Chaque étage implicite lit par défaut la composition de maille
[prédite à sa propre date](#prédire-la-composition). Les densités et
coefficients de la loi de conduite viennent de cette composition, de la
température et de l'équation d'état sélectionnée. Une table est utilisable si les compositions de maille
appartiennent au simplexe de sources déclaré. Un élément algébrique utilise
la composition du nœud amont selon le débit précédent.

Sur une interface, deux mailles de compositions différentes ont une
pression et un débit communs et chacune une masse volumique côté maille.
Le stock hydraulique de la maille est
`A Δx (ρ_gauche + ρ_droite) / 2`. Les deux densités sont conservées dans
l'état sauvegardé. Le pas suivant conserve ces valeurs historiques dans
son équation de continuité, même lorsqu'il emploie la nouvelle composition
de la maille. Les masses volumiques associées aux points d'interface dans
la vue `pipes` sont celles de la maille qui précède le point dans
l'orientation de la conduite. `pipe_cell_density_kg_m3` fournit les deux
valeurs de chaque maille.

L'initialisation depuis une solution stationnaire reprend les compositions
des conduites et des nœuds. Pour une solution stationnaire homogène, elle
utilise la composition stationnaire pour tous les lots initiaux. Cela
permet d'étudier un changement de recette à partir d'une conduite déjà
en service. Pour les injections, une recette explicite prime sur la
composition importée. À défaut, l'injection résolue reçoit la composition
de référence du calcul. Les frontières transitoires sont spécifiées en
débit massique ou en pression. Les nominations en énergie appartiennent
au couplage stationnaire.

Dans `simulate`, le calendrier accepte les ruptures de recette
`injection_composition_knots`. Chaque carte remplace entièrement les
surcharges précédentes. Les nœuds omis utilisent leur recette de base
et une carte vide restaure toutes les recettes de base. La carte est
constante jusqu'à la rupture suivante et la valeur publique à la date
de rupture est la nouvelle recette. Le dernier pas avant la rupture
utilise la recette à gauche jusqu'à sa fin. Le premier pas qui suit
repart en Euler avec la recette à droite. Une impulsion finie se
décrit donc avec une carte contenant l'injection au début, puis une
carte vide à la fin.

## Prédire la composition

Les débits d'un pas dépendent de la composition du gaz, qui dépend des débits.
Avec `composition_coupling = "lagged"`, l'hydraulique lit la composition et la
température de la fin du pas précédent. L'erreur sur la pression est alors
proportionnelle à la durée du pas. Après un changement brusque de recette à
pression imposée, le débit peut aussi osciller d'un pas à l'autre.

Le réglage par défaut, `predicted`, résout les deux ensemble à chaque étage :

1. **Prédire.** Une copie des lots avance avec les débits du pas précédent,
   jusqu'à `t + γΔt` puis `t + Δt`. La masse d'une maille à cette date vient de
   ses deux débits d'extrémité, `m + τ (ṁ_entrée − ṁ_sortie)`.
2. **Résoudre** l'étage avec cette composition.
3. **Corriger.** Les débits résolus remplacent les débits supposés, et l'étage
   est résolu de nouveau. La boucle s'arrête quand la correction ne change plus
   aucune densité de maille de plus de 10⁻⁵ en relatif.

La boucle accélère sa convergence avec les deux dernières corrections (méthode
de la sécante), en restant entre des débits déjà résolus. Après trente
corrections sans accord, l'étage est refusé et le pas peut être réduit. Une
correction qui change les densités de moins de 2 % ajuste seulement la masse
des lots aux extrémités des conduites. Au-delà, tous les lots sont avancés de
nouveau. Sur une [journée à 4 197 nœuds](../validation/transient/c05/composition56/README.md)
à 300 s, ce raccourci change les pressions de 0,9 Pa en moyenne quadratique,
et de 68 Pa au plus, dans un tronçon isolé.

**En thermique**, la copie porte aussi l'enthalpie des lots, la paroi et le sol.
Le travail de pression utilise les vitesses de variation des pressions du
dernier pas accepté, conservées dans l'état de reprise.

La copie est ensuite abandonnée. **Le transport accepté part toujours des lots
du dernier état, avec les débits résolus et les mêmes contrôles de masse.**
Le schéma TR-BDF2 retrouve l'ordre deux lorsque la solution est régulière. Un
front net qui franchit une maille réduit cet ordre. Le contrôle adaptatif du
pas suppose toujours l'ordre un, par prudence.

[Solutions exactes](../validation/transient/couplage56/README.md) ·
[Essai de raffinement](../../../back/crates/gazflow-core/tests/transient_composition_prediction.rs) ·
[Journées à 4 197 nœuds](../validation/transient/c05/composition56/README.md)

## Limitation du nombre de lots

Avec `parcel_reduction`, une tranche injectée ne peut être réunie à sa voisine que si toutes les fractions molaires x se trouvent dans la même classe ⌊x/Δx⌋ et si les seuils protégés sont respectés. La nouvelle composition est formée à partir des sommes de moles par constituant. En thermique, le moment m(h + gz) est additionné avant inversion de l’enthalpie. L’histoire de reprise conserve la politique choisie. Une capacité insuffisante provoque un refus explicite.

La classe ne borne ni la dérive cumulée d’un temps de passage après plusieurs mélanges, ni l’erreur locale de température. Le [banc de front, d’inversion et de mélange](../validation/transient/c02-quality-memory/README.md) compare séparément conservation, étalement, phase et volume sérialisé. L’absence de réduction reste le comportement par défaut.

## Traçage des livraisons

L’option `delivery_audit` suit en parallèle deux quantités extensives. Pour chaque lot, on additionne les moles de chaque constituant et les masses de chaque provenance, y compris le stock initial. Une injection externe porte l’identité du nœud d’entrée. Un prélèvement retire la même proportion de chaque traceur du lot rencontré. L’origine restituée pour une livraison est donc une répartition massique. Deux sources de composition identique restent distinctes.

L’énergie chimique supérieure de la livraison est la somme des produits du nombre de moles par le PCS molaire de chaque constituant. Sa division par la masse livrée donne le PCS massique moyen. Le volume de référence s’intègre par sous-intervalle de transport. Les extrema de l’indice de Wobbe et les durées hors limites H₂ ne portent que sur les périodes d’écoulement. Les bornes H₂ sont inclusives et protégées lors des réductions. Ni l’énergie chimique ni la provenance ne se substituent au bilan thermique avec travail de pression. Le [banc de mélange et d’inversion](../validation/transient/c04-delivery/README.md) fixe les références de combustion et de comptage.

## Quadrature conservative et pas adaptatif

Euler transporte les lots avec les flux aux ports du schéma boîte en
fin de pas pendant tout `Δt`. Pour TR-BDF2, avec
`γ = 2 − √2`, `a = γ/2` et
`β = −(1 − γ)²/[γ(2 − γ)]`, les flux aux trois états évalués sont
appliqués dans l'ordre `t`, `t + γΔt` et `t + Δt`, pendant
respectivement `(1 − β)aΔt`, `(1 − β)aΔt` et `aΔt`. Ces durées sont
les poids de la quadrature de masse, en secondes. Elles conservent
l'intégrale signée du flux d'extrémité de chaque conduite, y compris si
le sens varie au cours du pas. Les mêmes poids s'appliquent aux flux
des organes, aux frontières et au combustible. Les trois états d'évaluation
sont des approximations des flux au cours du pas. Un épuisement non
physique du stock lors de cette reconstruction conduit au rejet du pas.

Le bilan de la file est comparé au stock hydraulique de chaque conduite.
L'écart toléré provient du résidu de continuité des mailles et de
l'arrondi flottant. L'écart signé figure dans le résultat et l'état de
reprise. À la reprise, la file, les densités côté maille et les flux
précédents sont contrôlés ensemble. Le bilan en moles cumule les
injections, les soutirages et le combustible sur l'intervalle accepté.

Le contrôleur compare l'hydraulique d'un pas entier et de deux demi-pas.
Chaque demi-pas transporte ses propres lots et le deuxième suit la
composition produite par le premier. Le résultat accepté cumule les
deux bilans et conserve les lots du deuxième demi-pas. Quand la
composition varie, il suppose un couplage d'ordre un, y compris avec
TR-BDF2 hydraulique. C'est exact pour `lagged` et prudent pour `predicted`. Si les recettes et l'état initial sont uniformes,
le contrôleur conserve l'ordre de la méthode hydraulique. Les essais rejetés n'affectent ni la file ni le bilan
de l'état accepté. [Essais du couplage transitoire](../../../back/crates/gazflow-core/tests/transient_quality_coupling.rs)
