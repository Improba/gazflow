# D14 · Coût du rapport de Newton et de la loi de Colebrook

Sur la journée publiée du 135, la médiane de simulation baisse de
**13,8 %**. Le nouveau moteur est plus rapide dans 20/20 paires. Le
rapport des médianes est de 1,160 fois. La variation du pic résident médian
est de -180 Kio. Les deux versions donnent respectivement 0/20 et 0/20
simulations sous la cible de 2 s.

| Mesure | fe2a512 | 600bb6e |
|---|---:|---:|
| Médiane de simulation en s | 12,854 | 11,081 |
| 95e centile de simulation en s | 13,587 | 11,665 |
| Maximum de simulation en s | 13,825 | 11,753 |
| Médiane du processus en s | 13,755 | 11,959 |
| Temps CPU médian en s | 21,306 | 19,246 |
| Pic résident médian en Kio | 585834 | 585654 |
| Assemblage médian en s | 6,181 | 5,928 |
| Historique médian en s | 1,280 | 1,275 |
| Newton médian en s | 8,472 | 6,732 |
| Préparation médiane en s | 0,654 | 0,658 |
| Résultats médians en s | 1,627 | 1,535 |

Cette mesure précède le [raffinement de l’inversion GERG](../../cases/gerg-nist-grid/README.md).
La correspondance bit pour bit concerne uniquement les deux versions de
ce tableau.

## Ce qui a changé

Le [rapport de convergence](../../../../../back/crates/gazflow-core/src/assembly/system.rs)
interroge un indicateur par équation au lieu de rechercher chaque ligne de
continuité dans un arbre ordonné. La [loi scalaire de frottement](../../../model/02-pipe.md)
ne répète pas une itération de Newton qui a déjà reproduit exactement
le même nombre en virgule flottante. Les calculs de dérivées conservent
les cinq itérations. Les deux changements ont été mesurés ensemble.
L’assemblage fait partie du temps de Newton, les postes ne se somment pas.

## Reproduction et portée

Utiliser le [protocole du banc](README.md) et les deux révisions
[`fe2a512`](https://github.com/Improba/gazflow/commit/fe2a51207a4d12c6a49ea585a614c52123463435)
et [`600bb6e`](https://github.com/Improba/gazflow/commit/600bb6efa3e1930fdbbef7dfb57f5e74a0b3cd85).
Le premier binaire est celui du bras candidat de la campagne précédente.
Les deux programmes sont instrumentés avec `d14-timings`. Deux fils Rayon,
quota de deux CPU sans affinité sur poste partagé. Une paire de chauffe
écartée puis vingt paires en alternance, maximum de 300 s par pas.
Le temps du processus comprend aussi l’import et la sérialisation.

Le [relevé compact](mesures-600bb6e.json) conserve les 42 exécutions.
Elles couvrent toutes 24 h avec 3 533 cellules, 288 pas acceptés, aucun
rejet, 1 728 étages et deux factorisations. Les empreintes des échantillons
et de l’état terminal concordent avec celles de la [campagne précédente](mesures-fe2a512.json).
Le [vérificateur](verifier_mesures.py) recalcule les statistiques et contrôle
la continuité des empreintes. Cette mesure sur poste partagé ne vaut pas
recette du délai de 2 s. Aucun temps de SIMONE ne figure dans les relevés.
