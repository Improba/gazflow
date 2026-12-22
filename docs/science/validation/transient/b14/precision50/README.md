# GasLib-11 à service fixé, sensibilité aux tolérances de Newton

**Le nominal et la pointe avec soutien de pression et de vitesse passent les
contrôles B14 aux deux précisions. La pointe avec le seul soutien de pression
reste refusée.** Aux sorties 02 et 03, le défaut apparaît à 4 h 55 et atteint
26 544,30 Pa à 7 h 05. Resserrer les tolérances ne résout pas ce manque de
pression.

Le [protocole](protocole.md) compare deux réglages sur chacun des trois
calendriers déjà publiés. Le nominal et la pointe ont des demandes différentes.
L’égalité du service est vérifiée **entre réglages du même calendrier**.
Le [banc de maillage](../maillage11.md) faisait varier la discrétisation.
Ici, on garde les 28 cellules par conduite et les 288 pas TR-BDF2 de 300 s.

## Les bilans ne s’améliorent pas tous de la même façon

Le réglage de [service](../service11.md) utilise les tolérances relative
et de continuité de 10⁻¹⁰ et 10⁻¹². Le réglage resserré reprend celles
de la [variante C](../../../planning/replan49/README.md), 2 × 10⁻¹³ et
10⁻¹⁴. Sur le [moteur généralisé](../../../planning/newton50/README.md),
le second réglage autorise une correction finale avec organes actifs.
Les deux tolérances changent ensemble, dès le calcul stationnaire.
Ces mesures ne permettent donc pas d’isoler l’effet de cette correction.

| Calendrier | Marge minimale de pression aux deux réglages (Pa) | Bilan signé de service (kg) | Bilan signé resserré (kg) |
|---|---:|---:|---:|
| Nominal | +13 951,86 | +5,340 × 10⁻⁸ | −2,177 × 10⁻⁹ |
| Pointe avec les deux soutiens | +11 110,60 | +6,973 × 10⁻¹⁰ | −8,841 × 10⁻¹⁰ |
| [Pointe avec pression seule](../pointe11-bis.md) | −26 544,30 | −9,071 × 10⁻¹⁰ | +7,389 × 10⁻¹¹ |

Les six bilans à 24 h respectent le seuil de 10⁻⁷ kg. Sur la pointe avec
les deux soutiens, le défaut final augmente légèrement en valeur absolue.
La somme des valeurs absolues des défauts par pas diminue de 7,810 × 10⁻⁹
à 7,632 × 10⁻⁹ kg. Le bilan signé dépend aussi des compensations entre pas.

## Vérification du service

Les [deux exécutions](resultats.json) concordent sur les six lignes complètes
de résultats. Les trois parcours au réglage de service retrouvent les
empreintes de trajectoire historiques. Le [lecteur](compare.py) reprend
les [contrôles B14](../journee.md) et reconstitue par interpolation des
valeurs horaires les trois demandes, la pression d’entrée et les vitesses
des deux stations. Sur les 289 états de chaque journée, état initial inclus,
l’erreur maximale atteint 1,43 × 10⁻¹⁴ kg/s au plus sur les demandes,
2,85 × 10⁻¹⁴ tr/s sur les vitesses et 1,87 × 10⁻⁹ Pa sur la pression
prescrite. Les trois paires conservent les mêmes modes et limites actives.

Écarts maximaux entre les deux réglages aux 288 fins de pas communes,
sur les 11 pressions nodales, les 11 débits d’entrée d’arc, les deux
consommations instantanées de combustible et le stock des huit conduites.

| Calendrier | Pression (Pa) | Débit (kg/s) | Combustible (kg/s) | Stock (kg) |
|---|---:|---:|---:|---:|
| Nominal | 4,63 × 10⁻⁵ | 5,03 × 10⁻⁹ | 2,46 × 10⁻¹¹ | 1,82 × 10⁻⁶ |
| Pointe avec les deux soutiens | 6,05 × 10⁻⁹ | 2,56 × 10⁻¹³ | 9,99 × 10⁻¹⁶ | 4,19 × 10⁻⁹ |
| Pointe avec pression seule | 2,79 × 10⁻⁹ | 2,27 × 10⁻¹³ | 7,77 × 10⁻¹⁶ | 2,33 × 10⁻⁹ |

Le contrôle porte sur les états observés. Il ne garantit rien entre deux
pas. Les journées et les commandes sont synthétiques. Leurs écarts ne
mesurent ni une erreur par rapport au terrain ni une économie.

## Reproduction

Avec le corpus local de [B14](../journee.md), monter un répertoire neuf
en écriture sous `/out` dans le conteneur backend limité à deux CPU.
Depuis `/app/back`, lancer la [sonde](../../../../../../back/crates/gazflow-io/tests/support/pointe11.rs)
dans deux processus distincts. La sonde conserve chaque refus. Le lecteur
exige les deux refus de pression du témoin et la réussite des autres cas.
Comparer aussi le rapport à l’archive. Les empreintes exactes dépendent de
la plateforme.

```sh
set -eu
export RAYON_NUM_THREADS=2 CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=1
for n in 1 2
do
  cargo test --locked --offline --release -p gazflow-io --test transient_day_active pointe11::speed_support::precision_days -- --ignored --exact --nocapture --test-threads=1 2> "/out/precision$n.log"
done
d=/app/docs/science/validation/transient/b14/precision50
python3 -B "$d/compare.py" /out/precision1.log /out/precision2.log > /out/resultats.json
diff -u "$d/resultats.json" /out/resultats.json
python3 -B -m unittest discover -s "$d" -v
```
