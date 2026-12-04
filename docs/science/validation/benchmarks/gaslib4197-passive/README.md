# Banc stationnaire passif GasLib-4197

Le banc conserve les 4 197 nœuds et tous les 4 334 éléments passifs du réseau publié, dont 3 537 conduites, 343 raccords courts, 426 vannes et 28 résistances. Les seuls arcs retirés sont les 120 régulateurs et les 12 stations de compression. Leurs 258 nœuds d'extrémité deviennent des ports de coupe autorisés, avec leurs capacités entrantes et sortantes déduites des bornes signées des arcs retirés. Les deux côtés d'une coupe sont des frontières du banc passif. Ce cas synthétique qualifie le solveur passif. Les organes actifs et la faisabilité d'une nomination GasLib complète relèvent d'une autre étude. [Données publiques et version GasLib-4197](https://gaslib.zib.de/data.html)

## Construction des conditions

[`generate_conditions.py`](generate_conditions.py) cherche des composantes dont les plages de pression admettent un profil voisin de l'équilibre hydrostatique. Avec toutes les vannes ouvertes, certaines plages ne se recouvrent pas sur ce profil. Avec toutes les vannes fermées, 83 des 337 composantes sont sans port autorisé. Le générateur part du second graphe et rouvre les vannes qui réunissent des groupes de plages compatibles. Il privilégie les groupes sans port, départage par identifiant et conserve un recouvrement d'au moins 0,01 bar dans la coordonnée de pression réduite. Cette coordonnée utilise le facteur `exp(gz/χ)` avec `χ = 145 000 m²/s²` en approximation de recherche. Le solveur reçoit la pression d'ancrage calculée et évalue ses propres lois GERG. Toutes les vannes restent dans la topologie. Les 152 vannes fermées figurent explicitement dans [`conditions.json`](conditions.json). [Schmidt et al., §2.2.1, figures 11 à 13](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=10)

Chacune des six pertes fixes reste traversée dans le sens déclaré, à 0,12 kg/s au point nominal. Les ouvertures préservent ces coupures du graphe, afin qu'un transfert entre deux frontières autorisées fixe le signe du débit sans renseigner l'état initial. Le générateur ajoute 50 transferts locaux de 0,02 kg/s entre ports ou terminaux compatibles du même groupe sans perte fixe. Il vérifie d'abord les capacités de direction des ports à l'aide d'une conversion conservatrice des volumes standards. La solution fournit 109 injections ou retraits nets non nuls, avec 1,72 kg/s injecté sur l'ensemble du réseau passif. Chaque composante reçoit une seule pression, choisie à un terminal ou à un port de coupe de son groupe. Tous les autres ports désignés reçoivent leurs injections ou retraits, et les nœuds internes hors coupe ont un bilan nul.

Les 63 composantes donnent 3 579 groupes de pression après contraction. Après les 63 ancrages, le système résout 3 516 pressions et 3 564 débits, soit 7 080 inconnues et équations. Les 152 vannes fermées conservent leurs bornes de débit et de différence de pression.

## Contrôles indépendants et mesure

Le banc charge la topologie aux empreintes publiées dans le corpus du projet. Les bornes de débit volumique sont converties avec la masse volumique GERG du gaz de test, méthane pur à 101 325 Pa et 273,15 K. Le vérificateur de banc réévalue séparément les équations des conduites et résistances et rétablit chaque bilan nodal depuis les débits signés. Il résout Colebrook par bissection et recalcule les chutes avec l'EOS de la comparaison. Il contrôle les minima et maxima de pression des nœuds, le plafond des conduites, les bornes de débit des arcs et des terminaux, les capacités et les signes des ports, les orientations des six pertes, ainsi que l'égalité de pression des raccords courts et des vannes ouvertes. Il exige un débit exactement nul aux vannes fermées et contrôle leur différence de pression contre `pressureDifferentialMax`. [Schmidt et al., §2.2.1, fig. 12](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=10)

Les seuils du vérificateur sont 0,1 Pa sur les lois et les bornes de pression et `2e-8 kg/s` sur les bilans et les bornes de débit. Les deux régimes convergent à froid en quatre itérations, sans état antérieur ni signe de perte passé au solveur. Le point voisin amplifie les injections prescrites de 1 % en gardant leurs signes, puis converge à chaud en deux itérations. Les vérifications sont hors chronométrage. Au point froid et au voisin, les pressions vont de 1,417606 à 60,632886 bar absolus, le plus grand écart sur les lois est inférieur à `2,8e-6 Pa` et l'écart de bilan maximal à `1,4e-17 kg/s`. Le point voisin injecte 1,7372 kg/s, et chaque perte fixe porte 0,1212 kg/s.

Le [certificat de rejet du scénario initial](../../diagnostics/gaslib4197-fixed-loss-branches/README.md) reste distinct. Il établit l'incompatibilité des conditions initiales avec une borne publiée et ne conclut pas à une impossibilité de la topologie passive.

Médianes Criterion en millisecondes, avec Rust 1.88 et le processeur local Intel Core Ultra 7 155H. Chaque mesure utilise 10 échantillons, 0,1 s de préchauffage et une cible de collecte de 1 s par régime.

| Configuration Docker | GERG direct froid | GERG direct chaud | GERG table froid | GERG table chaud |
|---|---:|---:|---:|---:|
| 4 fils Rayon, protocole de la CI | 77,456 | 51,240 | 41,675 | 42,833 |
| 8 cœurs physiques, 6 P et 2 E | 76,095 | 42,000 | 46,917 | 36,985 |

La seconde mesure fixe `--cpuset-cpus=0,1,3,6,8,10,12,13` côté Docker et `RAYON_NUM_THREADS=8`. Les deux mesures utilisent `OMP_NUM_THREADS=1`. Criterion rapporte pour le GERG direct à froid des intervalles de confiance à 95 % de 68,607 à 86,413 ms et de 71,776 à 80,099 ms respectivement. Les mesures froides satisfont la cible de 300 ms sur cette machine.

## Reproduction

Depuis la racine du dépôt, après `scripts/fetch-import-corpus.sh`, l'image pandapipes épinglée fournit NetworkX 3.4.2 pour régénérer les données de frontière. Le script ne charge aucun état hydraulique de référence et n'écrit que le fichier neutre de conditions.

```bash
docker build -t gazflow-lv-pandapipes:0.12.0 -f back/oracles/pandapipes/Dockerfile back/oracles
docker run --rm --network none --pull never --entrypoint python \
  -v "${GASLIB_DAT:-$PWD/back/dat}:/gaslib:ro" \
  -v "$PWD/docs/science/validation/benchmarks/gaslib4197-passive:/fixture:ro" \
  gazflow-lv-pandapipes:0.12.0 /fixture/generate_conditions.py /gaslib > /tmp/gaslib4197-conditions.json
cmp /tmp/gaslib4197-conditions.json docs/science/validation/benchmarks/gaslib4197-passive/conditions.json
docker compose run --rm --no-deps -T back cargo test --locked --release -p gazflow-io \
  --test steady_gaslib4197 --test steady_bench_conditions -- --nocapture
docker compose run --rm --no-deps -T -e RAYON_NUM_THREADS=4 -e OMP_NUM_THREADS=1 \
  back cargo bench --locked -p gazflow-io --bench steady_gaslib -- GasLib-4197 --noplot
```
