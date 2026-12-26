# S4 · Essai de conduction après un échelon de 20 K

[Modèle Rust](../../../model/radial57.md) ·
[Protocole fixé avant calcul](protocole.md) ·
[Confrontation au laboratoire sur eau](leeds.md)

Le gaz d'une conduite fictive passe de 285 à 305 K, à champ lointain
constant de 285 K. La paroi, le revêtement et le sol sont initialement
à 285 K. Le [test Rust](../../../../../back/crates/gazflow-core/tests/radial_multilayer.rs)
compare les transferts de chaleur à deux références distinctes.

## Résistance et capacités analytiques

La somme des résistances cylindriques exactes, des deux contacts et du
film donne 0,2284682673 m K/W et donc 87,5395093 W/m en régime permanent.
La capacité totale est de 14 280 137 J/(m K). Sur quatre découpages,
de 3 à 512 cellules, le test demande un écart relatif inférieur à
5 × 10⁻¹⁴ pour la résistance et les trois capacités par matériau.
Il vérifie le repos uniforme sans dérive, les régimes stationnaires
de signes opposés et la symétrie du transfert avec une capacité de gaz
finie. La reprise sur un changement des deux frontières doit rendre
le même état et le même bilan que la continuation. Un autre contact,
un maillage différent même à taille constante, un profil tronqué et un
profil dépassant le budget sont refusés.

## Référence transitoire indépendante

Le [calcul Python](reference.py) travaille sur l'équation continue,
sans volumes finis, marche en temps ni import du noyau Rust.
Soit $\theta$ l'écart à la température initiale et $q$ le débit de
chaleur par mètre, positif vers l'extérieur. Dans le domaine de
Laplace, de variable $s$,

$$
\frac{d\widehat\theta}{dr}=-\frac{\widehat q}{2\pi r k},
\qquad
\frac{d\widehat q}{dr}=-s 2\pi r c \widehat\theta .
$$

Le calcul impose au rayon extérieur un écart nul et un flux unitaire
provisoire. Il intègre vers le tube par Runge-Kutta d'ordre quatre,
ajoute à chaque contact le saut de température dû au flux, puis la
chute du film. En divisant les deux flux de bord par la température de
gaz ainsi obtenue, on trouve les réponses par unité de sollicitation.
La multiplication par $20/s$ donne la marche, puis une division
supplémentaire par $s$ donne les énergies cumulées. L'inversion suit
le contour de Talbot
$s=(0{,}4 N/t)\alpha(\cot\alpha+i)$, avec $N=24$ points sur la moitié
supérieure et la symétrie conjuguée. Le calcul contrôle aussi
l'inversion d'une marche et d'une rampe connues. À fréquence nulle,
il confronte les deux flux à la résistance stationnaire exacte.

Chaque couche d'épaisseur $e$ utilise
$32\max(16,\lceil e\sqrt{|s|c/k}\rceil)$ intervalles.
En ramenant séparément le multiplicateur à 16 et le nombre de points
du contour à 20, les plus grands écarts observés sont 2,69 × 10⁻⁶ W/m
et 3,82 × 10⁻¹⁰ de l'énergie entrée à la même date. Ces différences
évaluent la sensibilité numérique du témoin. Les valeurs au loin à
1 h sont négligeables à la résolution de ce contrôle.

| Date | Gaz en W/m | Champ lointain en W/m | Gaz cumulé en MJ/m | Champ lointain cumulé en MJ/m |
| --- | ---: | ---: | ---: | ---: |
| 1 h | 237,349408 | ≈ 0 | 0,935964 | ≈ 0 |
| 1 j | 136,579116 | 0,743030 | 14,473712 | 0,008626 |
| 7 j | 93,118737 | 71,173435 | 69,351465 | 21,023012 |
| 30 j | 87,542696 | 87,530156 | 244,793441 | 190,627522 |

## Écarts observés le 26 décembre 2026

Les six tests Rust passent. Le modèle réduit à 18 cellules et celui
à 144 cellules respectent leurs cibles respectives de 3 % et 0,5 %
sur les **échelles d'entrée** de ce cas. Le découpage minimal à une
cellule par matériau conserve les résistances et capacités, mais son
écart atteint 23,56 % à 7 j. Ce témoin à trois matériaux est distinct
du modèle réseau historique à deux capacités.

Pour chaque date, le tableau donne le maximum de quatre écarts absolus,
en pourcentage. Les deux puissances sont rapportées à la puissance côté
gaz de référence. Les deux énergies cumulées sont rapportées à l'énergie
entrée de référence. Le pas de base vaut successivement 30, 300, 1 800
et 3 600 s sur les intervalles terminés aux quatre dates. La colonne
« Diviseur » s'applique à ces quatre pas.

