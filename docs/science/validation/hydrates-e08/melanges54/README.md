# R23 · Dissociation des hydrates de CH₄ et CO₂ à deux tailles de cages

**Une partie de l'erreur de mélange se corrige, mais le gain ne se
généralise pas.** À 280,3 K, pour les mêmes pressions pures mesurées,
le biais sur les 29 mélanges d'Ohgaki passe de +343 à +68 kPa.
Le calcul direct améliore aussi la moyenne chez Servio. Il la dégrade
chez Seo et chez Unruh. Le [diagnostic E08](../../../model/hydrates-e08.md)
continue de rendre l'eau et les hydrates indéterminés pour les mélanges.

[Protocole](protocole.md) · [Calcul expérimental](../../../../../scripts/hydrates-e08/mixture.py) ·
[Comparaison](confrontation.py) · [Résultats SRD 156](resultats.json) ·
[Confirmation](confirmation.md) · [Tests](test_cages.py)

## Comparaison par publication

On fixe la fraction de CO₂ dans le gaz **à l'équilibre** sur base sèche.
Le calcul en pression utilise la température mesurée. Le calcul inverse
utilise la pression mesurée. Les deux erreurs décrivent le même essai.
Le biais est la moyenne des écarts calcul moins mesure. Les autres colonnes
d'erreur donnent les moyennes des valeurs absolues, avec pourcentage
rapporté à chaque pression mesurée. Aucune ligne n'a servi au réglage
des paramètres du calcul GazFlow.

| Expérience | Mélanges retenus | Calcul | Biais en p (kPa) | Erreur en p (kPa) | Erreur en p (%) | Erreur en T (K) | Maximum absolu en T (K) |
|---|---:|---|---:|---:|---:|---:|---:|
| Ohgaki | 29/29 | Harmonique | +162,56 | 173,28 | 4,40 | 0,361 | 0,663 |
| | | Deux cages | −4,28 | 19,21 | 0,47 | 0,042 | 0,104 |
| | | Deux cages sur Holder | −86,49 | 93,01 | 2,14 | 0,195 | 0,426 |
| Seo | 14/19 | Harmonique | +49,70 | 71,97 | 2,38 | 0,189 | 0,457 |
| | | Deux cages | −60,84 | 86,45 | 2,82 | 0,250 | 0,556 |
| | | Deux cages sur Holder | −122,48 | 124,37 | 3,97 | 0,337 (13) | 0,603 |
| Servio | 14/17 | Harmonique | +116,79 | 170,64 | 5,86 | 0,470 | 0,849 |
| | | Deux cages | +43,10 | 124,58 | 4,37 | 0,402 | 1,046 |
| | | Deux cages sur Holder | −44,75 | 129,88 | 5,06 | 0,431 | 0,806 |
| Unruh | 12/17 | Harmonique | −255,82 | 255,82 | 7,43 | 0,639 | 1,380 |
| | | Deux cages | −426,74 | 426,74 | 11,84 | 1,138 (11) | 1,617 |
| | | Deux cages sur Holder | −463,72 | 463,72 | 12,79 | 1,201 (11) | 1,872 |

Sur les 69 mélanges retenus, toutes les racines en pression existent.
Les effectifs réduits en température figurent entre parenthèses. À la
ligne 5 d'Unruh, 5 171 kPa ne donne aucune température encadrée pour les
deux variantes à deux cages. Même situation pour la ligne 24 de Seo
à 5 000 kPa avec la variante sur Holder. Les moyennes en T ne comparent
donc pas toujours les mêmes points. Chez Servio, malgré l'amélioration
de la moyenne du calcul direct, le maximum passe de 0,849 à 1,046 K.

### Distinguer les erreurs des gaz purs de l'effet du mélange

L'[essai antérieur](../melanges50/README.md) utilise les pressions
pures de Holder et la moyenne harmonique pondérée de Lipenkov et Istomin.
La variante « deux cages sur Holder » conserve les mêmes pressions pures
et change la façon de combiner les espèces. Sur les quatre publications,
le gain de cette variante en pression ne se retrouve que chez Ohgaki et
Servio.

