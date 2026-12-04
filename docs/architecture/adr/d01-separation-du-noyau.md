# D1. Isoler le noyau de calcul

## Contexte

Le calcul 0.2.x dépend du serveur et de réglages de processus.

## Décision

La bibliothèque gazflow-core reçoit ses entrées en mémoire et renvoie des valeurs typées. Le serveur et les parseurs gèrent les entrées et sorties.

## Conséquences

L1 vérifie ces frontières par un test de code source et du graphe des dépendances normales.
