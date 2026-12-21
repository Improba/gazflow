# R03 et R05, protocole arrêté avant les essais du moteur

Le 21 décembre 2026, scénario synthétique distinct du [cas sans régulateur](../r05/pipe/README.md).
Le débit et les pressions sont en kg/s et Pa absolus. Gaz parfait à
320 K, R = 500 J/(kg K), c = 400 m/s. La source à 6 MPa alimente
un régulateur à 4,5 MPa limité à 5 kg/s, puis une conduite horizontale
de 1 600 m et 0,25 m² débouchant dans une cuve de 400 m³.
Convection et frottement nuls. La cuve contient 11 250 kg, son domaine
est de 11 238 à 12 000 kg, ses deux ports admettent 10 kg/s chacun.
Équilibre initial à 3 kg/s, 4,5 MPa après détente. À zéro le soutirage
de la cuve passe à 7 kg/s. Deux décisions partent de l'état atteint à 5 s.

- Maintenir 7 kg/s jusqu'à 6 s. Refuser dès le premier pas incompatible
  avec un service complet, sans prolonger un débit non livré.
- Revenir à 3 kg/s dès 5 s. Servir 68 kg sur 16 s, sans contact ni
  changement d'état instantané. Le régulateur doit néanmoins passer
  en butée après la réduction puis reprendre la régulation en pression.

## Référence physique linéaire

Posons x = masse de cuve − 11 250 kg. La variation de pression de la
cuve vaut 400 x. Les ondes a et b ont pour somme la variation de débit
et pour différence la variation de pression divisée par 1 600.
Au débouché, b = a − x/4 et x' = 2a − x/4 − (soutirage − 3).
Au régulateur, pour une onde incidente b retardée de 4 s, la pression
impose une onde réfléchie b et la butée impose 2 − b. Retenir le plus
petit des deux puis retarder encore de 4 s pour obtenir a. L'historique
avant zéro est nul. Avant 8 s, à pleine demande, x = −16(1 − exp(−t/4)).
Le premier contact théorique a donc lieu à 4 ln 4 = 5,545177 s. Le
régulateur bascule à 4 + 4 ln(4/3) = 5,150728 s pour les deux décisions.
Après réduction, à 8 s la première réflexion atteint la cuve. La seconde
bascule amont est prévue à 13,74992 s, le stock final à 11 249,3181 kg
(intégration trapézoïdale de l'équation retardée à 1/65 536 s, sans le moteur).

## Décision de recette

Euler implicite sur 64, 128 et 256 cellules, pas respectifs 1/16, 1/32
et 1/64 s. Sur chaque grille, contrôler les deux décisions, chaque pas
accepté, le nombre et l'ordre des bascules, y compris après réflexion.
Comparer le premier instant échantillonné dans le nouveau mode à la date
théorique à 0,25 s près, puis 0,15 et 0,10 s. Le premier pas de service
impossible doit encadrer le contact du calcul discret et finir à moins de
deux pas du contact théorique. Exiger une largeur de crochet d'un pas.
Pour la reprise, exiger un écart maximal de masse de cuve sur tous les
échantillons de 1,2 puis 0,8 et 0,5 kg face aux caractéristiques
(480, 320, 200 Pa), strictement décroissant. Vérifier la référence
numérique avec les deux dates annoncées à 0,0001 s près, la masse finale
à 0,0001 kg près et le premier retour par la solution avant 8 s.

À tout pas accepté, écart de raccordement des ports au plus 10⁻⁹ kg/s,
écart de pression au plus 0,001 Pa à la cuve et sur la branche régulée,
écart de débit en butée au plus 10⁻⁸ kg/s. Aucun manque de service ni
apport rejeté au-delà de 10⁻⁹ kg. Défaut du bilan de conduite au plus
10⁻⁸ kg par pas et 10⁻⁷ kg en cumul. Défaut global au plus 10⁻⁶ kg
par pas et en cumul, en comptant l'apport mesuré en amont et le
soutirage demandé. Toute sortie du domaine ou bascule supplémentaire
invalide l'essai. Garder les grilles et les refus initiaux.
