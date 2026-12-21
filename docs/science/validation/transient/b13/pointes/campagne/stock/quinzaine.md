# Que se passe-t-il après la première semaine ?

La [première semaine](grilles.md#une-semaine-continue) se termine avec un
déficit de 342 kg. Répéter ses commandes le porte à **724 tonnes dès le
lendemain**. Une même masse totale en fin de semaine peut correspondre à
des répartitions du gaz et des pressions très différentes dans les conduites.

## Expérience

Sur GasLib-135, les 99 demandes, les 29 stations en dérivation et la
pression de référence de 53 bar absolus sont conservées. Chaque trajectoire
part du même équilibre et couvre quatorze jours sans réinitialisation.
On conserve les [seuils de la première semaine](pilotage/README.md).
La masse à chaque minuit doit rester dans une bande de ±2 619 kg
autour de la valeur initiale. On vérifie séparément le service, le bilan
massique numérique, les marges nodales, les bornes des conduites et les
stations. Les seuils de cette expérience ne sont pas des consignes de terrain.

Le [générateur](quinzaine.py) compare trois façons de déterminer le
supplément maximal à 18 h de chacune des quatre sources. La première
répète les sept sommets. La deuxième garde le septième. La troisième
extrapole les trois derniers sommets de la première semaine. Pour des
sommets $a_5,a_6,a_7$, on calcule une seule fois
$r=(a_7-a_6)/(a_6-a_5)$, ici environ 0,54109, puis pour $j=8,\ldots,14$

$$
a_j=a_{j-1}+(a_7-a_6)r^{j-7}.
$$

La règle impose des accroissements positifs décroissants pour ces trois
valeurs de départ. Le sommet passe de 29,630332 kg/s à J7 à 29,789443 kg/s à
J14. Aucun résultat de la deuxième semaine n’entre dans cette loi empirique.
La forme des demandes futures est supposée connue. Ce prolongement temporel
reste une expérience sur le même réseau et le même profil journalier.

## Sensibilité et reprise

Dans une quatrième simulation, la pointe de midi à J8 passe de 10 % à 10,1 %
au-dessus du débit de base pour les 99 sorties. La demande additionnelle
intégrée sur le triangle vaut 34 092,95 kg. La pression de la source libre
reste imposée, son débit peut varier. Le déficit à minuit atteint 26 075 kg.
La demande retrouve le profil initial dès J9. Le stock reste hors cible
jusqu’à J14 sans intervention.

À 192 h, la [replanification](reprise.py) traite les six jours suivants du
calcul sans intervention comme une **projection** à demande prévue. Les
valeurs ne proviennent d’aucune observation future. Les six premiers
coefficients de la [réponse à une impulsion](pilotage/README.md#méthode)
servent à corriger les six sommets par substitution avant dans le même
système triangulaire. Le supplément à J9 passe de 29,744407 à 29,908896 kg/s
par source. Un nouveau calcul non linéaire repart de l’origine. Les 1 248
fins de pas jusqu’à la clôture de J8 incluse doivent être identiques,
champ par champ. La correction ne peut effacer l’échec de J8.

## Résultats et limites

Écarts au stock initial en kg. La marge de pression est la plus petite
distance à une borne nodale parmi les fins de pas des quatorze jours.
La grille principale de 600 s est [resserrée après les changements de pente](grilles.md#contrôler-aussi-les-intervalles).

| Stratégie | J8 (kg) | J9 (kg) | J14 (kg) | Marge (bar) |
|---|---:|---:|---:|---:|
| Répétition de J1 à J7 | −724 403,8 | −793 178,3 | −295 302,2 | 0,06447 |
| Maintien de J7 | −8 589,0 | −17 662,6 | −45 218,9 | 0,06442 |
| Extrapolation | −395,4 | −442,8 | −598,5 | 0,06096 |
| Pointe imprévue, sans reprise | −26 074,6 | −18 451,7 | −5 849,9 | 0,06182 |
| Pointe imprévue, avec reprise | −26 074,6 | −247,2 | −199,6 | 0,06046 |
| Extrapolation, pas de 150 s | −401,3 | −448,7 | −604,6 | 0,06097 |
| Reprise, pas de 150 s | −26 080,5 | −253,2 | −205,7 | 0,06047 |

La [projection sans intervention](quinzaine.json) échoue sept soirs de suite.
Après [correction](reprise.json), les deux grilles retrouvent la cible aux six
clôtures de J9 à J14. Les 1 248 enregistrements jusqu’à J8 inclus sont identiques
entre les deux scénarios à pointe imprévue sur la grille principale. Le
verdict global reste négatif sur les quatorze jours à cause de J8. Sur les
sept trajectoires, l’écart maximal aux débits demandés reste inférieur à
10⁻⁹ kg/s et le défaut de bilan signé cumulé reste inférieur à 0,001 kg
en valeur absolue.

Les deux programmes vérifiés à 150 s comptent chacun 8 064 pas. Aux
2 184 fins de pas communes, l’extrapolation sans incident diffère au plus de
13,066 Pa, 0,002463 kg/s et 6,879 kg. Pour la reprise, les maxima sont de
13,120 Pa, 0,002471 kg/s et 6,880 kg, après arrondi.
Les seuils restent 100 Pa, 0,01 kg/s et 10 kg. Le contrôle à 150 s reprend
les consignes calculées sur la grille principale sans nouvel ajustement.
Les trois autres trajectoires sont des contre-exemples sur la grille principale.

Il s’agit d’un test numérique avec une prévision de demande exacte après
l’incident. L’état à J8 résulte de la simulation. La mesure terrain, la
reprise directe depuis un état estimé et les retards de réception restent
à vérifier. Le contrôle ne couvre ni l’intervalle entre deux pas ni une
configuration avec compression active. Une marge de quelques centièmes de
bar ne suffit pas à établir une réserve d’exploitation.

## Reproduire les calculs

Depuis `back/` dans le [conteneur de la CLI](grilles.md#rejouer-sans-refaire-la-recherche),
utiliser le catalogue public et le document réseau
[`net135.json`](../cli.md#reproduire-sur-une-installation-locale)
du même catalogue, placé ici dans `/cli`. Prévoir au moins 1,5 Go libres
pour les sorties et plusieurs minutes de calcul. Le répertoire est neuf
pour chaque série.

```sh
set -eu
d=../docs/science/validation/transient/b13/pointes/campagne/stock
out=$(mktemp -d)
python3 -B "$d/quinzaine.py" dat "$out"
for essai in cycle600 maintien600 prevision600 prevision150 prevision_ecart600
do
  target/release/gazflow-back run "$out/$essai-in.json" > "$out/$essai-out.json"
done
python3 -B "$d/quinzaine.py" dat "$out" --audit /cli/net135.json
python3 -B "$d/reprise.py" dat "$out"
for essai in reprise600 reprise150
do
  target/release/gazflow-back run "$out/$essai-in.json" > "$out/$essai-out.json"
done
python3 -B "$d/reprise.py" dat "$out" --audit /cli/net135.json
python3 -B -m unittest discover -s "$d"
```

Les tests unitaires relisent les preuves du dépôt. Les deux commandes
`--audit` contrôlent les trajectoires locales. Les identifiants de calcul
peuvent modifier les empreintes des fichiers de sortie.

## Ouvrir les quatorze jours dans le navigateur

Le résultat complet `reprise600-out.json` occupe 100 589 943 octets,
au-delà de la limite de lecture de 64 Mio. Avec les fichiers du même
répertoire de reproduction, demander une seconde simulation. Elle publie
les heures et les six instants de raffinement suivant les changements de
pente à 0, 12 et 18 h de chaque jour.

```sh
python3 -B "$d/lecture.py" "$out"
target/release/gazflow-back run "$out/lecture-in.json" > "$out/lecture-out.json"
python3 -B "$d/lecture.py" "$out" --check
```

Le [contrôle](lecture.py) compare les 588 états publiés aux mêmes dates
sur les 2 184 pas de la référence. Les deux simulations acceptent 2 184 pas.
Le résultat de lecture occupe 27 109 429 octets sur ce passage. Le bilan
des limites de pression reste identique et les deux défauts cumulés de
masse restent sous 0,001 kg. Les maxima absolus des différences sont
1,12 × 10⁻⁷ Pa, 2,02 × 10⁻¹¹ kg/s et 1,11 × 10⁻⁶ kg, arrondis par excès.
Le calendrier change l’empreinte des conditions aux limites. Conserver
la référence complète pour tout audit pas à pas.

Dans **Lire les résultats**, ouvrir `lecture-out.json` et entrer `2619` kg
comme tolérance au stock d’ouverture. Vérifier la sortie de bande à J8 puis
le retour à J9. Le résultat porte sur les quatorze échéances de 24 h.

![Lecture du bilan de stock dans GazFlow](../../../../../../../assets/stock-336h.png)
