# Coût du contrôle inverse de Courant sur GasLib-135

Sur la journée calme, la médiane de simulation passe de **10,276 à 10,369 s**.
La médiane des écarts relatifs appariés est de **−2,10 %**. Le candidat
est plus rapide dans 13/20 paires, dont 7/10 quand il passe en premier et
6/10 quand il passe en second. Aucun des 40 passages mesurés ne tient
la cible de 2 s. Les [mesures](courant.json) conservent aussi la chauffe.

| Médiane | Référence | Candidat |
|---|---:|---:|
| Simulation en s | 10,276 | 10,369 |
| Processus en s | 12,622 | 12,534 |
| Temps CPU en s | 19,754 | 19,665 |
| Pic de mémoire résidente en Kio | 202100 | 201982 |

**Le gain sur la journée reste indéterminé.** Comparer les deux médianes
donne une hausse de 0,91 %. Comparer chaque passage à son voisin puis
prendre la médiane des variations donne une baisse de 2,10 %. La charge
du poste varie pendant la campagne. Après les six premières paires qui
ont déclenché la poursuite, le candidat gagne 7/14 fois avec une variation
appariée médiane de +0,32 %. La réduction du nombre d’évaluations locales
est mesurable indépendamment de ces temps.

## Travail évité

Une maille et sa voisine partagent une pression à leur jonction. Le
[balayage des mailles](../../../../../back/crates/gazflow-core/src/assembly/system/transient.rs)
réemploie la masse volumique et la célérité isotherme du dernier calcul
si les bits de la pression absolue concordent. La table de gaz doit
être fixe et commune. Une table locale par cellule désactive le réemploi.
La mémoire supplémentaire se limite à une entrée par tâche, sans partage
entre fils ni entre balayages. La complexité reste linéaire en nombre de mailles.

Le [test sur 64 cellules](../../../../../back/crates/gazflow-core/src/transient/pipe.rs)
compte 65 évaluations des propriétés pour 128 extrémités. Chaque extrémité
conserve le contrôle de vitesse avec sa propre section et son propre débit.
Les tests couvrent un changement de pression d’une unité du dernier bit,
le refus d’une vitesse excessive, les gaz locaux et l’ordre de sélection
du premier refus et des maxima égaux en séquentiel et en parallèle.

## Comparaison du 21 décembre 2026

La référence est le binaire du [bilan du 20 décembre](bilan-20-decembre.md),
compilé sur `f20088e`. L’arbre Git de `back` est identique sur `ae9d35b`.
Le candidat inclut aussi le [correctif de reprise](../../transient/b04-conditional-events.md#reprise-après-un-saut).
Les empreintes des trois sources mesurées et des deux exécutables sont
dans le relevé. Après mesure, la mise en forme de `step_control.rs`
a changé sur cinq blocs sans modification des opérations.
La mesure porte sur les versions complètes.

Rejouer le [banc D14](README.md) avec Rust 1.88.0 et `nlp-ipopt`,
sans `d14-timings`, deux fils Rayon, deux CPU partagés sans affinité.
Le profil de demande monte de 0,01 % à midi et les 29 stations restent
en dérivation. Utiliser le doublement TR-BDF2 avec plafond de 300 s.
Les empreintes sont calculées après la simulation. La durée du processus
inclut ce calcul et l’initialisation.

Une paire de chauffe passe dans l’ordre référence puis candidat. Les
paires suivantes alternent l’ordre, candidat en premier pour les impaires.
Le protocole prévoit de poursuivre la même série après six paires si
au moins trois favorisent le candidat et si la médiane des variations
`100 × (temps candidat / temps de référence − 1)` est négative. Les six
premières paires sont favorables. Elles restent incluses dans les vingt.
Cette règle de poursuite et la charge variable du poste limitent la portée
des résultats. Ces mesures ne déterminent pas la vitesse relative à SIMONE.

Les 42 calculs concordent sur les empreintes des échantillons et de
l’état final, les diagnostics et les compteurs. Chaque journée atteint
86 400 s avec 3 533 cellules, 288 pas acceptés, aucun rejet, 1 728 étages
et deux factorisations numériques. Cette égalité concerne la trajectoire
de référence. Elle ne préjuge pas du comportement sur une composition variable.
