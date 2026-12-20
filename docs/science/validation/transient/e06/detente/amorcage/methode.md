# R21 · Reprendre le calcul après une détente centrée

Au tout début de l’ouverture, une fraction de la première cellule
contient du gaz accéléré, le reste est encore au repos. Une moyenne
conservative exacte de ce volume peut déjà induire une sous-pression
si on la traite comme un état uniforme pour calculer le flux sonique.
Le [calcul indépendant en gaz parfait](ideal.md) isole cette erreur dès
le second étage du premier pas. On teste ici la reprise du calcul
lorsque l’éventail est mieux résolu. Le cas sans frottement possède une
solution par similitude jusqu’au premier contact avec le fond. Cela
permet d’évaluer la pression de sortie et les bilans pendant le démarrage.

## Projeter les trois quantités conservées

On reprend les [équations et conventions du tube](../paroi_reelle/README.md).
La sortie est en x = 0 et x augmente vers le fond. Dans cette section,
ξ = x/t est une vitesse en m/s. Le rayon réduit de la note en gaz
parfait vaut donc ξ/c₀. Pour t > 0, l’état dépend seulement de ξ.
En l’absence de source, l’équation d’Euler donne

```text
U = (ρ, ρv, E)          F = (ρv, ρv²+p, (E+p)v)
dF/dξ = ξ dU/dξ         d(ξ U − F)/dξ = U
G(x,t) = x U(x/t) − t F(x/t)
moyenne de U sur [a,b] = [G(b,t) − G(a,t)] / (b − a).
```

La tête est continue. La même formule couvre une cellule traversée
par la tête, même si sa dérivée y change. À partir de x = c₀t, on
utilise l’état de repos. À l’intérieur de l’éventail, on cherche
v + c = ξ sur l’isentrope initiale. Dans le repère du rayon, la vitesse
initiale vaut −ξ et la vitesse cherchée vaut −c. Cela permet de
réutiliser la [détente sonique](../paroi_reelle/tube.cpp) avec une
vitesse initiale décalée, puis de rajouter ξ à la vitesse avant de
former les quantités conservées et le flux dans le repère du tube.
La projection est exacte pour l’onde centrée à la précision de la table,
de l’intégration isentropique et des calculs en virgule flottante près.

Les contributions des faces internes s’annulent dans la somme des
intégrales. Avant contact avec le fond, l’évolution totale par unité de
section s’écrit donc t (F★ − F₀), où F★ est le flux sonique initial et
F₀ = (0, p₀, 0) le flux du gaz au repos. Le programme comptabilise cette
contribution dès l’ouverture puis cumule les flux numériques après le
relais. La pression de cellule est évaluée sur la moyenne conservative.
Elle peut différer de la moyenne des pressions ponctuelles.

## Localiser le relais et le minimum

Le [protocole](protocole.md) fixe le relais au premier pas entier k
tel que c₀ k Δt ≥ 32 Δx₁. Le maillage est non uniforme. La distance
parcourue par la tête vaut environ 32 fois la largeur initiale de la
première cellule. Le nombre de cellules concernées peut être inférieur
à 32. Cette convention numérique ne dépend d’aucune mesure. À nombre
de traversées fixé, la durée de l’amorce tend vers zéro avec Δx₁,
mais la résolution de l’éventail au relais reste comparable. Une erreur
résiduelle sur le minimum peut donc persister au raffinement.

Le [complément C++](eventail.hpp) expose les pressions aux deux étages
du pas i. Avant le pas k, les deux valeurs sont la pression analytique
de sortie évaluée avec la table. À partir de i = k, le premier étage
utilise l’état au temps i Δt après le demi-pas éventuel de freinage.
Le second utilise le prédicteur à (i + 1) Δt. Aucun minimum n’est
écrêté. La pression de sortie réévaluée sur le dernier état accepté
est enregistrée séparément. Les profils demandés sont ceux du premier
état accepté à partir de chaque échéance. Un passage pendant l’amorce
ne fournit aucun contrôle indépendant du schéma après reprise.

Le cas historique utilise k = 0. Une amorce de durée positive avec
frottement est refusée car l’onde centrée ne résout plus les équations
avec source. Le refus E06 reste en vigueur. Cette extension du banc
ne modifie ni le moteur de réseau ni les archives de R21.

## Contrôles techniques

Le [pilote Python](amorce.py) vérifie l’empreinte de tube.cpp et ajoute
deux modes dans une copie temporaire à la compilation. Les
[tests](test_amorce.py) comparent à durée courte la trajectoire des
sondes, les bilans et le minimum aux sorties du mode historique pour
les trois lois, avec et sans frottement. Ils vérifient aussi la
conservation de la projection, les profils au départ et à la fin,
l’instant de reprise et les refus.

Depuis ce dossier, avec le même [environnement de calcul](../paroi_reelle/README.md#rejeu),
lancer `python3 -B -m unittest -v test_amorce.py test_initial.py`.
