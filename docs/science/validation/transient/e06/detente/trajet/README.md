# R21 · Jusqu’où les temps de passage restent-ils proches des mesures ?

**À 19,985 m de la sortie, le calcul HEOS prévoit une baisse de 20 bar
au moins 74 ms trop tôt.** Depuis la même baisse à PT201, le délai
calculé vaut 95,214 ms. À la fin de la fenêtre, après 169,531 ms, PT212
n’a pas même atteint 18,8 bar de baisse. La bonne concordance sur les
[premiers 0,719 m entre capteurs](../gaz_reel.md) ne se retrouve donc pas
sur toute la conduite. La vérification des bilans ci-dessous ne suffit
pas à établir l’exactitude physique de la détente. Le [calcul avec
effort de paroi](../paroi/README.md) examine séparément une cause
possible de ces écarts en gaz parfait.

## Onze autres voies du même essai

Le [protocole](protocole.md) conserve les cinq baisses, les lois de gaz
et les deux pressions initiales sans ajustement. Il a été fixé avant
l’extraction de ces nouveaux passages, après lecture de l’audit des extrema
et des résultats sur PT201 à PT205. Les délais de PT201 à PT206, …, PT216
sont corrélés. Il s’agit d’un test de transposition spatiale sur un seul
essai, sans nouvelle expérience indépendante.

