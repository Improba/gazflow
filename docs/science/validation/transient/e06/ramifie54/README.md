# E06 · Rupture à deux lèvres sur un réseau de méthane à 51,3 bar

**Le côté à trois piquages rejette 44,9 g de plus que le tube droit à
stock initial égal.** À 310,60 ms, son débit est pourtant déjà inférieur
de 0,061 kg/s. Le bilan cumulé garde la trace des débits plus forts
pendant la première partie de la décharge. Ce résultat décrit une
simulation de recherche sur du méthane pur. Il n'existe ici aucune
mesure de rupture à deux lèvres sur ce réseau. Le [refus E06](../README.md)
reste en vigueur dans le moteur.

[Scénario modifiable](methane.json) · [Interface et méthode](methode.md) ·
[Résultats et bilans](resultats.json) · [Contrôles](test_ramifie.py) ·
[Rejeu](#rejeu)

## Qu'apporte le gaz des dérivations ?

Le [calcul autonome](simuler.py) réunit les propriétés du gaz réel et
la paroi d'acier de [tube49](../tube49/paroi/README.md), les piquages
latéraux de [branches50](../branches50/methode.md) et les deux lèvres
indépendantes de [rupture40](../rupture40/methode.md). Le méthane et
l'acier sont initialement à 283,15 K. Le gaz est au repos. Tous les
tubes ont le même diamètre intérieur de 40,8 mm.

```text
fond G               sortie G    sortie D                          fond D
  |======= L = 61,654 m ===|       |=======+========+========+=======|
                                          |        |        |
                                         L/16     L/16     L/8
    distances depuis la sortie D          L/8      3L/8     5L/8    3L/4
```

La coupure est instantanée, de pleine section et à sorties soniques.
Le tableau donne les grandeurs à 310,598 ms sur la grille de 512 cellules
par L, avec 16 couches d'acier. Le troisième cas garde le tronc D
sans ses dérivations. Toutes les pressions sont absolues.

| Côté | Stock initial (kg) | Masse sortie (kg) | Débit final (kg/s) | Pression à la lèvre (bar) | Pression au fond du tronc (bar) |
|---|---:|---:|---:|---:|---:|
| G droit | 3,14408 | 1,53701 | 3,566 | 8,010 | 27,898 |
| D ramifié | 3,14408 | 1,58193 | 3,505 | 7,841 | 26,029 |
| D sans bras | 2,35806 | 1,45771 | 2,769 | 6,201 | 20,405 |

Les trois bras fournissent au tronc 107,35, 85,50 et 152,58 g nets.
Les pressions à leurs fonds respectifs atteignent 19,26, 24,94 et
27,54 bar. Sur les **345,43 g** fournis au total, seuls **124,22 g**
correspondent à un supplément de rejet par rapport au tronc sans bras.
Le solde, **221,21 g**, est l'excédent de stock restant dans le tronc.
Cette comparaison à tronc identique change aussi la surface d'échange
et le stock initial. La comparaison G contre D garde ces deux quantités
fixes et change la répartition des longueurs.

![Différences de débit et de masse rejetée entre les deux sorties](courbes.svg)

Sur les 121 dates enregistrées, le plus grand écart cumulé en faveur
du côté ramifié atteint 54,24 g à 235,54 ms. Le débit de D vient
de repasser sous celui de G. Les dates d'affichage n'identifient pas
l'instant exact du croisement et ne bornent pas un maximum entre dates.

## Effet de la chaleur et du maillage

Les deux calculs conservent le même frottement. Sans chaleur reçue,
la masse totale rejetée vaut 3,13293 kg à la date finale. Avec la
paroi en acier elle vaut 3,11894 kg, soit 14,0 g de moins. Pourtant
le débit total des deux sorties à cet instant passe de 6,958 à 7,071 kg/s.
La chaleur nette reçue par le gaz atteint 145,25 kJ sur G et
133,58 kJ sur D, dont 7,69 kJ dans les bras. La première couronne
d'acier refroidit localement jusqu'à 9,30 K sous sa température initiale.
Le calcul ne mesure pas un minimum de température de surface réelle.

N est le nombre de cellules par L. Les moyennes absolues portent sur
les 121 dates communes, tous les fonds de D ayant le même poids.
L'écart de masse est évalué à l'arrêt. Le pas de temps et la maille
axiale diminuent ensemble. Le dernier couple de lignes fait varier
uniquement le nombre de couches sur N = 512.

| Paroi | Raffinement | Écart lèvre G (Pa) | Écart lèvre D (Pa) | Écart fonds D (Pa) | Masse G (g) | Masse D (g) |
|---|---|---:|---:|---:|---:|---:|
| Adiabatique | N 128 → 256 | 2 172 | 2 202 | 4 081 | 1,804 | 2,988 |
| Adiabatique | N 256 → 512 | 1 117 | 1 217 | 1 941 | 0,821 | 1,516 |
| Acier, 16 couches | N 128 → 256 | 1 968 | 2 612 | 3 429 | 2,092 | 4,450 |
| Acier, 16 couches | N 256 → 512 | 1 026 | 1 408 | 1 796 | 0,928 | 2,191 |
| Acier | 8 → 16 couches | 214 | 223 | 655 | 0,035 | 0,041 |
| Acier | 16 → 32 couches | 53 | 56 | 167 | 0,008 | 0,010 |

Sur D avec acier, les deux derniers maillages axiaux diffèrent encore
de **51,27 kPa** au maximum sur les fonds et de 9,43 kPa à la lèvre.
L'écart moyen plus petit ne garantit donc pas les extrema locaux.
Sur les deux grilles les plus fines, le surplus de rejet D moins G
passe de 46,18 à 44,92 g. Il reste positif sur les trois grilles.
Le CFL maximal reste sous 0,411 et le plus grand résidu normalisé
sous 1,64 × 10⁻¹³. Les contrôles portent sur chaque conduite, les
échanges de masse et d'énergie aux tés, les impulsions selon les deux
axes et la conservation gaz plus métal. Ils ne valident pas la loi de té.

## Quels contrôles utilisent des mesures ?

**Uniquement le témoin droit à l'azote.** On réutilise les
[16 capteurs de l'essai 11](../tube49/mesures/README.md) et les 51
dates de 181,18 à 310,60 ms sans ajustement d'horloge ni de coefficient.
Les 189 couples après le retour théorique suivent le classement du
témoin idéal de tube49. Le maillage uniforme diffère de la grille
resserrée près de la sortie de [tube49](../tube49/paroi/README.md).
La dernière colonne concerne un calcul distinct sans sources à 100 ms,
comparé à la masse par similitude avant réflexion.

| N | Erreur absolue moyenne, 816 baisses (bar) | Après retour, 189 (bar) | Maximum, 816 (bar) | Masse sans source moins référence (g) |
|---:|---:|---:|---:|---:|
| 128 | 0,763 | 0,564 | 3,177 | −5,089 |
| 256 | 0,537 | 0,514 | 2,183 | −2,588 |
| 512 | 0,413 | 0,491 | 1,471 | −1,305 |

Données dérivées de S. T. Munkejord, A. Austegard, H. Deng, M. Hammer,
H. G. J. Stang et S. W. Løvseth, [SINTEF, 2020](https://doi.org/10.5281/zenodo.3928227),
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Les baisses
sont calculées par rapport à la médiane locale précédant l'ouverture.
Les observations sont corrélées et déjà connues.

En méthane, la sortie calculée au repos vaut 14,9903 bar et 7,2529 kg/s
par lèvre. Les écarts à la quadrature directe sont sous 0,004 Pa et
10⁻⁸ kg/s. Aux centres des 8 192 rectangles de la table méthane, les
erreurs relatives maximales contre HEOS restent sous 1,37 × 10⁻⁹ pour
p et 6,23 × 10⁻¹⁰ pour c. Le nombre de Prandtl reste sous 0,442 % d'écart
après [réduction du domaine](complement.md). Ces contrôles utilisent la
même loi thermodynamique. Aucun capteur ne vérifie ici une sortie
de méthane, un débit de branche ou l'échange de chaleur au raccord.

Le réseau est synthétique. Il manque en particulier un essai à deux
lèvres avec débits aux sorties, géométrie des tés, températures,
pressions synchronisées et loi d'ouverture connues. Ni le mélange de
gaz naturel, ni les changements de phase, ni les effets des jets ne
sont couverts. Aucune parité de prédiction d'accident n'est établie.

## Rejeu

Depuis ce dossier, le contrôle rapide des données archivées n'exige
que la bibliothèque standard de Python 3.11 ou 3.12.

```sh
python3 -B -m unittest -v test_ramifie.py
```

Rejeu complet dans le même environnement numérique. Préparer les tables
avec CPython 3.12, CoolProp 8.1.0, NumPy 2.4.3 sous Linux x86-64.
Les tables temporaires en doubles natifs et les sources E06 sont
contrôlées par empreinte. Les tests comparent aussi la table azote
à celle de tube49. Un autre environnement peut produire une empreinte
différente. L'exécutable C++17 est construit et exécuté dans le conteneur
backend. Les tests de simulation utilisent aussi un réseau à vingt
piquages décalés des centres et une coupure symétrique.

```sh
set -eu
out=$(mktemp -d)
export OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 MKL_NUM_THREADS=1
python3 -B tables.py "$out"
cd ../../../../../..
docker compose run --rm --no-deps -T --user "$(id -u):$(id -g)" -v "$out:/out" back sh -ec '
  cd /app/docs/science/validation/transient/e06/ramifie54
  RAMIFIE_TABLES=/out python3 -B -m unittest -v test_ramifie.py
  python3 -B simuler.py methane.json /out > /out/essai.json
  python3 -B courbes.py /out/essai.json > /out/courbes.svg
  python3 -B campagne.py /out > /out/resultats.json
  cmp courbes.svg /out/courbes.svg
  cmp resultats.json /out/resultats.json
'
```

Pour une autre géométrie, adapter une copie de [methane.json](methane.json)
selon les [champs autorisés](methode.md#interface-expérimentale) et la
transmettre à `simuler.py`. Le tracé comparatif et la campagne publiés
sont réservés au scénario de référence. Les derniers chiffres des bilans
peuvent dépendre du compilateur et de la plateforme.

[Plan de calcul](protocole.md) · [Témoin complémentaire](temoin.md) ·
[Campagne](campagne.py) · [Vérifications](test_ramifie.py)
