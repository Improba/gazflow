# D8. Conserver les options de chaque calcul

## Contexte

Un paramètre global peut changer le résultat de requêtes simultanées.

## Décision

Les options du modèle et du solveur accompagnent la requête et sont recopiées dans le ModelStamp.

## Conséquences

Le résultat indique les options effectives, les références de volume et les empreintes des données.
