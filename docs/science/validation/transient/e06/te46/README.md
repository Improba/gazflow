# R21 · Première compression sur un té et deux croix

**Le premier saut ne départage pas les deux modèles.** Sur les huit
voies de sortie et les trois contrôles amont, les prédictions acoustiques
et celles d’un calcul de Riemann se trouvent dans l’enveloppe des tracés
publiés. Cette enveloppe contient à la fois les mesures et la simulation
des auteurs. Seules quatre marques se détachent dans les onze fenêtres.
Elles s’écartent localement des deux modèles de plateau.

**Le signe de la pression après le premier retour distingue les deux
montages en croix.** Au capteur du bras court, tous les tracés passent
sous le niveau initial à bout ouvert et restent au-dessus à bout fermé
dans la fenêtre tardive retenue. La chambre peut aussi contribuer à ce
signal. On ne peut en déduire un coefficient de réflexion.

[Protocole avant lecture des sorties](protocole.md) · [Complément après inspection](complement.md) · [Coordonnées et bornes](lectures.csv)

## Expérience et conditions initiales

[William-Louis, Ould-El-Hadrami et Tournier, 1998](https://doi.org/10.1243/0954406981521033)
rompent une membrane dans un tube à choc relié à deux puis trois autres
conduites. Le [§ 4, p. 55](https://citeseerx.ist.psu.edu/document?doi=a42724f8f29fc02aa0b98d2c4d2379203ce62dd8&repid=rep1&type=pdf#page=7)
indique un écart initial de 15 kPa et une acquisition à 100 kHz. Les
chambres haute et basse pression mesurent 0,53 et 3,10 m. Le tube 2
latéral mesure 2,595 m, le tube 3 dans le prolongement du tube 1 mesure
1,725 m. Le tube 4 additionnel mesure 0,845 m. Les sections sont égales.

Les figures [5, p. 52](https://citeseerx.ist.psu.edu/document?doi=a42724f8f29fc02aa0b98d2c4d2379203ce62dd8&repid=rep1&type=pdf#page=4),
[6, p. 53](https://citeseerx.ist.psu.edu/document?doi=a42724f8f29fc02aa0b98d2c4d2379203ce62dd8&repid=rep1&type=pdf#page=5)
et [7, p. 54](https://citeseerx.ist.psu.edu/document?doi=a42724f8f29fc02aa0b98d2c4d2379203ce62dd8&repid=rep1&type=pdf#page=6)
placent les capteurs des tubes 1 à 4 à 0,48 m en amont puis à 0,52,
0,48 et 0,43 m en aval du raccord. Le capteur supplémentaire dans la
chambre est exclu. Les pointillés indiquent l’expérience et le trait
continu le calcul publié.

[Daude, Berry et Galon, 2019, manuscrit p. 27, § 3.9, tableaux 9 et 10](https://www.researchgate.net/publication/333853274_A_Finite-Volume_method_for_compressible_non-equilibrium_two-phase_flows_in_networks_of_elastic_pipelines_using_the_Baer-Nunziato_model)
reprennent les trois essais. De leurs conditions de calcul, on retient
les états dominants au repos à 115 et 100 kPa absolus pour 1,4145 et
1,23 kg/m³ respectivement. Leur diamètre de calcul de 10 mm n’intervient
pas ici car les sections se simplifient. Ces paramètres complètent le
montage sous hypothèses. On suppose un seul gaz parfait, γ = 1,4, même
température initiale, sans frottement ni transfert thermique. La célérité
initiale c vaut 337,37 m/s. La reprise de 2019 ne fournit aucun essai
supplémentaire indépendant.

## Pressions comparées

Variations par rapport à la basse pression initiale en kPa. Les bornes
couvrent tous les traits de la fenêtre incluant la marge de lecture. La
dernière colonne donne seulement les marques séparées, avec la même
marge verticale. Un tiret indique qu’aucune marque ne peut être séparée.

| Figure et tube | Enveloppe des tracés | Acoustique | Riemann au nœud | Marque isolée |
| --- | ---: | ---: | ---: | ---: |
| 5, té, 1 | 6,03 à 8,69 | 7,50 | 7,20 | - |
| 5, té, 2 | 3,79 à 6,16 | 5,00 | 4,75 | 5,40 à 6,16 |
| 5, té, 3 | 3,91 à 6,07 | 5,00 | 4,75 | 5,32 à 5,88 |
| 6, croix ouverte, 1 | 6,92 à 9,38 | 7,50 | 7,20 | - |
| 6, croix ouverte, 2 | 3,07 à 4,78 | 3,75 | 3,55 | - |
| 6, croix ouverte, 3 | 3,40 à 5,57 | 3,75 | 3,55 | 5,00 à 5,57 |
| 6, croix ouverte, 4 | 2,68 à 4,66 | 3,75 | 3,55 | - |
| 7, croix fermée, 1 | 5,91 à 8,75 | 7,50 | 7,20 | - |
| 7, croix fermée, 2 | 2,64 à 4,34 | 3,75 | 3,55 | 2,64 à 3,40 |
| 7, croix fermée, 3 | 2,88 à 4,87 | 3,75 | 3,55 | - |
| 7, croix fermée, 4 | 2,92 à 4,43 | 3,75 | 3,55 | - |

Les quatre marques sont compatibles avec des portions de pointillé.
Sur le té, elles sont au-dessus des deux valeurs calculées. Sur la
croix ouverte, une marque se trouve au-dessus, sur la croix fermée une
autre au-dessous. La séparation d’une marque est d’autant plus facile
qu’elle s’écarte du calcul publié. Cette sélection empêche d’estimer une
moyenne expérimentale. Le décalage de ±0,2 ms conserve les deux modèles
dans les onze enveloppes. Les marques du tube 2 du té et du tube 3 de la
croix ouverte disparaissent respectivement en avançant et retardant la
fenêtre. Elles sont en limite de lecture.

Les temps de référence acoustiques depuis la membrane sont 7,77, 10,73,
10,61 et 10,46 ms selon le tube. Les sauts sont lus de 0,8 à 2,0 ms
plus tard. Le choc incident calculé se déplace à 347,63 m/s, de sorte
que le début réel du plateau peut être avancé par rapport à ce repère.
Les fenêtres restent fixes. La fenêtre tardive décalée de +0,2 ms sur
le premier plateau du tube 4 ouvert peut déjà inclure la chute liée au
retour. En amont, le retard acoustique de la réflexion au raccord
(2,85 ms) est trop proche de l’aller-retour dans la chambre (3,14 ms)
pour isoler un plateau réfléchi avec le même protocole.

### Complément sur le bras court

L’instant acoustique du retour au tube 4 est t₄ = 12,92 ms. Les bornes
suivantes en kPa contiennent toujours les deux tracés superposés.
Aucune marque indépendante ne se détache dans les fenêtres de retour.

| Tube 4 | Premier plateau | t₄ + 0,20 à 0,45 ms | t₄ + 1,20 à 2,00 ms |
| --- | ---: | ---: | ---: |
| Croix ouverte | 2,68 à 4,66 | −2,21 à 0,52 | −4,19 à −3,06 |
| Croix fermée | 2,92 à 4,43 | 4,91 à 6,79 | 2,64 à 4,62 |

Les fenêtres centrales indiquent la baisse attendue au bout ouvert et
la hausse au fond fermé. Sur le montage fermé, avancer ou retarder la
sélection de 0,2 ms fait se recouvrir les deux premières plages. Dans
la dernière fenêtre, même avec ces décalages, les bornes restent sous
−2,58 kPa sur le montage ouvert et au-dessus de +2,26 kPa sur le fermé.
Le retour acoustique de la chambre vers ce capteur est attendu vers
13,61 ms et les conditions aux autres bouts changent aussi. Ce contraste
tardif ne mesure donc pas le seul effet local du bout 4.

## Modèle autonome

En acoustique linéarisée autour d’un état commun, le saut incident A
vaut la moitié de la différence de pression initiale. À un nœud compact
avec n sorties identiques, la pression commune et la continuité du débit
imposent les rapports transmis T/A = 2/(n+1) et réfléchi R/A = (1−n)/(n+1).
Les deux modèles prédisent une dépression réfléchie.

Le [second calcul](choc.py) utilise deux problèmes de Riemann successifs.
Les relations locales découlent des [équations d’Euler en gaz parfait](https://www.clawpack.org/riemann_book/html/Euler.html).
Pour un choc portant le gaz au repos de (P, ρ) à p, la conservation de
masse, de quantité de mouvement et d’énergie dans le repère du choc
donne sa vitesse V, la vitesse u et la densité r derrière le choc.
La détente isentropique depuis la pression b et la célérité a accélère
le gaz de D.

```text
V(p)² = [(γ+1)p + (γ−1)P] / (2ρ)
u(p) = (p−P)/(ρV)                 r(p) = ρV/(V−u)
D(p,b,a) = 2a/(γ−1) [1−(p/b)^((γ−1)/(2γ))]
```

À la membrane, résoudre u(pᵢ) = D(pᵢ, P_haute, c) donne l’état derrière
le choc incident pᵢ, uᵢ, rᵢ. Au nœud, on suppose une détente réfléchie
dans cet état, un choc dans chaque sortie et une pression statique
commune p. En entrée du nœud et dans chaque sortie, les valeurs sont

```text
uₑ = uᵢ + D(p,pᵢ,√(γpᵢ/rᵢ))      rₑ = rᵢ (p/pᵢ)^(1/γ)
uₛ = u(p)                         H = γp/[(γ−1)rₑ] + uₑ²/2
rₛ = γp / [(γ−1)(H − uₛ²/2)]      rₑ uₑ = n rₛ uₛ
```

La dernière égalité fixe p par dichotomie entre P et pᵢ. Le gaz sortant
du nœud conserve l’enthalpie totale H. Une discontinuité de contact
sépare sa densité rₛ de celle r(p) derrière le choc transmis à même
pression et vitesse. La baisse de densité au nœud à pression commune
correspond à une augmentation d’entropie. Cette fermeture traite les
sorties de manière symétrique sans prédire les efforts sur les parois
ni les effets de l’angle.

Le saut incident est de 7 200 Pa. Avec deux puis trois sorties, T/A
vaut 0,6603 puis 0,4929 et R/A vaut −0,3397 puis −0,5071. Les défauts
relatifs de débit massique et de flux d’énergie au nœud restent sous
1,2 × 10⁻¹⁴ pour l’écart de 15 kPa. Pour 1 Pa, chaque saut retrouve
la limite acoustique à mieux que 0,01 %. Ces contrôles numériques
ne qualifient ni l’ouverture réelle ni les accidents. Le banc ne
simule pas les interactions ultérieures et ne modifie pas le moteur.
Le [refus R21](../README.md) demeure.

## Reproduire

Depuis ce dossier, Python 3.10 ou plus récent, bibliothèque standard.
Le [comparateur](confronter.py) reprend les bornes archivées. Le
[lecteur](lire_te.py) utilise les images binaires natives extraites
par Poppler, dans le sens du masque de cette édition. Il convertit
les cadres cotés de 0 à 70 ms et de +20 à −20 kPa. Il élargit la
fenêtre de deux pixels à chaque extrémité et la plage de pression de
deux pixels de chaque côté, soit environ 0,09 ms et 0,19 kPa. Il
arrondit les bornes vers l’extérieur au Pa. Les résultats restent
limités à la précision graphique.

Les marques sont les composantes connexes à huit voisins touchant la
fenêtre sans rejoindre le bord de la zone élargie de 20 colonnes. Le
trait continu traverse cette zone. Le CSV donne les coordonnées des
boîtes dans l’ordre x minimum, y minimum, x maximum, y maximum. Les
indices partent de zéro en haut à gauche. Aucun échantillon expérimental
n’est interpolé ni assimilé à un pixel de la publication.

```sh
set -eu
python3 -B choc.py
python3 -B confronter.py
python3 -B -m unittest -v test_te.py

# Contrôle facultatif des lectures sur le PDF original avec curl et Poppler.
d=$(mktemp -d)
curl -fLsS 'https://citeseerx.ist.psu.edu/document?doi=a42724f8f29fc02aa0b98d2c4d2379203ce62dd8&repid=rep1&type=pdf' -o "$d/article.pdf"
python3 -B lire_te.py "$d/article.pdf" > "$d/lectures.csv"
cmp lectures.csv "$d/lectures.csv"
```
