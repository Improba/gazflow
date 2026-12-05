# Mesure D14 sur topologies GasLib complètes

Le banc `d14_full_networks` importe l'intégralité des fichiers GasLib
`.net` et `.cs`. Il contrôle le nombre de nœuds, le nombre d'arcs
par famille et l'identité des objets avant et après conversion des
débits en SI. Lorsqu'une résolution converge, il contrôle aussi la
couverture des pressions, des débits et des stocks de conduite dans le
résultat. [Topologies GasLib](https://gaslib.zib.de/data.html) · [GasLib-135](https://gaslib.zib.de/testData.html)

| Réseau | Nœuds | Conduites | Raccords courts | Vannes | Résistances | Stations | Régulateurs | Total des arcs |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| GasLib-135 | 135 | 141 | 0 | 0 | 0 | 29 | 0 | 170 |
| GasLib-582 | 582 | 278 | 269 | 26 | 8 | 5 | 23 | 609 |
| GasLib-4197 | 4 197 | 3 537 | 343 | 426 | 28 | 12 | 120 | 4 466 |

Les débits du scénario `published` viennent des nominations `.scn`
présentes dans le corpus épinglé. Les cas 582 et 4197 utilisent
`nomination_mild_618.scn` et `nomination_hot_2476.scn`. Une valeur fixe est conservée. Le
milieu est retenu lorsque la nomination fournit une fourchette de
débit. Le débit de la source choisie comme référence de pression
reste une inconnue de la simulation. Les débits volumiques sont
convertis à 101 325 Pa et 273,15 K avec la masse volumique de méthane
pur calculée par GERG-2008. Ce choix explicite fournit une convention
commune aux trois réseaux. Dans `synthetic`, les sorties actives
soutirent chacune 0,02 kg/s et les pressions de référence sont choisies
selon la même règle.

Les commandes sont fournies explicitement. Les stations disposant
d'un by-pass interne sont placées en by-pass, sauf pour la variante
GasLib-582. Les détendeurs en service utilisent leur consigne importée
lorsqu'elle existe. Les autres sont placés en by-pass s'il est déclaré,
ou reçoivent une consigne aval calculée à partir des données ou valeurs
déclarées dans le banc. GasLib-582 emploie les coupures de la
contre-épreuve A-H1, une pression de référence sur `source_14` et les
cinq stations en service à 55 bar absolus. La fermeture d'un organe est
une commande et conserve son arc dans le réseau. Les cartes de
commandes et les empreintes des fichiers et des conditions sont
imprimées par le banc. [Conditions de la contre-épreuve 582](../../diagnostics/compressor-bypass-582/README.md)

Le stationnaire rapporte la médiane de cinq résolutions à froid.
L'import et la construction de la table GERG sont hors chronométrage.
L'étude thermique et de qualité utilise deux recettes, ainsi que des
températures d'injection et de sol déclarées. Le transitoire utilise
TR-BDF2 avec pas contrôlé de 60 à 300 s, mailles d'au plus 2 km, et une
rampe symétrique augmentant les soutirages de 0,01 % à mi-journée. La
durée du calcul stationnaire initial est donnée séparément. N−1
parcourt le catalogue complet du noyau à commandes figées et réemploie
l'état nominal lorsqu'il est disponible. La publication distingue
l'achèvement de la campagne, ses diagnostics et le respect du budget.
NoVa conserve son verdict et les diagnostics d'IPOPT.

## Reproduction

Préparer les données avec `scripts/fetch-import-corpus.sh`. Le
conteneur CI utilisé pour les mesures inclut Rust 1.88 et IPOPT 3.11.9.
Cette commande épingle six cœurs Performance et deux cœurs Efficient
de la machine de mesure, un Intel Core Ultra 7 155H. Adapter la liste
des CPU à la topologie de la machine utilisée.

```bash
docker run --rm --network host --cpuset-cpus=0,1,3,6,8,10,12,13 \
  -e CARGO_HOME=/usr/local/cargo -e CARGO_BUILD_JOBS=8 \
  -e RAYON_NUM_THREADS=8 -e OMP_NUM_THREADS=1 \
  -e GAZFLOW_D14_SCENARIO=published -e GAZFLOW_D14_STUDY=all \
  -v "$PWD/back:/app" -v "$PWD/docs:/docs:ro" \
  -v "${GASLIB_DAT:-$PWD/back/dat}:/app/dat:ro" \
  -v gazflow-ipopt-cargo:/usr/local/cargo/registry \
  -v gazflow-noyau-l7a-target:/app/target \
  -w /app gazflow-noyau-ci:1.88 \
  cargo bench --offline --locked -p gazflow-io --features nlp-ipopt --bench d14_full_networks
```

`GAZFLOW_D14_DATASET` peut sélectionner un réseau et
`GAZFLOW_D14_STUDY` une étude parmi `steady`, `thermal_quality`,
`transient`, `n1` et `nova`. Le banc imprime un enregistrement JSON
par étude et renvoie un code non nul si une cible est dépassée ou
si une étude échoue ou reste non résolue.
