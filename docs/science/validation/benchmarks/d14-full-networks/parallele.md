# D14 · Un ou deux fils sur la version avec densité affinée

La [comparaison précédente](optimisation-600bb6e.md) utilisait deux
versions du moteur à deux fils. Ici, un seul binaire inclut le
[raffinement GERG](../../cases/gerg-nist-grid/README.md). Seul le nombre
de fils Rayon change. Les mesures sur poste partagé ne permettent pas
d’attribuer un gain ou une perte à la correction de densité.

<!-- chiffres:fils -->
| Fils | Simulation médiane (s) | 95e centile (s) | Processus médian (s) | CPU médian (s) | Pic résident médian (Mio) | Sous 2 s |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 16,935 | 18,605 | 17,835 | 17,870 | 571,832 | 0/20 |
| 2 | 11,150 | 11,704 | 12,061 | 19,241 | 571,621 | 0/20 |
<!-- fin:fils -->

La médiane à un fil divisée par celle à deux fils vaut **1,519**.
Le deuxième fil réduit le temps de simulation dans les vingt paires.
Le temps CPU cumule le travail des fils du processus. Le pic résident
est mesuré sur le processus entier. Le 95e centile est la dix-neuvième
des vingt observations triées. La cible de 2 s porte sur la simulation.
Aucun chronométrage de SIMONE ne figure dans cet essai.

## Charge et contrôles

Le [relevé compact](parallele.json) identifie le binaire, les entrées, les
échantillons et l’état terminal. Le [lecteur](measure_d14.py) contrôle les
42 exécutions, dont deux de chauffe. Chacune couvre 24 h, avec 3 533 cellules,
288 pas, aucun rejet, 1 728 étages et deux factorisations. La nomination
publiée est imposée, les 29 stations sont en dérivation forcée. Le pas
maximal vaut 300 s avec l’estimateur par doublement. Les empreintes et les
diagnostics physiques concordent entre les deux nombres de fils.

Les [comparaisons temporelles](../../transient/b13/README.md) utilisent le
même binaire mais restituent les résultats toutes les heures. Les rapports
avec plafonds de [300 s](horaire-300.json) et de [3 600 s](horaire-3600.json)
acceptent les deux estimateurs face aux références à 150 et 75 s, aux
seuils préétablis. Ils ne mesurent pas les écarts entre deux restitutions.
Ces trajectoires ne couvrent ni les changements de mode ni les fronts rapides.

## Écarts entre versions

Les trois fichiers GasLib ont les mêmes empreintes. En revanche, la
[conversion des débits](../../../../../back/crates/gazflow-io/benches/support/full_network.rs)
utilise la densité normale GERG. Elle passe de 0,7174442220849302 à
0,7174442220849301 kg/m³ entre `fe2a512` et la version affinée. Cet écart
d’un rang binaire change les empreintes du réseau et des conditions
converties en unités SI. Celles des sorties diffèrent aussi. Ces deux
versions ne forment donc pas une paire à sorties identiques.

Les [écarts de trajectoire](ecarts-288.json) portent sur les 288 fins
de pas de la variante B13 par doublement à un fil, plafond de 300 s.
Le [lecteur](../../transient/b13/compare_builds.py) vérifie séparément les
quatre trajectoires de chaque campagne. Il compare ensuite, sans
interpolation, les 135 pressions, 170 débits et le stock de chaque pas
du doublement. Les écarts absolus maximaux atteignent 1,65 × 10⁻⁷ Pa
à `sink_30`, 1,19 × 10⁻¹⁰ kg/s à `pipe_140` et 4,17 × 10⁻⁷ kg pour
le stock. Ils incluent les effets combinés des conversions et du calcul.
Leur petitesse sur cette journée calme ne garantit rien sur les bascules
de régime.

## Reproduction

Suivre le [lancement partagé](README.md) à deux CPU sans affinité.
Depuis `back` dans le conteneur, une fois le binaire instrumenté construit
et le relevé de l’hôte monté, exécuter les commandes suivantes.

```sh
D=../docs/science/validation/benchmarks/d14-full-networks
python3 -B "$D/measure_d14.py" run "$D14_BINARY" /results/raw.jsonl --host /results/host.json --pairs 20 > /results/summary.json
python3 -B "$D/compact_scaling.py" /results/raw.jsonl > /results/parallele.json
```

Le [lecteur de réduction](compact_scaling.py) vérifie le journal brut
avant d’extraire les mesures. Rejouer séparément les quatre trajectoires
par plafond selon le protocole B13. Les durées dépendent de la machine
et des travaux concurrents.

Pour comparer les deux conversions après les essais B13, passer dans
l’ordre le dossier `step300` du binaire de `fe2a512` et celui de cette
version. Les empreintes des programmes sont indiquées dans le rapport.

```sh
python3 -B "$D/../../transient/b13/compare_builds.py" /base/step300 /results/step300
```