Sur l'isotherme d'Ohgaki, on peut aussi imposer les deux pressions
**mesurées** (5 460 et 3 040 kPa pour CH₄ et CO₂). Le biais de +68,06 kPa
avec deux cages reste positif pour chacune des 29 lignes, contre
+343,23 kPa avec la règle harmonique. En perturbant chaque pression de
±5 kPa et la fraction de CO₂ de ±0,01 à température commune exacte, les
16 coins par mélange restent du côté positif pour 27 lignes contre 29.
Ce balayage ne borne pas les points intérieurs. Le biais direct de
−4,28 kPa masque donc encore une compensation. Dans ce calcul direct,
les pressions du CH₄ et du CO₂ purs s'écartent des mesures de −97,32
et −56,23 kPa.

Pour reproduire la ligne 30 depuis la racine du dépôt, prendre 6,5 %
molaires de CO₂ dans le gaz à l'équilibre. La mesure vaut 4 990 kPa.
Le calcul passe de 4 966,70 kPa à 5 055,29 kPa lorsqu'on impose les
deux témoins purs. Le signe de l'écart s'inverse donc sur cette ligne.

```sh
PYTHONPATH=scripts/hydrates-e08 python3 -B - <<'PY'
from mixture import pressure
print(pressure(280.3, 0.065))
print(pressure(280.3, 0.065, anchors=(5460, 3040)))
PY
```

## Sources et incompatibilité entre essais

L'extraction contrôle les deux [archives NIST SRD 156](../README.md#provenance)
et retient tous les jeux à trois composants (eau, CH₄, CO₂) et trois
phases (aqueuse, gazeuse et hydrate). La fenêtre de
273,49 K inclus à 283 K exclu reprend celle de l'essai antérieur, demi-largeurs
archivées comprises lorsqu'elles existent. L'examen des mesures a
précédé le protocole de cette première comparaison.

* Jeux 10 et 337, [Ohgaki et al. et Seo et Lee](../melanges50/README.md).
  Les neuf lignes pures sont traitées à part. Les 16 doublons du jeu 970
  sont vérifiés puis retirés du décompte.
