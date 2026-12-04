# D9. Séparer réussite et diagnostic

## Contexte

En 0.2.x un retour Ok pouvait contenir une itération inachevée ou une charge partielle.

## Décision

Le noyau renvoie Result<Solution, SolveError>. La construction de Solution vérifie les normes de convergence. Les erreurs décrivent les équations ou objets en cause.

## Conséquences

Les consommateurs peuvent exploiter les valeurs d’une solution vérifiée. Le diagnostic reste disponible en cas d’échec.