| Paroi / revêtement / sol | Diviseur | 1 h | 1 j | 7 j | 30 j |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 / 1 / 1 | 4 | 18,76023 | 18,15775 | 23,55779 | 10,57204 |
| 1 / 1 / 16 | 4 | 0,36987 | 0,10241 | 0,24656 | 0,06717 |
| 2 / 2 / 32 | 4 | 0,10235 | 0,02932 | 0,08335 | 0,01681 |
| 4 / 4 / 64 | 4 | 0,03438 | 0,01245 | 0,04294 | 0,00419 |
| 8 / 8 / 128 | 4 | 0,01732 | 0,01092 | 0,03286 | 0,00104 |
| 8 / 8 / 128 | 2 | 0,02893 | 0,02134 | 0,06234 | 0,00102 |
| 8 / 8 / 128 | 1 | 0,05213 | 0,04217 | 0,12124 | 0,00099 |

Sur la grille la plus fine, le pire écart des quatre dates diminue
à chaque division du pas. À 30 j, il augmente légèrement. Un seul
instant peut masquer la compensation entre erreurs de temps et d'espace.

En comparant directement les deux découpages au quart du pas, on
obtient les écarts signés suivants, modèle réduit moins modèle fin.

| Date | Gaz en W/m | Champ lointain en W/m | Gaz cumulé en kJ/m | Champ lointain cumulé en kJ/m |
| --- | ---: | ---: | ---: | ---: |
| 1 h | −0,80346 | ≈ 0 | −3,300 | ≈ 0 |
| 1 j | +0,04389 | +0,13141 | −5,242 | +2,766 |
| 7 j | +0,03478 | −0,19899 | +13,904 | −88,779 |
| 30 j | +0,00013 | −0,00044 | +29,852 | −161,897 |

**Le choix du dénominateur compte au bord lointain.** À 1 j, ce bord
a reçu seulement 8 625,54 J/m, pour 14,47 MJ/m entrés. Le modèle réduit
donne 11 587,38 J/m et le fin 8 821,28 J/m. Rapportés à l'énergie reçue
à ce bord, les écarts atteignent respectivement 34,34 % et 2,27 %.
Pour sa puissance instantanée, les écarts correspondants valent 18,82 %
et 1,14 %. Le respect des cibles ci-dessus ne garantit donc pas une
précision relative uniforme sur les échanges loin du tube.

À chaque pas, la différence entre chaleur entrante et sortante par
matériau est comparée à la variation de stock du solveur puis à celle
recalculée à partir des températures conservées. Sur les marches et les
sensibilités, le plus grand écart vaut 4,031 × 10⁻⁷ J/m, sous 10⁻⁵ J/m.
Aux quatre dates, l'intégrale entrée moins sortie et le stock total
recalculé depuis le départ diffèrent de moins de 10⁻³ J/m.

## Sensibilité des échanges

Variation de la puissance cédée par le gaz, en W/m, par rapport au
calcul 8/8/128 au quart du pas. Chaque ligne modifie un seul paramètre
ou les deux contacts ensemble. Les amplitudes sont illustratives.

| Variation | 1 h | 1 j | 7 j | 30 j |
| --- | ---: | ---: | ---: | ---: |
| Film −20 % | −38,578 | −12,998 | −6,281 | −5,922 |
| Film +20 % | +35,007 | +10,052 | +4,668 | +4,450 |
| Conductivité du sol −20 % | −2,740 | −9,955 | −10,720 | −12,677 |
| Conductivité du sol +20 % | +2,174 | +8,195 | +9,647 | +11,152 |
| Résistances de contact −20 % | +0,694 | +0,349 | +0,164 | +0,155 |
| Résistances de contact +20 % | −0,686 | −0,347 | −0,164 | −0,155 |

Le film domine à 1 h, la conductivité du sol à 30 j. Pour comparaison,
l'écart absolu de puissance côté gaz entre le modèle réduit et la
référence continue vaut 0,790 W/m à 1 h et 0,00018 W/m à 30 j.
Ces sensibilités portent sur les propriétés choisies pour l'essai,
sans loi de probabilité ni calibration sur site.

## Reproduire

Depuis la racine. Python 3.10 ou plus récent, bibliothèque standard.
Sans argument, le script recalcule et vérifie le
[témoin enregistré](reference.json). Seul `--write` le remplace.
Les tests du noyau utilisent directement le témoin enregistré et ne
demandent aucune donnée extérieure.

```sh
python3 docs/science/validation/transient/radial57/reference.py
docker compose run --rm --no-deps -T back cargo test --locked --profile validation -p gazflow-core \
  --test radial_multilayer -- --nocapture --test-threads=1
```
