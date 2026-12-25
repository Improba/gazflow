# Bancs de transitoire isotherme GasLib

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

Le banc reprend les réseaux du lot L4. GasLib-135 suit la nomination
passive employée pour la comparaison pandapipes. GasLib-582 suit le
cas passif du banc L4. GasLib-4197 reprend le scénario admissible
du banc passif à 4 197 nœuds. Les ouvertures et pressions imposées de ces trois
cas restent fixes. Les injections imposées évoluent linéairement
sur 12 h jusqu'à 100,01 % de leur valeur initiale, puis reviennent sur
12 h à la nomination d'origine. Le maillage cible est de 10 km et
l'EOS est la table GERG isotherme à 288,15 K. Le calcul part du
résultat stationnaire sur le même maillage. [Banc et scénarios](../../../../back/crates/gazflow-io/benches/steady_gaslib.rs)

Le contrôleur utilise TR-BDF2 avec comparaison d'un pas à deux
demi-pas, des pas entre 60 et 300 s, une tolérance d'erreur locale
relative de 1e−4 et des tolérances absolues de 1e−6 kg/m³ et 1e−6 kg/s.
Les mesures de temps excluent la construction de la table et le
calcul stationnaire initial. La machine est équipée d'un Intel Core
Ultra 7 155H. Docker utilise Rust 1.88 et le profil `bench`, avec
`RAYON_NUM_THREADS=8` et `OMP_NUM_THREADS=1`.

```bash
docker compose run --rm --no-deps -T \
  -e GAZFLOW_L6_TRANSIENT_CASE=all -e RAYON_NUM_THREADS=8 -e OMP_NUM_THREADS=1 \
  back cargo bench --locked -p gazflow-io --bench steady_gaslib
```

## Mesure de contrôle après parallélisation

Les trois bancs conservent les nœuds des fichiers GasLib. Sur 135, ils utilisent 141 des 170 éléments publiés. Sur 582, ils utilisent 581 des 609 éléments. Sur 4197, ils utilisent 4 334 des 4 466 éléments. Ces mesures qualifient les scénarios passifs de L4. Le budget D14 des réseaux complets demande un calcul qui conserve également les stations et les régulateurs.

Le binaire optimisé de la révision `2517771` a été rejoué le 4 décembre 2026 avec huit threads Rayon et une limite Docker de huit CPU. D’autres travaux s’exécutaient sur l’hôte. Chaque simulation couvre 24 h avec 288 pas acceptés, aucun rejet et deux factorisations numériques.

| Réseau | Cellules | Temps observé | Cible | Erreur locale normalisée maximale | Dérive cumulée de masse |
|---|---:|---:|---:|---:|---:|
| GasLib-135 | 764 | 6,04 s | 2 s | 0,01935 | +8,38 × 10⁻⁶ kg |
| GasLib-582 | 320 | 9,81 s | 10 s | 0,00214 | −2,01 × 10⁻⁸ kg |
| GasLib-4197 | 3 544 | 105,26 s | 120 s | 0,01111 | −1,33 × 10⁻⁹ kg |

Le banc 135 reste au-dessus de la cible. Une autre mesure sur la même révision a donné 9,44 s sur 135 et 7,80 s sur 582. La marge de 582 dépend donc de la charge de la machine. Le banc affiche les temps et le défaut de conservation pour chaque réseau.

## Analyse du coût

Sur le premier calcul, le pas entier et le demi-pas utilisaient les
mêmes facteurs numériques. Alterner entre 300 et 150 s dépassait
systématiquement le rapport maximal de réemploi de 1,5, produisant
576 factorisations pour 288 pas dans les cas 135 et 582. La séparation
des caches ramène à 2/288 le nombre de factorisations sur ces
trajectoires et sur 4197, soit 0,00695 par pas. Le nombre d'essais
rejetés est nul sur ces trois calculs.

Avant mise en parallèle des boîtes, les temps mesurés après cette
correction et la réparation de la sortie Darcy étaient de 16,57 s,
8,75 s et 106,06 s pour 135, 582 et 4197. Les erreurs locales normalisées
maximales étaient respectivement de 0,01935, 0,00214 et 0,01111.
Un profil CPU de la révision `2517771` sur le banc 135 a recueilli 14 139 échantillons avec gperftools à 250 Hz et huit threads Rayon. En temps CPU inclusif, l’assemblage parallèle représente 46,4 % des échantillons, l’évaluation de la densité seule 17,9 %, la préparation de la structure du système 15,6 % et l’interpolation hydraulique 14,5 %. Ces valeurs se recouvrent lorsque des appels apparaissent dans la même pile. Le tableau des temps ci-dessus vient d’une exécution sans instrumentation.

L'estimateur exécute six étapes implicites pour
chaque pas accepté de TR-BDF2. Chacune reconstruit actuellement
l'assemblage et le rapport d'état. L'assemblage mettait en parallèle
les lignes algébriques seulement. Il évalue désormais aussi les
boîtes en parallèle, puis les disperse dans le même ordre CSC.
Une sentinelle compare chaque débit et pression de la boîte entre
le chemin séquentiel et un groupe de un ou trois fils d'exécution.
[Sentinelle de déterminisme](../../../../back/crates/gazflow-core/tests/transient_network.rs)

Le premier rejeu 4197 a également rencontré une valeur de Darcy de
module non représentable sur une conduite presque à débit nul.
Son produit avec le débit restait régulier et le résidu hydraulique
avait convergé. Le diagnostic optionnel de Darcy est absent lorsque
sa divergence dépasse la capacité de représentation. La pression,
le débit, le nombre de Reynolds et le Mach restent évalués.
[Diagnostic de conduite](../../model/02-pipe.md)
