# R05, à quel instant faut-il réduire la pointe ?

[Suite du contrôle après réduction du soutirage](../regulation47/README.md) · Deuxième ordre, inversions et service sur 16 s.

**Dans l’essai B, la cuve atteint son minimum entre 4,308989 et
4,309231 s si la pointe est maintenue.** À 4,3125 s, dernier instant
servi sur les trois grilles du [banc historique](../regulation42/README.md),
le contact a déjà eu lieu dans le modèle continu. Le repli prévu à 4 s
laisse entre 308,989 et 309,231 ms avant ce contact.

Le calcul encadre le premier passage à 11 238 kg dans la cuve.
La commande lit la pression sans retard et le soutirage peut être
ramené instantanément à 3 kg/s. Les résultats s’appliquent aux
équations et paramètres de ce cas synthétique.

| Essai | Contact si maintien (s) | Décision de repli (s) | Stock au-dessus du minimum à la décision (kg) |
|---|---:|---:|---:|
| A, 7 kg/s | 5,410897 à 5,411279 | 5 | 0,472617 à 0,472806 |
| B, 7,5 kg/s | 4,308989 à 4,309231 | 4 | 0,515649 à 0,515810 |

Après le repli, le stock remonte au moins jusqu’à la première influence
possible de la vanne. L’onde met quatre secondes à rejoindre la cuve.
Le premier ordre intervient entre 1,497306 et 1,497411 s pour A et
entre 1,300289 et 1,300376 s pour B. Même transmis sans retard, cet ordre
ne peut empêcher le contact si la pointe se poursuit.

## Erreur de grille

Chaque retard est mesuré depuis le contact continu. La dernière colonne
indique le dernier instant de cette horloge strictement antérieur au contact
pour la trajectoire continue. Elle ne tient compte d’aucun délai de réaction.

| Essai | Mailles | Retard du contact B07 (ms) | Retard du dernier instant servi (ms) | Dernier instant avant contact (s) |
|---|---:|---:|---:|---:|
| A | 64 | 143,512 à 143,895 | 88,721 à 89,103 | 5,375 |
| A | 128 | 59,470 à 59,853 | 57,471 à 57,853 | 5,40625 |
| A | 256 | 25,074 à 25,457 | 10,596 à 10,978 | 5,40625 |
| B | 64 | 30,201 à 30,443 | 3,269 à 3,511 | 4,25 |
| B | 128 | 14,954 à 15,196 | 3,269 à 3,511 | 4,28125 |
| B | 256 | 7,430 à 7,672 | 3,269 à 3,511 | 4,296875 |

La référence historique par caractéristiques est également tardive.
Pour B, son retard est compris entre 2,038 et 2,280 ms à 1 024
cellules, puis entre 0,957 et 1,199 ms à 2 048 cellules. La réduction de l’erreur
entre grilles ne suffisait pas à elle seule pour encadrer le contact.

## Retour de l’onde et seconde ouverture

Les perturbations hydrauliques dues au repli à la cuve peuvent revenir
après réflexion à la vanne au plus tôt à 13 s pour A et à 12 s pour B.
Elles peuvent donc affecter les seize secondes du banc. En revanche,
avec les seconds ordres d’ouverture historiques à 2 048 cellules,
les premières arrivées possibles de ces nouvelles ouvertures à la cuve
sont à **17,849608 s pour A et 19,386718 s pour B** au plus tôt,
arrondi des dates inclus. Ces deux bornes supposent les ordres publiés.
Le calcul ne borne pas la date de la seconde commande en temps continu.

Le verdict historique reste inchangé. Les deux maintiens sont refusés.
Les reprises livrent 68 et 66 kg en seize secondes sur les grilles testées.
L’encadrement du premier contact ne garantit pas la totalité de ces
livraisons en temps continu, ni une durée de service sur un site réel.

## Reproduction

Le [protocole](criteres.md) a été fixé avant le calcul. Son SHA-256 vaut
`237aafad210d36fa2b777042af327bfa42881a0de6c916514df8972e7a974a86`.
La [démonstration](preuve.md) détaille les hypothèses, les majorations
des dérivées et le calcul par intervalles. La nouvelle référence utilise
les caractéristiques avec une autre discrétisation et sans appel au noyau.
La largeur de l’encadrement du contact passe de 1,530 à 0,382 ms pour A
et de 0,967 à 0,242 ms pour B entre 20 et 40 subdivisions par seconde.

Le contrôle de la constante de Darcy a détecté une erreur dans la première
majoration des restes. Les intervalles publiés ici emploient K ≤ 10,8
et K/2 ≤ 5,4, avec les deux grilles prévues et les critères initiaux.

Depuis la racine du dépôt, avec Python 3.11 ou plus récent et sa
bibliothèque standard, exécuter les commandes suivantes.

```sh
d=docs/science/validation/transient/regulation46
python3 -B "$d/contact.py" | cmp - "$d/resultats.json"
python3 -B -m unittest discover -s "$d" -v
```

Les [tests](test_contact.py) relisent les [résultats](resultats.json),
vérifient les arrondis et les majorants et comparent les deux grilles
à la solution exponentielle sans frottement. Les champs en `_us` et
`_mg` sont des bornes entières en microsecondes et en milligrammes.
Les tableaux de retards suivent les maillages croissants.
