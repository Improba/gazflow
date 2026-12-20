# Sensibilité des journées de service du 11

Les trois [journées synthétiques](service11.md) satisfont les contrôles
sur les six grilles. Les 18 trajectoires se reproduisent dans un deuxième
processus. Le plus grand écart de pression aux instants communs des deux
grilles extrêmes vaut 13,43 Pa à `entry03`, dix minutes après le début
de la pointe. La plus petite marge mesurée vaut 5 750 Pa sur la variante
avec indisponibilité. Les marges couvrent les points observés, sans
garantie entre deux pas ni sur un autre réseau.

## Décisions

Le [protocole](protocole-maillage11.md) fixe le raffinement et les
[critères B14](check_active_day.py) avant calcul. Le bilan signé est le
cumul des différences entre variation de stock et masse nette aux limites.
La limite absolue reste 10⁻⁷ kg. Le [rapport complet](maillage11.json)
donne les empreintes des commandes et des trajectoires, la contrainte
limitante et la date de chaque écart maximal.

<!-- chiffres:maillage11 -->
| Journée | Pas (s) | Cellules par conduite | Marge minimale (Pa) | Bilan signé (kg) | Décision |
|---|---:|---:|---:|---:|---|
| Nominal | 300 | 28 | 13951,86 | +5,340e-08 | Acceptée |
| Nominal | 150 | 28 | 13950,29 | +4,588e-09 | Acceptée |
| Nominal | 75 | 28 | 13950,12 | +4,102e-08 | Acceptée |
| Nominal | 150 | 56 | 13948,51 | +5,164e-09 | Acceptée |
| Nominal | 75 | 56 | 13948,32 | +3,927e-08 | Acceptée |
| Nominal | 75 | 112 | 13947,87 | +4,057e-08 | Acceptée |
| Pointe | 300 | 28 | 11110,60 | +6,973e-10 | Acceptée |
| Pointe | 150 | 28 | 11110,63 | +4,094e-09 | Acceptée |
| Pointe | 75 | 28 | 11105,36 | +7,319e-08 | Acceptée |
| Pointe | 150 | 56 | 11107,24 | +3,843e-09 | Acceptée |
| Pointe | 75 | 56 | 11101,98 | +7,407e-08 | Acceptée |
| Pointe | 75 | 112 | 11101,13 | +7,407e-08 | Acceptée |
| Indisponibilité | 300 | 28 | 5750,00 | +1,614e-11 | Acceptée |
| Indisponibilité | 150 | 28 | 5750,00 | +7,827e-08 | Acceptée |
| Indisponibilité | 75 | 28 | 5750,00 | -3,274e-09 | Acceptée |
| Indisponibilité | 150 | 56 | 5750,00 | +7,942e-08 | Acceptée |
| Indisponibilité | 75 | 56 | 5750,00 | -4,188e-09 | Acceptée |
| Indisponibilité | 75 | 112 | 5750,00 | -4,228e-09 | Acceptée |
<!-- fin:maillage11 -->

## Ce que change la discrétisation

Écarts maximaux absolus à 288 instants communs entre le calcul de service
(300 s, 28 cellules par conduite) et le plus fin (75 s, 112 cellules).
Le débit est celui de l’entrée de chaque arc, le combustible celui de
chaque station. Les deux indicateurs de stock sont calculés séparément.

<!-- chiffres:ecarts11 -->
| Journée | Pression (Pa) | Débit (kg/s) | Combustible (kg/s) | Stock (kg) | Variation depuis 0 (kg) |
|---|---:|---:|---:|---:|---:|
| Nominal | 3,761 | 0,0000458 | 6,97e-08 | 25,437 | 0,937 |
| Pointe | 13,431 | 0,0318086 | 7,46e-06 | 27,378 | 2,878 |
| Indisponibilité | 5,780 | 0,0133949 | 1,32e-07 | 25,587 | 1,084 |
<!-- fin:ecarts11 -->

Le stock initial est recalculé avec la géométrie discrétisée. Son décalage
explique une partie de l’écart de stock sur la journée. En pointe,
l’écart sur la variation reste inférieur à 2,88 kg alors que l’écart sur
le stock atteint 27,38 kg. Aucun de ces écarts entre grilles ne mesure
une fuite de masse dans une trajectoire.

Les cinq écarts diminuent dans chaque variante quand on affine le temps
à 28 cellules et quand on affine l’espace à 75 s, respectivement aux 288
et 1 152 fins de pas communes. En pointe à 75 s, le maximum sur la
pression passe de 3,474 Pa entre 28 et 56 cellules à 0,869 Pa entre 56 et
112 cellules. Les grilles partagent les mêmes lois de gaz parfait et
de frottement. Ces tendances ne bornent pas l’erreur au réel et ne
qualifient pas les autres jeux de commandes des réseaux 11, 40 et 135.

## Rejeu

Avec le corpus local de [la recette](journee.md), depuis la racine,
exécuter la [sonde](../../../../../back/crates/gazflow-io/tests/support/pointe11.rs)
puis le [comparateur](maillage11.py). Les deux journaux restent hors Git.

```sh
d=docs/science/validation/transient/b14
out="$(mktemp -d)"
for n in 1 2
do
  docker compose run --rm --no-deps -T back cargo test --locked --release -p gazflow-io --test transient_day_active pointe11::speed_support::refine_service_days -- --ignored --exact --nocapture --test-threads=1 2> "$out/mesh$n.log"
done
python3 -B "$d/test_maillage11.py"
python3 -B "$d/maillage11.py" "$out/mesh1.log" "$out/mesh2.log" > "$out/verifie.json"
diff -u "$d/maillage11.json" "$out/verifie.json"
```
