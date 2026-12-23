# Couplage hydraulique de la thermique transitoire

Le solveur conserve la température dans les mêmes lots que la composition.
La thermique peut être activée avec un gaz homogène. Dans ce cas, le
stock de lots est présent dans l'état de reprise et le résultat expose
le bilan thermique. Une étude qui active également la qualité obtient
les deux bilans à partir des mêmes flux et du même stock.

## État initial, équation d'état et reprise

À partir d'une solution thermo-hydraulique stationnaire, chaque maille
initialise un lot à sa composition et sa température stationnaires.
Son enthalpie augmentée de l'énergie potentielle est évaluée à la
pression et à l'altitude du milieu de maille. Les masses proviennent du
schéma boîte évalué aux deux pressions de bord, avec la température
représentative de la maille. À partir d'une solution isotherme, tous
les lots partent de la température de référence du calcul. Les nœuds
partent de leurs températures stationnaires ou de cette même référence.

À chaque étage, dans les lots [prédits à sa date](06a-transient-quality-coupling.md#prédire-la-composition), chaque maille reçoit une composition et une enthalpie
moyennes pondérées par les fractions de masse des lots qu'elle recouvre.
Le solveur inverse l'enthalpie moyenne à la pression et à l'altitude
du milieu de la maille pour retrouver sa température représentative.
Il utilise ces valeurs dans les fermetures hydrauliques de l'étage. L'historique de continuité conserve les
densités côté maille du pas précédent. Pour deux mailles de températures
différentes, la masse volumique peut donc différer des deux côtés d'un
même point de pression. Le résultat `cell_temperature_k` affiche les
températures calculées des lots aux pressions finales.

La reprise sauvegarde les lots thermiques, les densités côté maille,
les derniers débits aux ports et les températures de refoulement. Le
premier terme de la quadrature TR-BDF2 utilise les conditions réalisées
à cet instant. Les organes algébriques emploient la température du
nœud amont selon le débit précédent pour leurs équations hydrauliques.
Le transport enthalpique suit le débit réalisé à chaque étage et le
refoulement de la station après refroidissement.

## Travail de pression et bilan du pas

À faible Mach, le transport fait évoluer `h + gz` avec l'échange
sol-gaz et le travail local `(1/ρ)∂p/∂t`. Pour chaque maille, le
taux eulérien est calculé à position fixe à partir de la moyenne
des pressions aux deux bords au début et à la fin du pas physique.
Il reste constant pour les sous-intervalles de quadrature du même pas.
Les poids positifs d'Euler ou de TR-BDF2 sont identiques pour les flux
de masse et d'enthalpie. L'intégrale de pression est calculée séparément
à partir du volume géométrique de chaque maille et de sa variation de
pression. Le résultat publie les échanges par frontière, avec le sol
et avec les stations, le combustible, le travail de pression et le
résidu du bilan en énergie interne `u + gz`. Le pas vérifie aussi
que le résidu reste sous `1e-10` de l'échelle énergétique, majorée
du défaut de continuité certifié et converti en joules.

Le pas adaptatif contrôle aussi l'écart de température finale entre
un pas entier et deux demi-pas, sur les mailles de conduite. Il utilise
le même facteur relatif que pour la masse volumique et le débit, plus
un plancher absolu `absolute_temperature_k` de 0,001 K par défaut.
Le décalage d'un pas du couplage thermique donne un ordre nominal un.
Chaque demi-pas calcule sa propre variation de pression et fait évoluer
les lots sur la base de l'état transmis par le demi-pas précédent.
Un pas accepté conserve le second état et additionne les bilans
des deux intervalles.

Les lots entrants fusionnent avec le dernier lot de l'extrémité lorsque
leurs températures diffèrent d'au plus `absolute_temperature_k` (même
option que ci-dessus, 0,001 K par défaut) et que les compositions
coïncident. La fusion conserve la masse, les moles et `m (h + gz)` ; la
température du lot fusionné vient de l'inversion de l'EOS sur l'enthalpie
moyenne, à la pression et à l'altitude du nœud d'entrée. Sans cette
fusion, l'échange avec le sol ou le travail de pression sépare la dernière
tranche d'entrée du gaz frais à chaque sous-intervalle : chaque tranche
engendrerait un événement de front qui découpe le pas du réseau entier.
Les variations de température inférieures à ce seuil ne sont donc plus
résolues (voir [05-thermal.md](05-thermal.md)) ; l'enthalpie reste
conservée.

## Paroi, sol et conditionnement facultatifs

Avec `thermal.dynamic.pipes`, chaque maille possède deux températures de reprise supplémentaires, paroi et couronne de sol. Pour une longueur L, une couche homogène de rayons a et b, de conductivité k et de capacité volumique c, les paramètres sont C = π(b² − a²)Lc en J/K et R = ln(b/a)/(2πkL) en K/W. Le film interne ajoute 1/(2πaLh). La température du champ lointain est imposée. L’absence de configuration radiale conserve l’échange global historique.

Pour deux capacités finies C₁ et C₂ reliées par R, le flux intégré de 1 vers 2 vaut (T₁ − T₂) C* [1 − exp(−Δt/(RC*))] avec C* = C₁C₂/(C₁ + C₂). Le transfert est débité et crédité une seule fois. La limite avec le champ lointain prend C* égal à la seule capacité finie. La composition et la capacité calorifique du gaz sont gelées pendant l’échange. Les deux demi-intervalles autour de l’advection et la reprise d’une température commune par lot peuvent diffuser un front. La conservation intégrale ne démontre pas à elle seule la précision temporelle.

Lorsque plusieurs contacts partagent du gaz ou une paroi, le calcul résout [tous les contacts gaz-paroi simultanément](../validation/transient/paroi53/README.md) par exponentielle du système à capacités gelées. La somme de Poisson applique les échanges par contact sans former de matrice dense. Le pas est subdivisé pour que le produit du taux maximal de relaxation par la durée reste inférieur ou égal à 16. Au-delà de 1 024 subdivisions nécessaires dans cet échange, le calcul demande de réduire le pas. Les paires indépendantes sur un maillage aligné gardent la formule analytique à deux capacités.

Un conditionneur d’injection suit la consigne d’enthalpie à la pression du pas, dans la limite de ses puissances de chauffage et de refroidissement. Son apport au gaz est positif en chauffage. Le bilan d’ensemble inclut cet apport, les échanges avec le champ lointain et les variations des deux stocks thermiques. Un échange interne gaz-paroi ne doit pas être ajouté une seconde fois. L’état de reprise vérifie les paramètres radiaux et le maillage. Voir [paramètres, cas scellé et cycle de trois jours](../validation/transient/c03/README.md).

## Températures d'injection

Le calendrier `injection_temperature_knots` fournit des surcharges
maintenues constantes entre deux dates. Une carte vide restaure les
températures d'injection de base. En l'absence de surcharge, le calcul
utilise la température d'injection déclarée pour le nœud, puis la
température de la source importée. Une frontière où le débit devient
entrant doit disposer de l'une de ces températures. La température de
référence sert à l'état initial et aux fermetures locales. À une
rupture de température, le dernier pas à gauche
emploie l'ancienne température jusqu'à la date de rupture et le premier
pas à droite repart en Euler avec la nouvelle. Le calendrier de
composition suit la même règle et peut changer à la même date.

[Essais du couplage thermique transitoire](../../../back/crates/gazflow-core/tests/transient_thermal_coupling.rs)
