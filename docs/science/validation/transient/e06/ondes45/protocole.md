# Protocole de lecture de la réflexion sur jonction

Étude exploratoire définie après inspection visuelle des figures 3 et 4
de [Torregrosa et al.](https://doi.org/10.3390/app7050480), avant calcul.
La dissymétrie et le signe des retours sont déjà visibles. Pas de calage
ni de seuil d’acceptation physique.

- Conserver les cinq panneaux expérimentaux, les quatre signaux par panneau.
  Extraire du graphique, sur chaque colonne entre 76 et 86 ms, la médiane
  verticale des pixels de chaque couleur. Laisser vides les colonnes masquées.
- Sur chaque trace, repérer le premier franchissement en valeur absolue de
  la moitié du niveau médian entre 82 et 84 ms, tenu trois colonnes.
  Examiner aussi 30 et 70 %. Comparer le temps de chaque transmission à la
  moyenne des temps incident et réfléchi, augmentée de 0,15 m / c.
  Prendre c = 343 m/s, sensibilité à 330 et 355 m/s.
- Comparer les médianes de pression entre 1 et 3 ms après chaque front,
  rapportées à celle de l’incidente, aux coefficients acoustiques du nœud
  compact à trois conduites identiques, −1/3 en réflexion, +2/3 en transmission.
  Vérifier la sensibilité à un décalage d’un pixel et au choix du seuil.
  Publier aussi la pression en kPa et la couverture de lecture.
- Garder distincts la lecture du trait et les biais de l’expérience, notamment
  la soustraction d’une incidente acquise séparément. La confrontation porte
  sur la première réflexion à la jonction, avant tout retour des bouts ouverts.

## Complément sur fonds fermés

Avant le calcul des modes et après examen visuel de la
[figure 9 de Yoshioka et Morikawa](https://doi.org/10.9746/sicetr1965.12.215),
retenir les deux réseaux et les deux voies. Lire manuellement les trois
derniers creux visibles par trace et la crête qui précède chacun d’eux.
Les lire dans le cadrage décrit dans le [compte rendu](README.md).
La première oscillation est peu lisible. L’origine des temps et celle des
pressions sont exclues. Aucune reprise d’un essai pour régler l’autre.

Comparer l’intervalle moyen entre les creux à la période fondamentale
acoustique pour des fonds rigides, une entrée à pression imposée et un
nœud compact sans pertes. Garder les mêmes célérités que sur les jonctions.
Comparer les trois excursions crête-creux à celle de ce mode seul, excité
par l’échelon nominal de −100 mm de colonne d’eau. Le rapport dernière /
première excursion s’affranchit de la valeur effective de l’échelon.
Présenter une sensibilité à ±5 pixels sur les extrema, ±2 sur les repères
de grille et les échelles. Les hautes fréquences, l’amortissement et la
précision instrumentale limitent l’interprétation du mode unique.

## Sensibilité ajoutée après lecture des écarts

L’amortissement observé et le retard du mode sans pertes motivent un
complément exploratoire. Reprendre le premier mode avec la correction
thermovisqueuse au premier ordre de l’[équation 2-58](https://doc.comsol.com/6.3/doc/com.comsol.help.aco/AcousticsModuleUsersGuide.pdf#page=348).
Air supposé à c = 343 m/s, γ = 1,4, ν = 15 mm²/s, Pr = 0,71. Calculer le
rapport d’amplitudes à deux périodes et la période corrigée. Isoler
l’effet du terme thermique par retrait, à viscosité inchangée. Aucun
paramètre issu d’une inversion des oscillogrammes.

Sur les jonctions, le retour T1 vers le port 2 présente un masquage
du front vert par le violet. Conserver le résultat numérique du
franchissement tenu et indiquer en complément le premier franchissement
isolé. Ne pas interpréter le décalage entre les deux comme un temps de vol.
