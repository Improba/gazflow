# Cuve · Vérifier le temps de passage d’une pression cible

Le calcul des pressions sur les deux décharges d’air est déjà connu.
On garde les [mêmes relevés, géométries et hypothèses](../protocole.md).
Cette nouvelle lecture explore la date du premier passage sans estimer
de coefficient de débit ni changer l’horloge. Les données ont déjà servi
au modèle et le résultat de la commande sur [l’exemple](air.json) est connu.

## Comparaison mathématique avant confrontation aux mesures

Faire tourner la vraie commande `gazflow-back vessel -` sur des gaz parfaits
à γ = 1,1, 1,4 et 5/3. Pour chaque gaz, partir d’un rapport b/p₀ de 0,1
puis de 0,7 et viser successivement 20 %, 50 % et 90 % de la chute totale.
Durée de 10 unités V/(A a₀). Comparer les 36 dates réduites à l’intégrale
de dm/q jusqu’à la pression cible par Simpson composé à 4 096 panneaux,
en séparant le passage sonique. Doubler le nombre de panneaux. Exiger une
variation de moins de 10⁻⁹ et un écart au moteur inférieur à 10⁻⁷ en temps
réduit. Contrôler aussi les 121 dates de chaque série, l’identité pV = mRT,
la chaleur nécessaire au maintien de T et la monotonie. Ne rien publier en
cas d’échec numérique. Examiner séparément les refus de format et de domaine.

## Lecture graphique

Dans chacun des deux panneaux de la figure 4 de Dutton et Coverdill,
retenir les cibles p/p₀ = 0,80, 0,60, 0,40, 0,25 et 0,15, sur 6 unités
de temps réduit. Pour une pression monotone décroissante, chaque point dont
le rectangle entier est au-dessus de la cible donne une borne de temps
inférieure par son bord gauche. Un point entièrement en dessous donne une
borne supérieure par son bord droit. Retenir la plus grande borne inférieure
et la plus petite supérieure en gardant la marge de lecture de la première
campagne (±0,162 et ±0,0115). Signaler toute plage vide ou non bornée des
deux côtés. Comparer les deux temps calculés à chaque plage finie. Ne pas
interpoler entre les observations. Ces plages ne constituent pas des
intervalles de confiance simultanés et les cibles sur la même courbe sont
corrélées. Aucun de ces essais ne porte sur un réseau de conduites.
