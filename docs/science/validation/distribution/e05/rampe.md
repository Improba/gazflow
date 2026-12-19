# R20 · Variation du débit d’entrée

Le témoin reprend l’arbre E05, avec les deux sorties à 103 325 Pa
absolus, le gaz parfait à 300 K et la loi de Darcy de facteur 0,02.
On impose au tronc 16, 24 puis 12 et enfin 16 g/s. Chacun des trois
changements dure 20 s en rampe linéaire et précède un palier de 100 s.
Chaque conduite de 100 m est divisée en quatre cellules. Le pas TR-BDF2
est de 2 s. On inverse ensuite la description de la branche droite.

Exiger à chaque pas l’égalité des deux branches après réorientation
(0,02 Pa et 10⁻⁸ kg/s), les pressions absolues des sorties et le bilan
de masse (10⁻⁸ kg par pas et 10⁻⁷ kg en cumul). Reconstituer le stock
par les pressions et la loi des gaz parfaits, puis comparer sa variation
au flux net intégré du solveur. Sur les trois fins de palier, vérifier
le partage égal du débit imposé et les pressions analytiques de la jonction
et de la source, aux mêmes tolérances que pour le témoin stationnaire.
Ne pas imposer le partage instantané du débit d’entrée pendant la rampe,
car la quantité de gaz dans les conduites varie.
