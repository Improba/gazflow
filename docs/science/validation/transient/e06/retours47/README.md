# R21 · Retours d’onde sur cinq réseaux d’air

**Sur le réseau de détente asymétrique, trois intervalles entre creux sur
quatre sortent des plages lues.** Deux calculs indépendants situent les
creux aux mêmes instants. La période moyenne masque une partie du désaccord.

Sur un autre banc, la différence de pression entre deux croix permet de
suivre le retour du bras court dans les quatre tubes. Avec la correction
thermovisqueuse et le diamètre supposé de 10 mm, **ce retour arrive trop
tard et trop faible au capteur du bras court**. L’écart aux pointillés
tardifs diminue pourtant sur les onze voies du té et des deux croix.

[Protocole et correction du cadrage](protocole.md) · [Calcul](trajets.py) ·
[Tests](test_retours.py) · [Rejeu](#rejouer)

Ce banc acoustique autonome ne modifie aucune loi de GazFlow. Les essais
d’air à faible surpression ne reproduisent ni une décharge sonique ni
deux lèvres de rupture. Le [refus R21](../README.md) reste en vigueur.

[Exercice corrigé](exercice.md) · Décider à partir des capteurs disponibles avant et après le premier écho.

## Détente par membrane, deux fonds fermés

[Yoshioka et Morikawa, 1976, § 4.5, figures 8 et 9, p. 219](https://www.jstage.jst.go.jp/article/sicetr1965/12/2/12_2_215/_pdf#page=5)
publient deux oscillogrammes avec 5 ms par division. Les trois tubes
mesurent 15 cm sur I. Sur II, le bras 2 seul double de longueur.
Nous avons revérifié les figures sur l’original et repris les
[coordonnées et marges](../ondes45/methode.md) et les
[cycles de comparaison](../ondes46/README.md). À l’entrée du tronc,
l’échelon nominal de −980,665 Pa produit deux séries de détentes et
compressions aux fonds P2 et P3. Diamètre de 5 mm et célérité de 343 m/s.

Les valeurs suivantes donnent **chaque intervalle successif en ms**,
avec la plage de sensibilité de lecture entre crochets. Pour deux creux
distants de x pixels sur une grille de largeur w pour trois divisions,
l’intervalle vaut 15 x/w. Les bornes déplacent x de ±10 et w de ∓4 pixels.

| Réseau et fond | Premier intervalle lu | Calcul | Deuxième intervalle lu | Calcul |
| --- | ---: | ---: | ---: | ---: |
| I P2 | 4,74 [4,16 à 5,33] | 5,26 | 4,79 [4,21 à 5,39] | 4,44 |
| I P3 | 4,69 [4,11 à 5,28] | 5,26 | 4,84 [4,26 à 5,44] | 4,44 |
| II P2 | 6,19 [5,59 à 6,79] | 6,16 | 6,08 [5,49 à 6,69] | **5,40** |
| II P3 | 5,93 [5,34 à 6,53] | **5,29** | 5,82 [5,24 à 6,43] | **6,64** |

À II P3, la moyenne calculée de 5,97 ms est dans sa plage de lecture,
alors que les deux intervalles s’en écartent de signes opposés. Le
dernier creux tombe en bord de fenêtre. Après ce constat, élargir chaque
fenêtre de recherche d’un demi-cycle à un cycle entier autour du même
instant théorique déplace ce seul creux de 21,570 à 21,969 ms. Le dernier
intervalle atteint alors **7,04 ms**, encore plus long. Des minima
secondaires peuvent compliquer l’identification des cycles.

Si le quadrillage est synchrone pour les deux voies, on peut aussi lire
le temps du creux de P3 moins celui de P2. On prend comme origine la
même verticale de référence, en tenant compte de son inclinaison via les
abscisses de chaque voie. Sur I les trois plages incluent le décalage
nul calculé. Sur II, les décalages calculés sont +0,43, −0,44 et +0,80 ms.
Seul le deuxième sort de sa plage, de −0,36 à +1,08 ms. Le troisième
passerait à +1,20 ms en fenêtre élargie, au-dessus de la borne +0,83 ms.
Ces écarts dépendent du choix des creux et de l’hypothèse de synchronisme.
Ils ne permettent pas de dater l’ouverture.

Le [contre-calcul](detente.py) utilise les échelons amortis ci-dessous.
L’[inversion de Laplace de ondes46](../ondes46/lignes.py) résout la
diffusion radiale complète. Sur les 6 270 instants de pas 3,90625 µs,
leurs écarts moyens absolus sont de 9,69 Pa sur I, 12,32 et 8,53 Pa
sur II P2 et II P3. Les douze creux coïncident à l’échantillon près,
y compris en fenêtres élargies. Diviser le pas par deux dans le calcul
par trajets déplace ces derniers de moins d’un pas initial. Les rapports
dernière/première excursion sont de 59,0 %, 50,3 % et 52,7 %, contre
57,6 %, 48,7 % et 51,1 % pour la diffusion complète. Ces comparaisons
numériques partagent les mêmes hypothèses d’entrée et de paroi.

## Compression puis détentes réfléchies, un té et deux croix

[William-Louis, Ould-El-Hadrami et Tournier, 1998, § 4 et figures 5 à 7, p. 52 à 55](https://citeseerx.ist.psu.edu/document?doi=a42724f8f29fc02aa0b98d2c4d2379203ce62dd8&repid=rep1&type=pdf#page=4)
précisent un écart initial de 15 kPa et une acquisition à 100 kHz.
Les schémas, longueurs, positions, types de bouts et légendes ont été
vérifiés sur le PDF. Les hypothèses de calcul de [te46](../te46/README.md)
reprennent les états de [Daude et al., § 3.9, tableaux 9 et 10](https://www.researchgate.net/publication/333853274_A_Finite-Volume_method_for_compressible_non-equilibrium_two-phase_flows_in_networks_of_elastic_pipelines_using_the_Baer-Nunziato_model).
La célérité commune vaut 337,37 m/s. Le diamètre de 10 mm vient de la
reprise numérique. Nous n’avons pas établi sa valeur expérimentale.

### Écho du bras court

La différence **croix fermée moins croix ouverte** élimine dans les
calculs le signal commun issu de la chambre. Les autres bouts n’ont pas
encore eu le temps d’agir. Au tube 4, à 0,43 m du raccord, la première
différence parcourt 3,10 + 2 × 0,845 − 0,43 m depuis la membrane. Elle
vaut deux fois le saut transmis de 3,75 kPa. Sur les trois autres tubes,
le trajet vaut 3,10 + 2 × 0,845 m plus la distance du capteur au raccord.
La retransmission au nœud divise la différence par deux.

On date le passage à la moitié du contraste idéal et on lit l’amplitude
de 0,8 à 1,5 ms après l’arrivée géométrique. Les intervalles graphiques
combinent les extrêmes des **deux traits, calcul publié et expérience**,
avec une marge de deux pixels. Les bornes de temps indiquent le premier
passage possible puis le premier passage certain sur cette enveloppe,
au pas de 0,01 ms. Aucun réalignement entre les deux figures.

| Tube | Passage graphique (ms) | Idéal (ms) | 10 mm (ms) | Plage graphique (kPa) | Idéal (kPa) | 10 mm (kPa) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 15,46 à 16,16 | 15,62 | 15,97 | 2,41 à 4,78 | 3,75 | 2,46 à 2,79 |
| 2 | 15,67 à 16,64 | 15,74 | 16,10 | 1,84 à 4,96 | 3,75 | 2,45 à 2,79 |
| 3 | 15,57 à 16,16 | 15,62 | 15,97 | 2,60 à 4,86 | 3,75 | 2,46 à 2,79 |
| 4 | 12,68 à 13,07 | 12,92 | **13,16** | 5,98 à 9,85 | 7,50 | **5,34 à 5,91** |

Au tube 4, le désaccord de 0,09 ms et de 77 Pa entre bornes proches
disparaît avec trois pixels de marge. Avec un seul pixel, les temps
idéaux des tubes 1 à 3 précèdent leur plage de 0,01 à 0,04 ms.
Doubler le diamètre supposé donne 12,98 ms et 6,40 à 6,70 kPa au tube 4.
Ces sensibilités empêchent d’identifier la dissipation du banc.
La différence de deux essais peut aussi contenir un décalage de
déclenchement, un écart de pression initiale ou d’ouverture.

### Marques expérimentales après plusieurs retours

Les [842 marques détachées](lectures.csv) entre 20 et 65 ms se
répartissent sur onze voies, hors capteur de chambre. Le
[lecteur](lire.py) utilise le masque original avec les
[cadres de te46](../te46/lire_te.py). Il vérifie que le trait continu
traverse la zone et garde les composantes isolées à huit voisins.
Elles sont compatibles avec des fragments du pointillé expérimental.
La superposition masque surtout les portions proches du calcul publié.
Il ne s’agit ni de 842 échantillons indépendants ni d’une pondération
uniforme des temps ou des voies.

Chaque cellule donne en Pa **l’écart absolu moyen aux centres des boîtes
puis la distance moyenne entre intervalles**. Pour la distance, élargir
chaque boîte de deux pixels dans les deux axes puis encadrer la prédiction
sur toute sa durée par somme des minima et maxima de chaque échelon.
Les bornes peuvent être larges. Un recouvrement donne une distance nulle
sans garantir l’accord de la courbe.

| Marques | Sans pertes | Couche limite 10 mm | Sensibilité 20 mm |
| --- | ---: | ---: | ---: |
| 20 à moins de 40 ms, 376 | 1 476 / 854 | 777 / 314 | 647 / 187 |
| 40 à 65 ms, 466 | 1 861 / 1 136 | 869 / 338 | 717 / 180 |
| Ensemble, 842 | 1 689 / 1 010 | 828 / 327 | 686 / 183 |
| Ensemble à 330 m/s | 1 000 / 403 | 1 183 / 659 | 901 / 378 |
| Ensemble à 355 m/s | 2 609 / 1 921 | 1 352 / 795 | 1 848 / 1 211 |

À la célérité nominale, passer de l’idéal à 10 mm réduit l’écart central
sur chacune des onze voies. À 330 m/s le classement global s’inverse.
La phase, l’amortissement, la taille du raccord et l’ouverture peuvent
agir ensemble. Aucun diamètre ni aucune célérité n’est déduit des tracés.

## Calcul par trajets

Au raccord compact de n tubes de même section et impédance, les ondes
incidentes de pression aᵢ produisent des ondes sortantes bᵢ = 2 Σaⱼ/n − aᵢ.
Le raccord conserve le débit et la somme des carrés des amplitudes.
Un bout rigide renvoie +1 fois le saut et une pression imposée −1 fois.
Chaque onde repasse au capteur et revient ensuite au raccord. Les
distances entières en mm et les amplitudes rationnelles permettent de
regrouper exactement les arrivées simultanées, sans maillage temporel.

Pour la détente, injecter l’échelon une seule fois à l’entrée. Pour le
tube à choc, linéariser autour d’un état commun. La chambre de 530 mm
initialement à +15 kPa lance +7 500 Pa puis −7 500 Pa à 1 060 mm
d’intervalle de trajet, après réflexion de la détente au fond rigide.
Le premier front parcourt 3 100 mm jusqu’au nœud. Les échos ultérieurs
retrouvent un tube amont entier de 3 630 mm. La membrane disparaît
instantanément. Le calcul néglige contact, convection et vitesse de choc.

Pour la variante dissipative, reprendre le [développement de couche
limite mince](../ondes45/methode.md#variante-thermovisqueuse-exploratoire).
En unités SI, pour un trajet de durée τ et une variable de Laplace s,

```text
β = 2 √ν [1 + (γ − 1)/√Pr] / D
H(s) = exp[−τ (s + β √s)]
p(t) = A erfc[β τ / (2 √(t − τ))]   pour t > τ, nul avant
```

La dernière ligne inverse A H(s)/s. Les facteurs de propagation en
cascade se multiplient, leurs durées s’ajoutent. Le même facteur
d’impédance sur toutes les branches se simplifie au raccord. Avec
ν = 15 × 10⁻⁶ m²/s, Pr = 0,71 et γ = 1,4, la correction retarde les
passages à mi-hauteur et arrondit les fronts. Cette approximation
asymptotique perd sa justification aux basses fréquences. Elle ignore
la géométrie locale, le rayonnement aux bouts, les non-linéarités et
la réponse des capteurs.

En contrôle indépendant, les tests résolvent directement le système
dans le domaine de Laplace. Pour rᵢ égal au coefficient de bout multiplié
par H sur un aller-retour, aᵢ = rᵢ bᵢ + sourceᵢ. Résoudre cette relation
avec la pression commune et Σ(aᵢ − bᵢ) = 0 retrouve la somme des trajets
aux onze capteurs à moins de 10⁻¹⁰ relatif pour deux valeurs complexes de s.

## Rejouer

Depuis ce dossier, Python 3.10 ou plus récent et bibliothèque standard.
Le calcul des trajets est autonome. Les comparateurs réutilisent les
cadrages, mesures, fenêtres et la solution en fréquence des bancs voisins.

```sh
set -eu
d=$(mktemp -d)
python3 -B -m unittest -v test_retours.py
python3 -B trajets.py > "$d/fronts.csv"
python3 -B detente.py
python3 -B comparer.py

# Relecture facultative du PDF original avec curl et Poppler.
curl -fLsS 'https://citeseerx.ist.psu.edu/document?doi=a42724f8f29fc02aa0b98d2c4d2379203ce62dd8&repid=rep1&type=pdf' -o "$d/article.pdf"
python3 -B lire.py "$d/article.pdf" > "$d/lectures.csv"
cmp lectures.csv "$d/lectures.csv"
```

Le fichier des fronts donne les sauts idéaux et les pressions relatives
après chaque saut jusqu’à 70 ms. Dans les relevés, les coordonnées sont
en pixels depuis le coin supérieur gauche. Les lignes `colonne` décrivent
l’enveloppe précoce et les lignes `marque` les boîtes tardives.
[Contrôle du second PDF et du quadrillage](../ondes45/methode.md#contrôle-sur-les-publications).
