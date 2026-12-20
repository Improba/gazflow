# D14 · Résidus compacts sur GasLib-135

Sur la journée publiée du 135, la médiane de simulation baisse de
**5,0 %**, de 10,666 à 10,134 s. Le rapport des médianes vaut
1,052 fois. Le candidat est plus rapide dans 15/20 paires et la
médiane des écarts relatifs au sein des paires est de −2,58 %.
La variation du pic résident médian est de -548 Kio. Les deux bras donnent
respectivement 0/20 et 0/20 simulations sous la cible de 2 s.

| Mesure | Référence `ff83678` | Candidat `0b26a3a` |
|---|---:|---:|
| Médiane de simulation en s | 10,666 | 10,134 |
| 95e centile de simulation en s | 11,419 | 10,928 |
| Maximum de simulation en s | 11,442 | 11,440 |
| Médiane du processus en s | 11,637 | 11,101 |
| Temps CPU médian en s | 18,096 | 17,440 |
| Pic résident médian en Kio | 586902 | 586354 |
| Assemblage médian en s | 5,403 | 5,191 |
| Historique médian en s | 0,998 | 0,965 |
| Newton médian en s | 6,296 | 6,031 |
| Préparation médiane en s | 0,728 | 0,683 |
| Résultats médians en s | 1,661 | 1,596 |

Le candidat sépare les résidus de conduite et leurs échelles de bilan
des dérivées et des termes spatiaux. L’évaluation scalaire écrit ainsi
dans un tampon plus compact. Le temps d’assemblage baisse dans
17/20 paires. Il est inclus dans le temps de Newton. Le processus
complet mesure aussi l’import, l’initialisation et la sérialisation.
[Calcul des résidus compacts](residus-compacts.md)

## Protocole et portée

La comparaison utilise l’exécutable exact de `ff83678` et le
candidat identifié par le préfixe SHA-256 `0b26a3a`. Les deux
binaires sont instrumentés avec `d14-timings`. Le criblage de trois
paires donne deux paires favorables au candidat. La série principale
utilise les mêmes binaires, avec une paire de chauffe suivie de vingt
paires en ordre alterné, deux fils Rayon et un quota de deux CPU sans
affinité imposée. Le scénario utilise TR-BDF2 avec doublement du pas
et un pas maximal de 300 s. [Protocole du banc](README.md)

Les 42 exécutions de la série principale atteignent 86 400 s avec
3 533 cellules, 288 pas acceptés, aucun rejet, 1 728 étages et deux
factorisations numériques. Les empreintes des échantillons et de
l’état terminal, les compteurs d’appels et les diagnostics concordent
avec ceux de la référence. [Relevé compact](residus-compacts-mesures.json)

Le candidat est plus rapide dans 9/10 paires lorsqu’il passe en premier
et dans 6/10 lorsqu’il passe en second. L’ampleur du gain reste
exploratoire sur ce poste partagé. La comparaison porte sur la journée
publiée du 135, avec gaz tabulé fixe et 29 stations en dérivation forcée.
