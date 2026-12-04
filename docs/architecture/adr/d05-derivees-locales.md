# D5. Différencier les lois des éléments

## Contexte

Une jacobienne écrite séparément de la loi peut omettre la dérivée d’un terme actif.

## Décision

Chaque élément fonctionne sur un scalaire générique. Les duaux de premier et second ordre propagent les dérivées locales.

## Conséquences

L1 vérifie des gradients et hessiens analytiques, puis L4 et L5 ajoutent les tests de leurs lois.
