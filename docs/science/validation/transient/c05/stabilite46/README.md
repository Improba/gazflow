# Transports successifs sans changement de composition

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

À débits imposés, la durée médiane diminue de **34,47 %** sur le
méthane homogène et de **33,76 %** avec 24 parcelles alternées.
Ces deux cas durent 150 s de temps simulé. La journée hydraulique
met aussi en jeu onze gaz sources et des variations de débit.

## Quand réutiliser le mélange ?

Le [profil du réseau de 4 197 nœuds](../profil46/README.md) attribue au
mélange et au déplacement des parcelles deux tiers du temps de calcul.
Pour déterminer si la résolution précédente reste valable, le moteur
compare les compositions qui sortent de chaque conduite pendant un
même intervalle hydraulique. Les apports externes et les flux sont alors
fixés. Si les compositions restent identiques bit par bit, le dernier
mélange reste valable. Le réemploi est limité au transport isotherme
sans audit de livraison et ne franchit pas un changement de plan.

La [description du modèle](../../../../model/06a-transient-quality-coupling.md#conditions-de-réemploi-du-mélange)
détaille l’invariant. Les [tests](../../../../../../back/crates/gazflow-core/tests/transient_transport.rs)
vérifient notamment une vidange par les deux extrémités, puis une
variation de composition sans changement du nombre de parcelles.

La version complète évite aussi de construire une parcelle de masse
nulle et de vérifier deux fois la classe de fractions déjà reconnues
égales. La composition de la parcelle en place est conservée dans ce
cas comme avant. Les contrôles de masse, de température et de provenance
restent applicables. Aucune tolérance ne change.

## Comparaisons courtes

| Version contre le témoin | Cas | Témoin (ms) | Variante (ms) | Réduction des médianes | Paires plus rapides |
|---|---|---:|---:|---:|---:|
| Mélange seul | Méthane homogène | 153,46 | 115,40 | 24,80 % | 8/10 |
| Mélange seul | 24 parcelles | 174,14 | 138,62 | 20,40 % | 6/10 |
| Complète | Méthane homogène | 161,66 | 105,93 | 34,47 % | 10/10 |
| Complète | 24 parcelles | 201,82 | 133,68 | 33,76 % | 8/10 |

Les états et les bilans sérialisés concordent à l’octet près. Les durées
varient avec la charge. La version complète perd du temps sur deux paires
avec des fronts, jusqu’à 28,35 % sur l’une d’elles. Les deux séries ont
leurs propres témoins. La différence de leurs réductions ne mesure donc
pas la contribution isolée de la gestion des parcelles.

[Commandes et mesures brutes](reproduction.md)

## Journée hydraulique

Sur le réseau piloté, **les quatre paires prennent plus de temps**
avec les changements. Les gains du banc court ne se retrouvent pas
sur ces journées. Chaque ligne compare une intégration de 24 h à son
propre témoin. Une hausse positive indique un ralentissement.

| Variante | Ordre | Témoin (s) | Variante (s) | Hausse |
|---|---|---:|---:|---:|
| Mélange seul | Variante puis témoin | 182,119 | 185,275 | 1,73 % |
| Mélange seul | Témoin puis variante | 160,040 | 166,922 | 4,30 % |
| Complète | Témoin puis variante | 150,643 | 163,221 | 8,35 % |
| Complète | Variante puis témoin | 146,031 | 147,582 | 1,06 % |

Les [huit sorties contrôlées](bilan.json) retrouvent exactement la
même empreinte hors durées et pic de mémoire. Les deux séries utilisent
un quota de deux CPU. Des compilations et d’autres essais ont eu lieu
sur le même poste. Les deux témoins de chaque série diffèrent eux-mêmes
de plusieurs secondes. Deux paires ne permettent pas d’isoler l’effet
de la modification sur un poste dédié. Avec onze gaz sources, une seule
sortie différente oblige à reprendre le mélange du réseau entier.
Il faut compter le coût du contrôle dans ce cas.

La [journée pilotée](../pilotage42/README.md) comporte 325 fins de pas.
Le bilan de masse recomposé indépendamment à partir des stocks et des
apports nets présente un défaut maximal de 8,500 × 10⁻⁸ kg, inférieur à
10⁻⁷ kg. Le stock augmente de 2,102 kg sur la journée. Cette variation
physique est distincte du défaut de conservation. Aucune fin de pas ne
dépasse les limites de pression modifiées. Les 38 plafonds de pression
d’origine et le minimum de débit du régulateur 1 restent enfreints.

## Deux ou quatre threads pour le même calcul ?

Les quatre commandes se terminent en **moins de cinq minutes**. La
médiane passe de **144,51 s à deux threads** à **140,95 s à quatre threads**
(variation de -2,47 %). Il s’agit du même exécutable de banc
`echelle40` en profil `release`, avec l’amorce déjà préparée. Les
[fichiers de mesure](threads.json) et le [protocole](reproduction.md#deux-puis-quatre-threads)
distinguent le temps écoulé de la consommation CPU.

| Ordre | Rayon | Tâches Linux au pic | Stationnaire (s) | Journée (s) | Commande (s) | CPU (s) | Pic (Kio) |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 2 | 3 | 1,10 | 143,58 | 144,97 | 152,93 | 350116 |
| 2 | 4 | 5 | 1,10 | 139,41 | 140,78 | 154,66 | 350236 |
| 3 | 4 | 5 | 1,13 | 139,71 | 141,11 | 155,24 | 350520 |
| 4 | 2 | 3 | 1,14 | 142,65 | 144,05 | 152,02 | 350092 |

Le quota reste fixé à quatre CPU partagés, sans réservation de cœur.
La commande inclut la lecture, l’initialisation, l’intégration et
l’écriture. Les 325 observations des quatre sorties concordent exactement
avec le témoin. Elles incluent les pressions aux sorties 309 et 677,
les débits des régulateurs 1 et 110, les marges les plus proches,
le stock et les bilans. Le contrôle ne compare pas chaque variable
interne à chaque itération.

L’ordre croisé réduit l’effet d’une dérive régulière de charge.
Deux passages par réglage ne permettent ni de prévoir le 95ᵉ centile
ni de recommander quatre threads pour tous les réseaux. Le coût de
préparation d’une étude et celui de la recherche d’un pilotage ne sont
pas inclus. Aucune comparaison de débit de calcul avec SIMONE ne
découle de cette série.
