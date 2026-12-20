# D14 · Réemploi des termes spatiaux de conduite

Sur la journée publiée du 135, la médiane de simulation baisse de
**11,4 %**. Le nouveau moteur est plus rapide dans 20/20 paires. Le
rapport des médianes est de 1,129 fois. La variation du pic résident médian
est de 1182 Kio. Les deux versions donnent respectivement 0/20 et 0/20
simulations sous la cible de 2 s.

| Mesure | b064405 | f6262c7 |
|---|---:|---:|
| Médiane de simulation en s | 11,026 | 9,766 |
| 95e centile de simulation en s | 11,487 | 10,072 |
| Maximum de simulation en s | 11,563 | 10,463 |
| Médiane du processus en s | 11,942 | 10,655 |
| Temps CPU médian en s | 19,146 | 16,700 |
| Pic résident médian en Kio | 585396 | 586578 |
| Assemblage médian en s | 5,965 | 5,076 |
| Historique médian en s | 1,275 | 0,928 |
| Newton médian en s | 6,755 | 5,870 |
| Préparation médiane en s | 0,651 | 0,645 |
| Résultats médians en s | 1,524 | 1,519 |

## Ce qui a changé

Le [moteur de conduite](../../../model/02-pipe.md#historique-des-cellules-et-tableaux-de-newton-en-transitoire)
réutilise le terme spatial à état hydraulique identique dans un système
de conduites à gaz tabulé fixe. Les [tests du cache](../../../../../back/crates/gazflow-core/src/assembly/system/reuse_tests.rs)
confrontent les résidus et jacobiennes au calcul neuf. Les 29 stations
du 135 sont en dérivation forcée. Ce résultat ne mesure ni le coût de la
compression active ni celui d’un changement de composition.
L’assemblage fait partie du temps de Newton, les postes ne se somment pas.

## Reproduction et portée

Utiliser le [protocole du banc](README.md) et les deux révisions
[`b064405`](https://github.com/Improba/gazflow/commit/b0644056b49adb60d1c4651de82a4724cd6549a1)
et [`f6262c7`](https://github.com/Improba/gazflow/commit/f6262c747d04b3ddfe794fae0f2a85e8991aa2a4).
Le premier binaire est celui de la comparaison à un et deux fils.
Le code du candidat a reçu uniquement une mise en forme après la mesure.
Les deux programmes sont instrumentés avec `d14-timings`. Deux fils Rayon,
quota de deux CPU sans affinité sur poste partagé. Une paire de chauffe
écartée puis vingt paires en alternance, maximum de 300 s par pas.
Le temps du processus comprend aussi l’import et la sérialisation.

Le [relevé compact](reemploi.json) conserve les 42 exécutions.
Elles couvrent toutes 24 h avec 3 533 cellules, 288 pas acceptés, aucun
rejet, 1 728 étages et deux factorisations. Les empreintes des échantillons
et de l’état terminal concordent avec celles de la [campagne à un et deux fils](parallele.json).
Le [vérificateur](verifier_mesures.py) recalcule les statistiques et contrôle
la continuité des empreintes. Cette mesure sur poste partagé ne vaut pas
recette du délai de 2 s. Aucun temps de SIMONE ne figure dans les relevés.
