# R21 · Retours d’onde mesurés sur des conduites d’air ramifiées

**Après deux périodes, les oscillations aux fonds ne gardent que 51 à
56 % de leur amplitude.** Le premier mode acoustique sans pertes conserve
100 %. Une variante thermovisqueuse examinée après ce constat donne 54 à
58 %. Sur un autre banc, le modèle de jonction à pression commune retrouve
le signe des cinq réflexions, mais sous-estime systématiquement leur amplitude.

Ces comparaisons portent sur **deux témoins analytiques autonomes**.
Le [calcul séparé avec le moteur GazFlow](moteur/README.md) reprend les
deux réseaux à fonds fermés, avec une célérité isotherme imposée. Sur
la grille la plus fine, le rapport des excursions atteint 77 à 113 %
sans frottement et 69 à 101 % avec le frottement de Darcy. Les deux
calculs sous-estiment la décroissance mesurée.

Les expériences ont trois conduites de même diamètre. Le
[séparateur numérique de rupture40](../rupture40/methode.md) partage une
section en deux demi-sections. Même en acoustique, le passage idéal vers
deux demi-sections donnerait une réflexion nulle à cette jonction avant le
retour des fonds. Aucune des expériences ne reproduit sa géométrie, ses
deux lèvres ni sa décharge sonique. Le [refus E06](../README.md) reste en vigueur.

[Protocole et ajouts exploratoires](protocole.md) · [Calcul et lecture des figures](methode.md)

## Après plusieurs retours des fonds

[Yoshioka et Morikawa, 1976, fig. 8 et 9, p. 219](https://doi.org/10.9746/sicetr1965.12.215)
ont provoqué une détente d’air en rompant une membrane. Les deux sorties
aboutissent à des capteurs sans volume ajouté. Le tronc et le bras 3
mesurent 15 cm. Le bras 2 passe de 15 à 30 cm entre les réseaux I et II.
Les diamètres intérieurs valent 5 mm. Les mesures sont des lectures
d’oscillogrammes, les quatre voies correspondent à deux configurations.

| Réseau et fond | Période lue en ms, plage de lecture | Mode sans pertes en ms | Trois excursions lues en mmCE | Dernière / première, plage de lecture |
| --- | ---: | ---: | ---: | ---: |
| I, P2 | 4,77 [4,44 à 5,10] | 4,46 | 114, 88, 63 | 0,55 [0,44 à 0,68] |
| I, P3 | 4,77 [4,44 à 5,10] | 4,46 | 118, 87, 66 | 0,56 [0,45 à 0,69] |
| II, P2 | 6,13 [5,80 à 6,48] | 5,75 | 175, 131, 91 | 0,52 [0,45 à 0,59] |
| II, P3 | 5,88 [5,54 à 6,22] | 5,75 | 115, 95, 59 | 0,51 [0,41 à 0,62] |

À 343 m/s, le calcul retrouve l’allongement de période quand on double
le bras 2. Les deux lectures du réseau II diffèrent de 0,26 ms, mais leurs
plages se recouvrent. On ne peut pas conclure à deux fréquences propres
différentes à partir de ces creux. Les oscillations ne sont pas sinusoïdales.

Pour un échelon supposé de −100 mm de colonne d’eau (mmCE), le mode
sans pertes donne une excursion constante de 230 mmCE sur I et de
263 et 171 mmCE sur II. Ce sont des estimations conditionnelles. Les
auteurs indiquent cet échelon comme valeur habituelle, sans le préciser
pour chaque trace de la figure 9. **La décroissance relative** est donc
plus informative que la comparaison absolue.

| Sensibilité du premier mode | Période I / II en ms | Fraction conservée à deux périodes I / II |
| --- | ---: | ---: |
| Sans pertes | 4,46 / 5,75 | 1,00 / 1,00 |
| Couche limite visqueuse seule | 4,59 / 5,94 | 0,69 / 0,66 |
| Couches limites visqueuse et thermique | 4,66 / 6,03 | 0,58 / 0,54 |

La dernière ligne se rapproche des lectures centrales. La correction
porte sur l’atténuation et la dispersion d’une oscillation de faible
amplitude. Elle ne permet pas de séparer expérimentalement la thermique,
le frottement, l’ouverture et le contenu des modes supérieurs.

## Première réflexion au té et au Y

[Torregrosa et al., 2017, fig. 1, 3, 4 et A1](https://doi.org/10.3390/app7050480)
envoient une impulsion d’air dans un té et un Y à 35°, de diamètre
intérieur 51 mm sur chaque voie. Le chiffre après T ou Y identifie la
voie excitée. Les sorties a et b sont les deux autres voies par numéro
croissant. Les temps portent sur le premier front, avant les retours des
bouts ouverts. Les pressions sont des variations, médianes de 1 à 3 ms
après le front de chaque onde.

| Essai | Incidente en kPa | Réfléchie en kPa | Réfléchie / incidente | Transmises a, b / incidente | Délais différentiels a, b en ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| T1 | 8,91 | −3,27 | −0,367 | 0,651, 0,616 | 1,11*, 0,41 |
| T3 | 7,91 | −2,93 | −0,371 | 0,685, 0,632 | 0,59, 0,52 |
| Y1 | 8,31 | −3,07 | −0,369 | 0,670, 0,620 | 0,97, 1,04 |
| Y2 | 8,71 | −3,09 | −0,355 | 0,702, 0,599 | 0,66, 1,00 |
| Y3 | 8,11 | −2,84 | −0,351 | 0,712, 0,616 | 0,79, 1,00 |
| Nœud acoustique | imposée | −⅓ de l’incidente | −0,333 | 0,667, 0,667 | 0,44, 0,44 |

Le modèle donne des retours trop faibles de 0,14 à 0,30 kPa en valeur
absolue. Sur les cinq essais, la plage combinée des rapports réfléchis
s’étend de −0,380 à −0,343 en variant le seuil et la lecture d’un pixel.
Les fenêtres d’amplitude contiennent de 26 à 29 colonnes lisibles sur 29.
Cette sensibilité ignore les biais de séparation des ondes et de
superposition des tracés.

Le délai différentiel retranche du temps transmis la moyenne des temps
incident et réfléchi. Il devrait représenter les 15 cm aval dans le
modèle ponctuel. Les six délais du Y sont plus longs, même en variant le
seuil, la lecture et la célérité comme prévu au protocole. La position
exacte du centre acoustique et les corrections de longueur manquent pour
isoler un biais de propagation.

\* Sur T1 vers le port 2, le tracé vert disparaît sous le violet.
Le premier franchissement isolé donnerait 0,62 ms au lieu de 1,11 ms
pour trois colonnes consécutives. Ce délai est inexploitable physiquement.

## Reproduire

Depuis ce dossier, Python 3.10 ou plus récent, bibliothèque standard.
Les lectures archivées suffisent pour recalculer les résultats.

```sh
python3 -B fonds.py
python3 -B comparer.py
python3 -B -m unittest -v test_ondes.py
```

[Contrôle sur les deux publications originales](methode.md#contrôle-sur-les-publications)
avec Poppler. Les plages indiquées sont des sensibilités de lecture,
sans portée statistique. Aucune série brute synchronisée ni ouverture
mesurée n’entre dans les calculs. Aucun seuil de qualification n’est fixé.
