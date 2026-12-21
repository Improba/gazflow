# Confrontation indépendante des échanges thermiques de R21

Dans le tube d’air pulsé de Plotnikov et Osipov, la loi de Colburn figée
du banc R21 prédit un coefficient moyen de **97,73 W/(m² K)** à partir
des vitesses axiales lues. Le coefficient local mesuré à la paroi vaut
en moyenne **168,41 W/(m² K)** sur les mêmes 57 couples. Sur les
températures réservées de l’essai d’azote du SINTEF, l’ajout de la
paroi à capacité finie ramène l’erreur moyenne après arrivée de 27,90
à **14,01 K**, à frottement identique et sans modèle de sonde.

[Protocole](protocole.md) · [Sources et lecture des figures](sources.md) ·
[Résultats sur l’air](colburn.json) · [Résultats sur l’azote](temperatures.json)

## Convection forcée, air pulsé

Le [calcul](colburn.py) utilise les propriétés de l’air à 295,15 K et
98 kPa, sans paramètre ajusté, et évalue exactement la fermeture du banc
dans sa forme en coefficient d’échange. La figure renseigne le
coefficient $h$. Le facteur de récupération intervient dans la
différence de température utilisée pour calculer le flux. Les Reynolds obtenus couvrent
21 272 à 70 214, pour Pr = 0,708. Avec la vitesse près de l’axe utilisée
comme approximation de la vitesse débitante, les variations du calcul
suivent celles des mesures (corrélation descriptive de 0,892). L’erreur
absolue moyenne atteint 70,67 W/(m² K). Le calcul reste sous les 57 bornes
basses du coefficient local après élargissement par les marges publiées
et de lecture. La plus petite séparation entre les enveloppes vaut
20,68 W/(m² K). [Plotnikov et Osipov, figure 4](https://pdfs.semanticscholar.org/50a8/e96425acf991d5923cda28c3cea983f23e23.pdf#page=6)

La borne haute combine la vitesse relative à +5,3 % et +1 m/s, les
extrêmes de 98,0 ± 0,2 kPa, 22 ± 1 °C et un diamètre de 30 mm à ±0,6 %.
La borne basse du coefficient retire 10,9 % et 3 W/(m² K). Ce sont des
marges additionnées, sans niveau de confiance associé. En supposant une
vitesse débitante inférieure à la vitesse près de l’axe, celle-ci majore
la prédiction de Colburn. Cette hypothèse peut échouer près de certains
instants d’un écoulement pulsé. Le coefficient mesuré caractérise un
fil local et la méthode thermoanémométrique, tandis que le coefficient
calculé représente un échange moyen en section. L’écart d’amplitude
est donc une comparaison conditionnelle. Aux croisements interpolés
à 25 m/s, le plus grand écart entre les phases montante et descendante
vaut 14,05 W/(m² K). Il reste sous la marge cumulée de 44,21 W/(m² K),
avant même de propager l’incertitude de vitesse et la réponse des fils.

Après la première comparaison, on a aussi repris le cas stationnaire du
même appareil, figure 10, pour réduire l’effet d’un éventuel décalage
d’échelle du capteur sur le diagnostic. Parmi 12 points pulsés à vitesse
comparable par interpolation entre symboles stationnaires, les rapports
pulsé sur stationnaire s’échelonnent de **1,13 à 1,59**. Huit rapports
restent supérieurs à 1 après addition des mêmes marges aux deux séries
et variation de la vitesse suivant les deux axes. Deux points pulsés
sont hors recouvrement dès qu’on applique ces marges et sont écartés.
Le calcul est relatif à un interpolant stationnaire linéaire entre
mesures. [Plotnikov et Osipov, figure 10](https://pdfs.semanticscholar.org/50a8/e96425acf991d5923cda28c3cea983f23e23.pdf#page=9)

À propriétés fixes et débit unidirectionnel, la puissance 0,8 de
Colburn est concave en vitesse. Pour une moyenne correspondant à
Re > 10 000, la moyenne du coefficient instantané est au plus le
coefficient stationnaire évalué à la vitesse moyenne. Le seuil turbulent
peut seulement abaisser cette borne en annulant le transfert aux faibles
vitesses. La comparaison relative met ainsi en défaut cette hypothèse
quasi stationnaire dans les conditions où la vitesse publiée représente
le débit. Une inversion de débit ou des variations corrélées de
propriétés peuvent faire sortir de cette hypothèse. Cette limite ne
détermine aucun facteur de correction transférable à la détente d’azote.

## Températures réservées, essai 11 à l’azote

La copie instrumentée du [banc thermique](../thermique40/README.md)
reprend ses quatre variantes et conserve le même repère de pression
PT201. Elle lit 169 échantillons par voie sur les 23 thermocouples de
gaz. Pour les onze voies gazeuses avec pression locale, le score après
arrivée débute au passage observé de la baisse de 2 bar à cette pression.
Les quatre triplets à différents azimuts facilitent l’examen de la
représentativité du gaz moyenné en section. Les thermocouples s’avancent
de 9 mm dans le tube. Chaque variation est rapportée à la médiane
prétransitoire du canal.

Les erreurs ci-dessous sont pondérées par échantillon. La fenêtre
complète compte 3 887 couples temporels, contre 1 354 après arrivée de
l’onde aux positions où l’on dispose aussi de cette pression locale.
Le tableau donne les erreurs absolues moyennes du calcul à 2 048
cellules, en kelvins.

| Variante | Fenêtre complète, sonde instantanée | Après arrivée, 0 ms | Après arrivée, 10 ms | Après arrivée, 30 ms |
|---|---:|---:|---:|---:|
| Darcy 0,010 sans échange | 11,95 | 26,63 | 23,18 | 16,65 |
| Haaland sans échange | 12,57 | 27,90 | 24,35 | 17,64 |
| Haaland et paroi à température imposée | 5,73 | 12,31 | 10,38 | 6,42 |
| Haaland et 32 couches d’acier | 6,43 | 14,01 | 11,89 | 7,62 |

Avec la paroi finie et une sonde instantanée, le biais après arrivée
est de −14,01 K. Le gaz calculé est systématiquement plus froid sur
ces 1 354 échantillons. La paroi à température imposée donne ici des
températures plus proches des mesures. La comparaison précédente des
pressions avantageait légèrement la paroi finie (0,211 bar contre
0,214 bar après arrivée). Le passage de 1 024 à 2 048 cellules change
les erreurs moyennes après arrivée de moins de 0,032 K sur les
variantes et réponses de sonde testées. La dispersion azimutale
maximale dans les quatre triplets s’étend de 0,36 à 1,95 K dans cette
fenêtre. Elle documente la dispersion des sondes dans l’expérience
et ne résout pas la différence entre mesures locales et moyenne en
section. [Banc de pression précédent](../thermique40/README.md)

Les onze thermocouples déclarés comme mesures de paroi dans le classeur
fournissent 168 échantillons dans la fenêtre. La profondeur et la
dynamique des capteurs de paroi ne sont pas établies. Leur confrontation
exploratoire utilise les deux couches extrêmes du modèle à la position
axiale de chaque voie. Pour les thermocouples de gaz, les deux temps de
réponse supplémentaires de 10 et 30 ms mesurent la sensibilité de la
comparaison. Le 30 ms de l’article concerne l’essai CO₂ 8. Aucun temps
de réponse n’est ajusté aux observations. À TT219, la variation minimale
mesurée vaut −0,281 K, avec une étendue prétransitoire de 0,225 K.
À la même position et sur les mêmes instants, la couche interne
du calcul descend de 6,96 K et la plus externe de 0,008 K. Cette
comparaison illustre l’importance de la profondeur d’implantation.
Le bilan d’énergie gaz et acier ferme à mieux que 4 × 10⁻⁸ J sur les
deux grilles. Il vérifie l’échange numérique entre milieux.

Le banc E06 conserve son périmètre et ses refus. Les observations d’air
éprouvent la fermeture convective en tube lisse. La série d’azote teste
des observables supplémentaires du premier trajet dans le même montage.
Une qualification d’accident en réseau exige toujours la validation des
conditions aux limites, du débit, de la conduite et du fluide
correspondants ainsi qu’une revue d’expert.

## Reproduire

Dans ce répertoire, avec Python 3.12, NumPy et CoolProp 8.1.0, définir
`ESSAI11` comme chemin absolu du classeur public scellé. Le rejeu des
températures requiert aussi g++. Les résultats peuvent varier dans les
derniers chiffres selon la plateforme.

```sh
set -eu
export OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 MKL_NUM_THREADS=1
python3 -B -m unittest -v test_experience.py
out=$(mktemp -d)
python3 -B colburn.py > "$out/colburn.json"
python3 -B temperatures.py "$ESSAI11" > "$out/temperatures.json"
cmp "$out/colburn.json" colburn.json
cmp "$out/temperatures.json" temperatures.json
```