Le [relevé dérivé](delais.json) du [classeur SINTEF, essai 11](https://zenodo.org/records/3928227)
reprend les mesures de S. T. Munkejord, A. Austegard, H. Deng, M. Hammer,
H. G. J. Stang et S. W. Løvseth, 2020, DOI 10.5281/zenodo.3928227,
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Le [lecteur](delais.py)
contrôle l’empreinte, la cadence et l’horloge commune tPT. Il transforme
22 184 échantillons par voie, de −51,830 à +169,999 ms, en premiers passages
interpolés depuis la médiane locale, bornes temporelles et nombres de retours.
Les auteurs attribuent des changements de pente vers 180 ms à la réflexion
au fond dans [l’article, §4.1 et figure 7](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=12).
Le calcul s’arrête avant le premier contact théorique avec le fond. Le
début exact de l’ouverture reste incertain.

Sur les 55 couples position et baisse, **42 passages sont observés et
prévus** dans la fenêtre. Parmi eux, 16 présentent au moins un retour
au-dessus du seuil de pression. Le premier passage est conservé. Pour
9 couples les deux dates sont inconnues au-delà de la fenêtre. Les
4 autres passages sont prévus dans les six variantes et restent absents
des mesures jusqu’au dernier échantillon.

<!-- chiffres:passages -->
| Capteur | Position (m) | Baisse (bar) | Délai HEOS à 5,13 MPa (ms) | Avance minimale du calcul (ms) |
|---|---:|---:|---:|---:|
| PT212 | 19,985 | 20 | 95,214 | 74,317 |
| PT213 | 29,979 | 15 | 119,226 | 50,377 |
| PT213 | 29,979 | 20 | 143,019 | 26,512 |
| PT214 | 39,975 | 15 | 159,087 | 10,516 |
<!-- fin:passages -->

La fenêtre de chaque délai finit à 169,999 ms moins la date de passage
à PT201 pour la même baisse. L’écart plafonné soustrait les délais après
application de cette limite des deux côtés. Le double plafonnement
compte pour zéro, sans démontrer un accord. Ce calcul donne une borne
inférieure de l’erreur absolue moyenne si les délais se prolongent.
Les colonnes sur 42 couples donnent l’erreur absolue moyenne (EAM) et le
biais moyen, calcul moins mesure, sur les seuls délais disponibles des deux
côtés. Les deux dernières colonnes comptent les prédictions extérieures
aux plages obtenues en déplaçant les seuils de ±1,2 bar et en utilisant
les échantillons encadrants. Une borne supérieure absente ne permet pas
de constater de retard. Ces plages n’ont aucun niveau de confiance associé.

<!-- chiffres:retards -->
| Pression absolue supposée (MPa) | Loi | EAM plafonnée sur 55 (ms) | EAM sur 42 (ms) | Biais sur 42 (ms) | Avant la borne basse | Après la borne haute |
|---:|---|---:|---:|---:|---:|---:|
| 5,13 | Gaz parfait | 4,203 | 2,019 | −1,101 | 9 | 9 |
| 5,13 | Peng-Robinson | 4,520 | 2,159 | −2,003 | 13 | 0 |
| 5,13 | HEOS | 4,730 | 2,343 | −2,341 | 13 | 0 |
| 5,23 | Gaz parfait | 4,406 | 2,130 | −1,292 | 12 | 7 |
| 5,23 | Peng-Robinson | 4,772 | 2,331 | −2,216 | 14 | 0 |
| 5,23 | HEOS | 5,015 | 2,558 | −2,558 | 15 | 0 |
<!-- fin:retards -->

Le classement par EAM diffère de celui des cinq niveaux entre PT201
et PT205. Un écart moindre en gaz parfait sur ce parcours ne démontre
aucune supériorité de sa loi d’état. L’ouverture instantanée, le repos
initial et l’absence de frottement et de transfert thermique sont communs
aux trois témoins. Le calcul des [auteurs, §3](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=11)
tient compte des parois. Les mesures ne séparent pas ici ces effets,
les incertitudes instrumentales et les hypothèses de frontière.

## Conservation sur le premier trajet théorique

Le [contrôle spatial](bilans.py) reprend les pressions critiques calculées
par [intégration de l’isentrope](../gaz_reel.py). Chaque onde centrée
s’étend à l’instant t = L/c₀ du débouché au fond. Les signes suivent
le [témoin analytique](../README.md), u positif vers la sortie, x positif
vers le fond. La relation de Munkejord et al. (équation 3) donne

```text
u(p) = ∫ₚᵖ⁰ dp / (ρ c)       x(p) = t [c(p) − u(p)]
```

Le calcul cumule u par Simpson sur des panneaux réguliers en pression.
Il contrôle la monotonie des positions et |c−u| < 10⁻⁵ m/s à la limite
sonique avant de fixer le dernier x à zéro. Il intègre ensuite ρ, ρu,
ρe et ρu²/2 par trapèzes sur les volumes A |Δx|. Les énergies massiques
interne e et enthalpique h proviennent respectivement de `umass` et
`hmass` en gaz réel. La comparaison suit les [flux conservatifs
d’Euler](https://www.clawpack.org/riemann_book/html/Euler.html#Energy-conservation)
avec le débit q = Aρₑcₑ imposé à la sortie, constant dans cette solution.

```text
M − M₀ + t q = 0
P − t [A(p₀−pₑ) − q cₑ] = 0
E − E₀ + t q (hₑ + cₑ²/2) = 0
```

Le [rapport de calcul](bilans.json) conserve les trois résidus et les
intégrales à 256, 512 et 1 024 panneaux. Les six variantes réduisent chaque
résidu d’un facteur supérieur à 3,5 par doublement. À 1 024 panneaux, les
maxima absolus restent sous 2,2 × 10⁻⁷ kg, 1,3 × 10⁻⁴ N·s et 0,077 J.
La vérification porte sur la quadrature spatiale. Le temps découle de la
similitude et aucun intégrateur temporel n’est testé.

<!-- chiffres:sonique -->
| Loi à 5,13 MPa | Pression sonique (MPa) | Premier contact (ms) | Débit (kg/s) | Masse sortie (kg) | Travail de pression sortant (kJ) |
|---|---:|---:|---:|---:|---:|
| Gaz parfait | 1,43169 | 179,744 | 9,168 | 1,64785 | 96,170 |
| Peng-Robinson | 1,39876 | 176,186 | 9,312 | 1,64059 | 90,054 |
| HEOS | 1,39715 | 174,773 | 9,260 | 1,61841 | 89,683 |
<!-- fin:sonique -->

En HEOS à 5,13 MPa, le flux intégré emporte 376,374 kJ avec la
[référence énergétique par défaut de CoolProp](https://coolprop.org/coolprop/HighLevelAPI.html#reference-states).
Omettre le travail de pression t q pₑ/ρₑ manquerait 89,683 kJ.
Décaler ensemble e et h d’une constante C décale l’énergie exportée de
C t q et le résidu énergétique de C fois le résidu massique. Les énergies
exportées brutes de lois de références différentes ne se comparent donc
pas directement.

**Ces bilans vérifient le calcul théorique uniquement.** Le classeur
ne mesure ni le débit sortant ni l’état sonique au débouché. L’intégration
spatiale et les flux partagent les mêmes lois thermodynamiques.
Le [refus E06](../../README.md) reste en vigueur. Une qualification physique
exige encore des mesures indépendantes des flux et conditions de frontière,
une vérification du modèle complet et une revue d’expert.

## Rejeu

Depuis ce dossier, Python 3.12 et CoolProp 8.1.0, comme pour le
[témoin en gaz réel](../gaz_reel.md). Définir `AZOTE_XLSX` avec le chemin du
[classeur original](https://zenodo.org/records/3928227/files/Exp11_N2_51.3bar_10.0C.xlsx?download=1)
hors dépôt. Les cinq tests sans classeur relisent les délais archivés,
exercent les censures et refus, recalculent les bilans et vérifient le
cas idéal contre ses primitives analytiques. Le sixième rejoue le classeur.

```sh
set -eu
out=$(mktemp -d)
nice -n 18 python3 -B delais.py "$AZOTE_XLSX" > "$out/delais.json"
cmp delais.json "$out/delais.json"
nice -n 18 python3 -B bilans.py > "$out/bilans.json"
cmp bilans.json "$out/bilans.json"
AZOTE_XLSX="$AZOTE_XLSX" nice -n 18 python3 -B -m unittest -v test_trajet.py
```
