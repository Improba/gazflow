# R21 · Vitesse de détente dans deux autres gaz

**La forme de l’onde idéale est compatible avec la précision de lecture
retenue sur ces trois séries.** Cette conclusion change sur un point si
l’origine des pressions change. Les données permettent de comparer une forme,
sans identifier une température initiale ni valider une chronologie de rupture.

![Pression en fonction de la vitesse réduite pour le méthane à deux distances et pour l’argon](formes.svg)

## D’où viennent les points ?

Le [mémoire de C. H. Tiley, City University, 1989](https://openaccess.city.ac.uk/id/eprint/17971/1/277174.pdf#page=151)
reprend les essais de Groves, Bishnoi et Wallbridge (1978) sur un tube de
30,48 m et 60,3 mm de diamètre. Les figures 7.1 et 7.2, pages imprimées
149 et 150, séparent les mesures par des symboles et les simulations par
des traits continus. On a lu les centres des triangles distincts du méthane
et des croix de l’argon. On écarte les symboles superposés ou difficiles à
attribuer, notamment les triangles d’argon. Aucun point des courbes
théoriques de Tiley n’entre dans les mesures. Les distances viennent de
la section 7.2. Les points d’une même détente sont corrélés.

Les deux sommets communs servent d’échelle et sont exclus du score. Les
valeurs lues sont proches de 7,74 MPa et 391 m/s, puis 8,01 MPa et 329 m/s.
Ces repères graphiques ne sont pas deux mesures indépendantes des conditions
initiales. La vitesse w est celle d’un niveau de pression, distincte de
la vitesse du gaz.

## Essai de forme

La [détente centrée de gaz parfait](../README.md) fournit le rapport

    k = 2 / (γ − 1)
    p / p₀ = ((k + w / w₀) / (k + 1)) ^ (k + 2)

On fixe γ à 1,30 pour le méthane et 5/3 pour l’argon. Le produit γRT est
imposé par w₀². La valeur de 300 K dans le script sert seulement à factoriser
ce produit. La vérification évalue aussi la classe analytique `Fan` pour
chaque distance x à t = x/w, sur son premier trajet. Ce temps est construit
à partir du graphe, donc aucune arrivée d’onde n’est prédite à l’aveugle.
Le modèle homogène ignore les impuretés, la friction, l’échange de chaleur,
l’ouverture progressive et la variation des propriétés réelles.

Les erreurs sont données en points de pourcentage de la pression initiale,
calcul moins lecture. L’hypothèse principale conserve le zéro de l’axe.

| Gaz et distance | Points | Biais | Moyenne absolue | Maximum absolu |
|---|---:|---:|---:|---:|
| Méthane à 1,83 m | 22 | +0,45 | 0,84 | 2,51 |
| Méthane à 2,13 m | 19 | −2,32 | 2,33 | 4,14 |
| Argon à 0,914 m | 12 | −1,06 | 1,61 | 3,44 |

Le biais global du méthane masque un écart entre les deux distances. La
discussion des erreurs dans le [chapitre 8](https://openaccess.city.ac.uk/id/eprint/17971/1/277174.pdf#page=196)
estime la première transcription à ±0,01 sur le rapport des pressions et
±5 m/s. On ajoute une hypothèse de ±5 pixels pour la seconde lecture,
aux points et aux sommets, et on combine les extrêmes indépendamment.
Aucune des 53 paires de plages ne se sépare. Ajouter 0,101325 MPa à toutes
les pressions pour tester une origine manométrique en sépare une à 2,13 m.
Cette sensibilité ne représente ni l’étalonnage des capteurs ni une borne
de confiance. Elle ne permet pas de choisir une convention sur la figure.

## Relecture

Le PDF externe a pour SHA-256
`4416cc827bb5a89ecdb39905d4c0ed24768a5151aedabefb535bf5355269522d`.
Avec Poppler, la commande suivante donne les zones dont les centres des
marqueurs sont transcrits dans [formes.py](formes.py), origine en haut à
gauche. Les zéros et les facteurs d’échelle proviennent des pages entières
à la même résolution. Exécuter depuis ce répertoire avec Python 3.10 ou plus.

```sh
pdftoppm -f 152 -l 153 -png -scale-to 2500 -x 400 -y 680 -W 920 -H 700 "$PDF" /tmp/groves
python3 -B formes.py
python3 -B -m unittest test_formes
```

La comparaison est exploratoire et extérieure au moteur de réseau.
Le [désaccord sur azote à distance](../paroi_reelle/README.md) et le
[refus des accidents](../../README.md) restent en vigueur.