* Jeu 425, [Unruh et Katz, 1949](https://doi.org/10.2118/949983-G).
  Les 17 lignes indiquent la fraction gazeuse de CO₂. Les demi-largeurs
  de pression et de température manquent. Seuls les nominaux sont
  comparés. Les lignes 6, 12 et 15 à 17 dépassent la fenêtre.
* Jeux 547 et 548, [Servio et al., 1999](https://doi.org/10.1016/S0378-3812%2899%2900084-9).
  On utilise uniquement les essais sans néohexane. La fraction gazeuse
  publiée est celle de CH₄, convertie par complément. Les quatre lignes
  du jeu 547 et les lignes 2 à 11 du jeu 548 entrent dans la fenêtre.
  La [méthode et le tableau 1](https://www.academia.edu/14300205/Gas_hydrate_phase_equilibrium_in_the_system_methane_carbon_dioxide_neohexane_and_water)
  indiquent également un essai à 279,7 K et 3,351 MPa sans composition
  mesurée, absent de ces deux jeux. La précision annoncée est de 0,1 K
  et de moins de 0,25 % de la plage de 14 000 kPa, soit 35 kPa.
  La valeur numérique de 0,25 du champ de pression NIST ne justifie donc
  pas de conclure à une précision de 0,25 kPa. La comparaison des moyennes
  utilise les pressions nominales.

Un contrôle supplémentaire après calcul met en évidence une limite
indépendante des constantes du modèle. Supposons que la pression de
dissociation augmente avec la température et diminue avec la fraction
gazeuse de CO₂. Chez Unruh (425, ligne 2), 278,9 K et 53,9 % de CO₂
devraient conduire à une pression inférieure à celle de Servio (548,
ligne 9), à 279,5 K et 49,98 % de CO₂. On observe respectivement 3 461
et 3 301 kPa. En perturbant les deux expériences de ±0,10 K, ±0,01 en
fraction et ±35 kPa, l'ordre en T et en composition reste strict et
l'inversion en pression atteint encore au moins **90 kPa**. Ces
perturbations sont hypothétiques. L'inversion ne désigne aucune mesure
comme erronée et ne suffit pas à établir la monotonie physique.

## Confirmation sur une cinquième publication

Le [tableau 6.1 du chapitre 6 de Kastanidis](https://dspace.lib.ntua.gr/xmlui/bitstream/handle/123456789/62540/Kastanidis%20PhD%20Thesis.pdf?sequence=1#page=130)
distingue la composition d'alimentation de celle du gaz après mise en
équilibre. Les valeurs du tableau ont été lues après enregistrement de
l'[empreinte du modèle](confirmation.sha256). Les 15 lignes sont
[transcrites dans l'ordre](confirmation.py). Les lignes 1, 2 et 5
dépassent la fenêtre en température. Les 12 autres, à 9,79 à 21,18 %
de CO₂ dans le gaz, donnent chacune les trois racines en pression et en
température. Avec ces essais, le nombre de mélanges comparés passe de
69 à 81 sur 97 observés, sans cumul des erreurs entre publications.

| Calcul | Erreur absolue moyenne en p (kPa) | Erreur relative absolue moyenne (%) | Erreur absolue moyenne en T (K) | Maximum absolu en T (K) | Erreur absolue moyenne en p avec l'alimentation (kPa) |
|---|---:|---:|---:|---:|---:|
| Harmonique | 294,04 | 8,57 | 0,776 | 1,312 | 499,09 |
| Deux cages | 258,85 | 7,13 | 0,716 | 1,064 | 548,04 |
| Deux cages sur Holder | 435,32 | 12,33 | 1,159 | 1,577 | 671,89 |

Les [résultats détaillés](confirmation.json) montrent que les trois
méthodes sous-estiment les 12 pressions nominales. Pour le calcul direct,
les 96 coins obtenus en perturbant les trois grandeurs d'une incertitude
type publiée (±0,1 K, ±20 kPa et ±0,005 en fraction) restent sous la
mesure d'au moins 90,21 kPa. Cette sensibilité supplémentaire ne constitue
ni un intervalle de confiance ni un test d'indépendance statistique.

À la ligne 15, les 25,51 % de CO₂ déduits de l'alimentation diffèrent
nettement des 9,79 % dans la vapeur. Substituer l'alimentation aux
12 compositions d'équilibre fait plus que doubler l'erreur moyenne en
pression du calcul direct. Il n'est donc pas justifié d'alimenter cette
fonction avec une composition transportée en conduite sans résoudre le
partage entre les phases. L'absence de recouvrement des mesures avec les
sources historiques des corrélations n'a pas été établie.

Un test distinct soumet les 97 compositions à E08 avec leurs pressions
et températures nominales, des demi-largeurs fictives communes de 35 kPa
et 0,10 K et une rosée synthétique de 283,8 ± 0,1 K à pression locale.
Pour chacune, le motif attendu reste `unsupported_composition`. Ce test
vérifie la priorité du refus de composition, y compris pour les lignes
hors fenêtre. Il ne valide aucune mesure d'humidité.

## Calcul thermodynamique

Le calcul direct reprend les équations 2 à 4 et 9 à 12 ainsi que les
tableaux 1 et 4 de [Khan et al., 2020](https://doi.org/10.1007/s13202-020-00998-y),
avec une approximation différente pour la phase aqueuse. Il impose la
[structure I](https://doi.org/10.1021/ie504008h), deux petites cages
et six grandes pour 46 molécules d'eau. Une cage ne contient au plus
qu'une molécule invitée. Le résidu sans dimension est la différence
entre les deux expressions suivantes, chacune divisée par RT.

```text
H = [ln(1 + Σ Cs,i fi) + 3 ln(1 + Σ Cl,i fi)] / 23
W = [1264/T₀ − ∫(Δh/T²)dT + 0,0046 p/T] / R − ln(aw)
Δh = −4622 − 38,13 (T−T₀) + 0,141 (T−T₀)²/2
```

L'intégrale va de T₀ = 273,15 K à T et s'évalue analytiquement.
Les valeurs étoilées du tableau 4 sont utilisées en unités SI, avec
4,6 cm³/mol convertis pour p en kPa. Les constantes de Langmuir s'écrivent
C = A exp(B/T)/(101,325 T) en kPa⁻¹ avec A en K/atm. L'exposant impose
B en kelvins malgré l'en-tête imprimé en K⁻¹. La variante normalisée
remplace uniquement chaque constante de grande cage par
[exp((23 Wᵢ − ln(1 + Cs,i fᵢ))/3) − 1]/fᵢ à l'état pur de référence.
C'est une contrainte algébrique, sans mesure d'occupation de cage.

Les fugacités fᵢ = yᵢ φᵢ p suivent [Peng et Robinson](https://trc.nist.gov/TDE/Help/TDE103b/Model_Fitting_Control_Center/Activity_Coefficient_Model_Fitting/BinaryEOS-Peng-Robinson.htm).
Les points critiques et facteurs acentriques arrondis proviennent de
CoolProp pour le [méthane](https://coolprop.org/fluid_properties/fluids/Methane.html)
et le [CO₂](https://coolprop.org/fluid_properties/fluids/CarbonDioxide.html).
L'interaction binaire est fixée à [0,0919, tableau 18 de DWSIM](https://dwsim.org/help/main/263-specialized-models-property-packages.html).
On impose la racine vapeur, la plus grande racine avec Z supérieur
à 0,5. Ce filtre numérique ne garantit pas la stabilité de la phase.

L'eau liquide est assimilée à une solution idéale de fraction molaire
aw = 1/(1 + 0,0180153 Σ kᵢ fᵢ/100). Le diviseur 100 convertit les kPa
en bar. Les lois de Henry en mol/(kg bar) utilisent les entrées Q avec
dépendance thermique sur 273 à 303 K du NIST pour le
[CH₄](https://webbook.nist.gov/cgi/cbook.cgi?ID=C74828&Mask=10) et le
[CO₂](https://webbook.nist.gov/cgi/cbook.cgi?ID=C124389&Mask=10).
Cette approximation de dilution néglige les corrections de pression
des constantes de Henry, les coefficients d'activité et la vapeur d'eau
dans le bilan du gaz. Il n'y a ni calcul du partage à partir d'une
alimentation, ni recherche d'autres structures d'hydrates.

On cherche le premier changement de signe de H − W de 1 à 8 MPa par
pas de 100 kPa, en exigeant une croissance aux points parcourus, puis
40 dichotomies et un résidu absolu inférieur à 10⁻¹¹. L'inversion en
température utilise 36 dichotomies et vérifie l'ordre des pressions à
chaque pas. Les tests comparent les fugacités aux dérivées numériques
de l'énergie libre de Helmholtz résiduelle et l'intégrale à une
quadrature. Ces contrôles numériques ne qualifient ni les hypothèses
physiques ni l'emploi en conduite.

## Reproduction

Depuis la racine, en Python 3.10 ou plus récent, bibliothèque standard,
dans le [budget CPU partagé](../../../../plans/plan-implementation-simone.md#calcul-multicœur-et-vectorisation).
La confirmation se rejoue sans les archives. La comparaison NIST complète
nécessite l'[acquisition des deux fichiers](../README.md#reproduction).
Le JSON arrondit les résultats à six décimales après calcul des statistiques.

```sh
set -eu
D=docs/science/validation/hydrates-e08/melanges54
(cd "$D" && sha256sum -c protocole.sha256 confirmation.sha256)
python3 -B "$D/confirmation.py" | cmp - "$D/confirmation.json"
export E08_CACHE="$PWD/scripts/hydrates-e08/.cache"
python3 -B "$D/confrontation.py" "$E08_CACHE" | cmp - "$D/resultats.json"
python3 -B -m unittest discover -s "$D" -v
```

Ce calcul ne fournit ni point de rosée local, ni bilan d'eau, ni seuil
de conduite. Les [écarts de rosée](../rosee42/README.md) et les exclusions
du diagnostic méthane pur restent en vigueur.
