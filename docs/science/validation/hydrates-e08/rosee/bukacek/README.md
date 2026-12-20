# E08 · Teneur en eau du méthane selon Bukacek

**Le domaine publié de la corrélation ne recouvre pas celui de R23.**
Il commence à 60 °F, soit 288,706 K, alors que le
[diagnostic d'hydrates](../../../../model/hydrates-e08.md) s'arrête à
284,01 K. Les six mesures Frost à 283,89 K sont écartées avant tout calcul.
Le point de rosée à la pression locale et son incertitude restent nécessaires.

## Comparaison nominale

Le [protocole](protocole.md) précède le premier calcul Bukacek. Les
[résultats HEOS](../README.md) étaient connus. Les deux essais utilisent
les mêmes équilibres liquide-gaz, sans réglage sur ces mesures. Le présent
[calcul](bukacek.py) utilise uniquement la bibliothèque standard de Python.
Il n'emploie aucune fugacité de HEOS.

Sur les 28 points, **22 permettent de comparer la teneur et 21 de
reconstruire une température**. Chez Fonseca et von Solms, une teneur
mesurée est inférieure à la prédiction dès la borne basse de 60 °F.
Elle compte dans les écarts de teneur. Aucune température ne lui est
attribuée.

<!-- chiffres:teneur -->
| Teneur à T et P mesurées | Hors domaine | Comparaisons | Biais relatif | Erreur absolue relative moyenne | Maximum absolu relatif |
|---|---:|---:|---:|---:|---:|
| Frost et al. | 6 | 16 | −11,03 % | 15,85 % | 30,07 % |
| Fonseca et von Solms | 0 | 6 | +42,86 % | 42,86 % | 69,86 % |
<!-- fin:teneur -->

<!-- chiffres:temperature -->
| Température à y et P mesurées | Racines encadrées | Biais (K) | Erreur absolue moyenne (K) | Maximum absolu (K) | Effet maximal de la base sèche (K) |
|---|---:|---:|---:|---:|---:|
| Frost et al. | 16 sur 16 | +2,695 | 3,632 | 8,269 | 0,085 |
| Fonseca et von Solms | 5 sur 6 | −5,735 | 5,735 | 7,765 | 0,016 |
<!-- fin:temperature -->

Les [agrégats](resultats.json) utilisent le sens calcul moins mesure,
avec la mesure au dénominateur des écarts relatifs. La variante sur
base sèche déplace les 21 températures de moins de 0,086 K. Ce choix
d'unité et de base ne suffit donc pas à expliquer les écarts observés.

## Comparaison sur les mêmes mesures

Après examen des résultats séparés, le [calcul apparié](apparie.py)
reprend uniquement les triplets T, P, y pour lesquels les deux méthodes
renvoient une température. Cette comparaison exploratoire conserve toutes
les exclusions dans le [relevé](apparie.json). Six températures sont hors
domaine et une inversion Bukacek n'est pas encadrée.

<!-- chiffres:apparie -->
| Publication | Paires | Écart moyen absolu Bukacek (K) | HEOS (K) | Plus proche avec Bukacek | Plus proche avec HEOS | Égalités |
|---|---:|---:|---:|---:|---:|---:|
| Frost et al. | 16 | 3,632 | 3,634 | 7 | 9 | 0 |
| Fonseca et von Solms | 5 | 5,735 | 7,727 | 5 | 0 | 0 |
<!-- fin:apparie -->

Sur les 16 points Frost, les écarts moyens absolus diffèrent de moins de
0,002 K. Les biais diffèrent davantage, +2,695 K pour Bukacek contre
−0,457 K pour HEOS. Chez Fonseca et von Solms, Bukacek se rapproche
plus souvent des observations sur les cinq cas communs. La sixième
température reste calculable avec HEOS. Son exclusion modifie l'écart
moyen absolu de HEOS de 8,693 K sur six cas à 7,727 K sur cinq.

Il s'agit de reconstitutions d'équilibres publiés, sans mesure directe
de rosée par refroidissement ni propagation des incertitudes. Les deux
articles ont un auteur commun. Ces essais n'établissent ni la première
phase qui apparaît, ni une précision garantie pour le gaz de réseau.

## Formule, domaine et conventions

[Carroll, GPA 2002, partie 1, équations 5 et 6](https://dexprodehy.com/wp-content/uploads/2021/06/Water-Content-of-Acid-Sour-Gas-2002.pdf#page=9)
rapporte cette forme de Bukacek pour les gaz naturels non acides entre 60 et
460 °F et entre 15 et 10 000 psia. On conserve les constantes publiées,
y compris 459,6. La température t est en °F et les deux pressions absolues
sont exprimées dans la même unité. W s'exprime en livres d'eau par million
de pieds cubes standard de gaz.

```text
t = 32 + 1,8 (T[K] − 273,15)
W = 47 484 pₛₐₜ(T)/P + 10^(6,69449 − 3 083,87/(459,6 + t))
```

La pression de vapeur de l'eau pure vient de
[l'IAPWS SR1-86(1992), équation 1](https://iapws.org/public/documents/6dGkr/Supp-sat.pdf#page=3).
L'inversion à pression constante s'arrête à 340 K comme dans l'essai HEOS.
Les deux termes de W croissent avec T sur cette plage. Le programme exige
une cible encadrée, effectue 40 dichotomies et vérifie que le résidu
relatif sur W reste inférieur à 10⁻¹⁰.

**Convention principale.** Pour y fraction molaire d'eau dans la phase
gazeuse humide, on convertit la mesure en W = 47 484 y, selon la conversion
utilisée par [Carroll, équation 1](https://dexprodehy.com/wp-content/uploads/2021/06/Water-Content-of-Acid-Sour-Gas-2002.pdf#page=7).
C'est une convention de calcul. ThermoML fournit y et ne mesure aucune
masse d'eau par volume standard.

**Sensibilité à une base strictement sèche.** [Emms, British Gas, §5.1](https://nfogm.no/wp-content/uploads/2019/02/1994-01-Use-of-Calculated-Density-on-Offshore-High-Pressure-Wet-Gas-Metering-System-Emms-British-Gas-plc.pdf#page=6)
donne 60 °F et 14,7 psia pour la base de Bukacek. Pour ce seul contrôle,
on suppose que le volume à ces conditions compte exclusivement le méthane
sec idéal. La [référence GazFlow](../../../../model/00-conventions.md)
est à 273,15 K et 101 325 Pa. Avec Z = 1 aux deux références, les
[conversions NIST](https://www.nist.gov/pml/special-publication-811/nist-guide-si-appendix-b-conversion-factors/nist-guide-si-appendix-b8)
et les [constantes M et R de l'essai précédent](../README.md) donnent

```text
S = M × 101 325 / (R × 273,15)
w = S y / (1 − y)                            en mg par m³ normal sec
F = (0,45359237 / 0,3048³) × (101 325 / Pₛ) × (Tₛ / 273,15)
W sec = w / F                                en lb par million de ft³ secs
```

Ici Pₛ et Tₛ sont les conditions standard américaines en Pa et K.
F vaut environ 16,926. Son premier facteur convertit la masse et le volume. Les deux derniers
changent les conditions de référence. Le rapport y/(1 − y) exprime les
moles d'eau par mole de méthane. Cette variante change uniquement la cible
de l'inversion.

## Rejeu

Depuis ce dossier, définir `ROSEE` et télécharger les deux fichiers
[comme pour HEOS](../README.md), hors dépôt. Les empreintes SHA-256
verrouillent les deux archives avant extraction. La jointure Frost reprend
la clé exacte (température, fraction de méthane dans le liquide).
La fraction d'eau sans pression à la ligne 22 ne compte pas parmi les
28 points. Les [tests](test_bukacek.py) contrôlent notamment les trois
pressions du tableau 1 de l'IAPWS. Sans `ROSEE`, seul le rejeu est ignoré.

```sh
set -eu
sha256sum -c protocole.sha256
python3 -B bukacek.py "$ROSEE" > "$ROSEE/bukacek.json"
cmp resultats.json "$ROSEE/bukacek.json"
python3 -B -m unittest -v test_bukacek.py
```

Dans le même répertoire, avec l’environnement CoolProp 8.1.0 de
[l’essai HEOS](../README.md), comparer les deux modèles.

```sh
python3 -B apparie.py "$ROSEE" > "$ROSEE/apparie.json"
diff -u apparie.json "$ROSEE/apparie.json"
```
