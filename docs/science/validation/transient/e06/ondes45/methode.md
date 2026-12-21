# Lecture des oscillogrammes et modèle acoustique

## Deux fonds fermés

Le [schéma expérimental, fig. 2, et les figures 8 et 9](https://www.jstage.jst.go.jp/article/sicetr1965/12/2/12_2_215/_pdf/-char/en#page=5)
de M. Yoshioka et Y. Morikawa donnent le montage, les longueurs et les
tracés. Les § 3 et 4.5 indiquent la rupture d’une membrane en caoutchouc,
l’échelon négatif et les rapports de volumes terminaux nuls pour ces deux
essais. Les sondes aux extrémités sont assimilées à des fonds rigides.
La figure 9 montre P2 en haut et P3 en bas. Le temps par division est
5 ms. Chaque voie a sa propre barre de 100 mm de colonne d’eau.

Les [relevés manuels](fonds.py) sont des coordonnées en pixels du cadrage
ci-dessous, origine en haut à gauche. On vise le centre du trait épais.
Pour chaque voie on relève deux lignes verticales distantes de trois
divisions, les deux extrémités de la barre verticale, puis pour chaque
couple crête-creux les coordonnées du creux et l’ordonnée de la crête
précédente. La période moyenne vaut 15 ms multiplié par l’écart horizontal
du premier au dernier creux retenu, divisé par deux fois la largeur des
trois divisions. Chaque excursion vaut la hauteur crête-creux rapportée
à la barre de 100 mmCE. Un déplacement de ±5 pixels sur chaque extremum
et ±2 sur chaque repère donne les bornes par combinaison des extrêmes.
L’échelle verticale s’annule dans le rapport des excursions d’une même voie.
Ce test de lecture ne couvre ni les déformations du cliché, ni l’étalonnage,
ni les détails du capteur. Aucun signe de pression absolue ni temps de
départ ne sont déduits de ces courbes.

### Calcul du premier mode

Le modèle est dérivé ici de l’équation d’onde linéaire sans écoulement
moyen. Les trois tubes ont le même diamètre. On impose la pression après
ouverture à l’entrée, une vitesse nulle aux fonds, la continuité de la
pression et la conservation du débit au nœud. On néglige son volume.
Avec L = 0,15 m et θ = ωL/c, les longueurs en unités de L valent
1, m, 1 avec m = 1 puis 2. On normalise la pression propre à 1 au nœud.
Pour les abscisses x en unités de L, les formes sont

```text
tronc de l’entrée au nœud     φ(x) = sin(θx) / sin θ
bras du nœud au fond          φ(x) = cos(θ(d − x)) / cos(θd), d = m ou 1
```

La somme des dérivées sortantes au nœud est nulle. Il vient
cot θ = tan(mθ) + tan θ. La première racine a pour tangente 1/√2 sur I,
√(2 − √3) sur II. La période est 2πL/(cθ). On suppose c = 343 m/s.
Entre 330 et 355 m/s, elle va de 4,64 à 4,31 ms sur I, de 5,98 à
5,56 ms sur II. Ces célérités d’air sont des hypothèses de sensibilité.

Après un échelon de −P, l’écart initial à la nouvelle pression d’équilibre
vaut P dans les tubes, avec vitesse initiale nulle. Sa projection sur le
premier mode donne au fond une excursion de 2P φ(fond) ∫φ dx / ∫φ² dx.
Les intégrales portent sur les trois tubes. Les sections égales se simplifient.
Ce calcul omet les autres modes qui modifient les extrema, surtout au début.
Il ne reconstitue pas les fronts de la détente ni la loi d’ouverture.

### Variante thermovisqueuse exploratoire

Pour un tube circulaire de diamètre D avec couche limite mince, on reprend
le développement de [l’équation 2-58, p. 348](https://doc.comsol.com/6.3/doc/com.comsol.help.aco/AcousticsModuleUsersGuide.pdf#page=348).
En convention exp(iωt), le nombre d’onde vaut au premier ordre

```text
k ≈ (ω/c) [1 + (1 − i) ε]
ε = √(2ν/ω) [1 + (γ − 1)/√Pr] / D
```

L’impédance caractéristique étant identique sur les trois branches, la
condition de mode reste kL = θ. À l’ordre un, la pulsation complexe devient
ω₀ [1 − ε + iε] où ω₀ est la pulsation sans pertes et ε est évalué en ω₀.
La période corrigée vaut donc T₀(1 + ε). Le rapport des enveloppes à
deux périodes est estimé par exp(−4πε), en négligeant les termes du
second ordre dans l’exposant. L’épaisseur visqueuse √(2ν/ω₀) vaut environ
0,15 à 0,17 mm pour un rayon de 2,5 mm. Les hypothèses de paroi et de
propriétés de l’air ne sont pas des mesures de l’essai. Poser γ = 1 dans
cette seule correction retire la contribution thermique à célérité fixe.

## Jonctions à impulsion positive

Les [figures 3 et 4, p. 5](https://mdpi-res.com/d_attachment/applsci/applsci-07-00480/article_deploy/applsci-07-00480.pdf#page=5)
d’A. J. Torregrosa, A. Broatch, L. M. García-Cuevas et M. Hernández
(2017, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/))
sont la source des [coordonnées extraites et transformées](lectures.csv).
L’[annexe A, p. 19](https://mdpi-res.com/d_attachment/applsci/applsci-07-00480/article_deploy/applsci-07-00480.pdf#page=19)
précise que l’incidente est estimée par un essai séparé sans jonction.
Sa soustraction de la somme mesurée en amont peut produire un résidu au
front. Les capteurs aval sont à 0,15 m du raccord, puis à 15 m des bouts
ouverts. Le seul aller-retour sur ces 15 m prend environ 87 ms, bien
au-delà de la fenêtre de 10 ms retenue autour de l’arrivée.

[Le lecteur](extraire.py) utilise les images incorporées, avant toute
mise à l’échelle. Entre 70 et 110 ms on compte 579 pixels horizontaux.
Un intervalle vertical de 45 pixels vaut 0,02 bar soit 2 kPa.
La médiane des ordonnées des pixels colorés d’une colonne sert à lire
chaque courbe. Bleu, rouge, vert et violet désignent respectivement
l’incidente, la réfléchie et les deux transmises. Les pixels masqués
ne sont pas interpolés. La colonne vide est ignorée dans les médianes
et interrompt une série de franchissements. Une colonne ne correspond
pas nécessairement à un échantillon de l’instrument.

[Le calcul](comparer.py) prend les fronts au premier franchissement tenu
du [protocole](protocole.md). Sur Y2 et Y3, des franchissements isolés sur
la réfléchie apparaissent plus de 30 pixels avant ce front. L’algorithme
conserve le même traitement sur les cinq essais. À chaque seuil, les
bornes de sensibilité décalent indépendamment les fronts de ±1 colonne
et les médianes d’amplitude de ±1 pixel en hauteur. Elles ne couvrent pas
les effets d’une couleur qui en masque une autre.

La pression commune p au nœud idéal vérifie p = A + R = B = C.
Avec des impédances égales, la conservation de débit donne A − R = B + C.
D’où R/A = −1/3 et B/A = C/A = 2/3. Les médianes locales testent ces
rapports en supposant une propagation sans déformation. Le rapport des
médianes ne représente pas une fonction de transfert en fréquence.

Si le front atteint le nœud à t*, les temps incident et réfléchi au même
capteur situé à distance h valent t* − h/c et t* + h/c. Chaque temps
transmis vaut t* + 0,15/c. Éliminer h donne la prédiction de 0,437 ms
à 343 m/s, de 0,423 à 0,455 ms pour la sensibilité prévue. L’élimination
suppose des aller et retour symétriques et une horloge commune entre
essais. Ni la température du banc ni les décalages de synchronisation
ne sont déterminés par ce calcul.

## Contrôle sur les publications

Depuis le présent répertoire, avec curl, Poppler (lecture effectuée avec
24.02.0) et Python. Les PDF et le cadrage restent dans un dossier temporaire.
Les empreintes figent les versions utilisées. Le dernier fichier PNG sert
à relire manuellement les coordonnées de la figure 9.

```sh
set -eu
d=$(mktemp -d)
curl -fLsS 'https://mdpi-res.com/d_attachment/applsci/applsci-07-00480/article_deploy/applsci-07-00480.pdf' -o "$d/impulsions.pdf"
python3 -B extraire.py "$d/impulsions.pdf" > "$d/lectures.csv"
cmp lectures.csv "$d/lectures.csv"
curl -fLsS 'https://www.jstage.jst.go.jp/article/sicetr1965/12/2/12_2_215/_pdf/-char/en' -o "$d/fonds.pdf"
echo "4f631551971d3af568074dc954b056debe95e39e02311d16cce7817edaf17741  $d/fonds.pdf" | sha256sum -c -
pdftoppm -png -f 5 -l 5 -r 590 -x 360 -y 3040 -W 1640 -H 560 "$d/fonds.pdf" "$d/figure"
echo "$d/figure-5.png"
```
