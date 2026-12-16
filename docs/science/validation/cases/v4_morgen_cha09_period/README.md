# Conduite longue Cha09, profil de 24 h

Référence numérique V4 produite par morgen 1.2, modèle complet `ode_end` et intégrateur `imex1`.

La conduite horizontale mesure 363 km, son diamètre intérieur est de 1,422 m et sa rugosité de 0,01 mm. L'entrée reste à 84 bar absolus. La sortie prélève successivement 463,33, 540,55, 386,11 et 463,33 kg/s aux heures 0, 6, 12 et 18. Chaque consigne prend effet à l'instant indiqué et est tenue jusqu'au changement suivant. Les données proviennent de `networks/Cha09.net` et `networks/Cha09/period.ini` dans l'archive de morgen 1.2. Le test distribué `tests/sim_Cha09.m` emploie un pas de 20 s. [Archive et code de morgen 1.2](https://zenodo.org/records/7157808)

Himpe et al. reprennent la géométrie de Chaczykowski et décrivent le cas périodique avec un pas de 20 s et 908 états. Leur texte mentionne un prélèvement initial d'environ 46,3 kg/s, tandis que le fichier `period.ini` distribué contient `463.33`. Cette fiche fixe le profil de l'archive. [Himpe et al., §6.2](https://link.springer.com/article/10.1186/s13362-021-00109-4) · [Chaczykowski, 2009](https://doi.org/10.1016/j.cherd.2009.06.008)

## Fermetures et résultats

Le calcul est isotherme à 276,25 K et utilise le gaz idéal avec une constante spécifique de 530 J/(kg·K). Le facteur de Darcy est celui de `friction_nikuradse.m`, soit `λ = [2 log₁₀(3,71 D/k)]⁻²`. La conduite horizontale annule la contribution de la pesanteur. Le calcul stationnaire de morgen emploie les réglages de convergence distribués et atteint un résidu de `1,55676e-7`. Le calcul transitoire utilise le CFL distribué de 0,5 et la vitesse maximale de maillage de 20 m/s. La sortie est échantillonnée toutes les 60 s et restitue la pression absolue en b et le débit massique injecté en a. Les deux autres données de frontière sont imposées dans `case.json`. [Code des modèles et solveurs](https://zenodo.org/records/7157808)

`oracle.json` contient 1 441 instants de 0 à 86 400 s. Au pas de 20 s, la pression calculée en b va de 62,3973 à 72,2668 bar absolus et le débit calculé en a de 408,5231 à 523,9116 kg/s. Les sorties aux pas de 20 et 5 s diffèrent au maximum de 0,01177 bar (0,01660 %) et de 0,4193 kg/s (0,08838 %) aux 4 321 instants communs, les pourcentages étant rapportés à la solution à 5 s. Pour les pas de 20 et 10 s, ces maxima sont de 0,00784 bar (0,01106 %) et 0,2786 kg/s (0,05865 %). Le raffinement par défaut agit à la fois sur le pas de temps et le maillage. Le contrat fixe un seuil relatif de 1 % pour les 16 comparaisons.

## Rejeu GazFlow

Le noyau L6 applique la boîte Euler isotherme, sans le terme convectif, sur 454
mailles de 799,56 m au plus et 4 320 pas de 20 s. Il termine chaque intervalle
au point de rupture avec la consigne à gauche, puis applique la nouvelle
consigne au pas suivant. Sur les 16 comparaisons de la matrice, l'écart maximal
est de 0,5674 % en pression de sortie et 0,0466 % en débit injecté. Le calcul
réutilise les facteurs de Newton sur chaque plateau. Le rejeu B05 à `af5fb53`
compte quatre factorisations numériques, contre trois dans le relevé
historique, et un défaut de masse global cumulé signé de −6,820898e−9 kg.
Le résultat provient de la comparaison des sorties des deux discrétisations
sur les mêmes fermetures et le même scénario. [Compte rendu B05](../../transient/b05/README.md#cha09--conduite-longue-de-morgen)
[Rejeu et bilan](../../../../../back/crates/gazflow-core/tests/validation/transient.rs)

```bash
./scripts/validation.sh validation
```

## Incident reproduit au pas de 60 s

[`dt60-case.json`](dt60-case.json) reprend le même profil et les mêmes fermetures au pas initial de 60 s. Morgen converge d'abord en stationnaire (résidu `1,13459e-7`). La pression de sortie devient non positive à 32 100 s et les premières valeurs non finies surviennent à 36 420 s. Le calcul à 60 s reste fini si le taux de prélèvement est tenu à sa valeur initiale. À maillage constant de 152 tronçons (`dt/cfl = 120 s`), `imex1` reste fini pendant 24 h à 20 et 30 s avec le profil périodique, et échoue à 60 s. Au maillage déterminé par les réglages distribués, `imex2` échoue également à 60 s et termine à 20 s. L'échec dépend du pas de temps en présence du profil variable. La stabilité limite du schéma n'est pas établie par ces essais.

```bash
docker build -t gazflow-lv-morgen:1.2 -f back/oracles/morgen/Dockerfile back/oracles
back/oracles/run.sh morgen v4_morgen_cha09_period --generated-on 2026-12-04
docker run --rm --network none --pull never --platform linux/amd64 \
  -v "$PWD/docs/science/validation/cases/v4_morgen_cha09_period:/case:ro" \
  gazflow-lv-morgen:1.2 /case/dt60-case.json --generated-on 2026-12-04
```

La dernière commande sort en erreur et signale les deux instants observés. Les options de la reproduction à maillage constant sont `cfl=0.16666666666666666`, `0.25` et `0.5` aux pas respectifs de 20, 30 et 60 s, passées à `morgen` avec `dt`.
