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
selon la même règle. Sur 582, la première autre entrée par ordre
lexicographique fournit aussi 0,02 kg/s, ce qui active les deux recettes
dans le calcul de qualité.

Les commandes sont fournies explicitement. Les stations disposant
d'un by-pass interne sont placées en by-pass, sauf pour la variante
GasLib-582. Les détendeurs en service utilisent leur consigne importée
lorsqu'elle existe. Les autres sont placés en by-pass s'il est déclaré,
ou reçoivent une consigne aval calculée à partir des données ou valeurs
déclarées dans le banc. GasLib-582 emploie les coupures de la
contre-épreuve A-H1, une pression de référence sur `source_14` et les
cinq stations en service à 55 bar absolus pour la nomination publiée.
Le synthétique 582 rouvre les chemins externes, met les stations 1 à 4
à l'arrêt et sélectionne le by-pass interne de la station 5. Il ferme
les régulateurs 1 et 2, dont les ports sont reliés par des chemins
externes sans pertes. Pour GasLib-4197, la décision `dG_11_d_1`
de `GasLib-4197-v1-20211129.cdf` ferme `valve_425` et `valve_427`,
fixe le sens avant du by-pass de `compressorStation_10` et place
`controlValve_8` en service. Le moteur applique les pertes terminales
fixes importées dans la branche à débit positif des régulateurs en
service. Le scénario publié les conserve sous cette forme. Pour les
organes en service, le scénario synthétique déclare au débit maximal
de l'organe les références manquantes de ses pertes positives. Cette
hypothèse est inscrite dans la provenance et sélectionne la loi
quadratique pour les pertes concernées.
La fermeture d'un organe est
une commande et conserve son arc dans le réseau. Les cartes de
commandes et les empreintes des fichiers et des conditions sont
imprimées par le banc. [Conditions de la contre-épreuve 582](../../diagnostics/compressor-bypass-582/README.md) · [Convention des pertes de détendeur](../../../../architecture/adr/l5a-pertes-regulateur-gaslib.md)

Le stationnaire rapporte la médiane de cinq résolutions à froid.
L'import et la construction de la table GERG sont hors chronométrage.
L'étude thermique et de qualité utilise deux recettes, ainsi que des
températures d'injection et de sol déclarées. Le transitoire utilise
TR-BDF2 avec pas contrôlé de 60 à 300 s, mailles d'au plus 2 km, et une
rampe symétrique augmentant les soutirages de 0,01 % à mi-journée. La
durée du calcul stationnaire initial est donnée séparément. N−1
parcourt le catalogue complet du noyau à commandes figées et réemploie
l'état nominal lorsqu'il est disponible. Le catalogue énumère conduites,
raccords courts, vannes, détendeurs, stations, machines et entrées.
Les résistances restent dans le réseau et n'ont pas de type de panne
propre dans ce catalogue. Dans la variante synthétique chaque entrée
peut fournir jusqu'à la demande cumulée et chaque sortie conserve
son débit imposé. La publication distingue l'achèvement de la campagne,
ses diagnostics et le respect du budget.
NoVa conserve son verdict et les diagnostics d'IPOPT.

## Temps de simulation et seuils

La [comparaison du 21 décembre](courant.md) donne 10,276 puis 10,369 s en médiane
sur vingt paires avec le nouveau calcul de la borne inverse de Courant.
Les empreintes des trajectoires concordent. La cible de 2 s reste ouverte.

Le [bilan du 20 décembre](bilan-20-decembre.md) donne 9,858 s en médiane
sur cinq simulations de GasLib-135 sans chronométrage par phase.
Il distingue la cible de 2 s, le contrôle relatif de 20 % entre versions
et les limites de la comparaison avec SIMONE.

## Comparaisons successives du moteur

Le [calcul des résidus compacts](residus-compacts.md) sépare les quatre
valeurs de bilan des dérivées locales. Sur les [vingt paires face à `ff83678`](residus-compacts-mesures.md),
la médiane de simulation passe de 10,666 à 10,134 s, sans changement
des sorties observées. Les 29 stations restent en dérivation forcée.

Le [réemploi du terme spatial](reemploi.md) est mesuré face à la version
avec densité affinée, à deux fils et sorties identiques. La médiane
de simulation passe de 11,026 à 9,766 s. Ces durées proviennent
d’une nouvelle campagne appariée sur poste partagé.

La [campagne sur la continuité et la friction](optimisation-600bb6e.md)
oppose le candidat de la première comparaison à `600bb6e` sans changer
le calendrier. La [mesure à un et deux fils](parallele.md) utilise ensuite le
moteur avec le raffinement GERG. Ne pas additionner les pourcentages des deux campagnes.

## Comparaison directe sur le 135, 20 décembre 2026

La campagne compare `16bf133` à `fe2a512` sur la journée publiée,
avec la table isotherme préparée et la réutilisation des tableaux de
travail dans le second binaire. Les deux exécutables instrumentés
emploient deux fils Rayon sur un poste partagé, avec un quota de deux
CPU et sans affinité imposée. Une paire de chauffe précède vingt paires
en ordre alterné. Le pas maximal reste de 300 s avec l'estimateur par
doublement.

| Mesure sur 24 h | Base `16bf133` | Candidat `fe2a512` |
|---|---:|---:|
| Médiane de simulation en s | 17,530 | 12,450 |
| 95e centile de simulation en s | 18,023 | 12,778 |
| Maximum de simulation en s | 18,457 | 12,810 |
| Médiane du processus en s | 18,369 | 13,302 |
| Temps CPU médian en s | 28,982 | 20,777 |
| Pic résident médian en Kio | 585698 | 586378 |
| Assemblage médian en s | 7,256 | 6,092 |
| Historique médian en s | 2,470 | 1,238 |
| Newton médian en s | 10,252 | 8,279 |
| Préparation médiane en s | 0,882 | 0,620 |
| Résultats médians en s | 2,873 | 1,574 |

Le candidat est plus rapide dans 20/20 paires. La médiane de simulation
baisse de 29,0 %. Le rapport des deux médianes vaut 1,408 fois. Le pic
résident médian augmente de 680 Kio. Les deux bras donnent 0/20 et 0/20
passages de simulation sous la cible de 2 s. Les phases de calcul
s'imbriquent et le temps du processus couvre aussi l'import,
l'initialisation et la sérialisation.

Les 42 exécutions, chauffe comprise, atteignent 86 400 s avec
3 533 cellules, 288 pas acceptés, zéro rejet, 1 728 étages et deux
factorisations numériques. Les empreintes des échantillons sérialisés
et de l'état terminal concordent. Les compteurs de phases sont
identiques. Le réducteur du banc retrouve le rapport original sur le
journal. Les observations sur ce poste partagé restent exploratoires.
L'[essai à plafond horaire](../../transient/b13/README.md#journée-calme-sur-le-135-20-décembre-2026)
mesure deux estimateurs avec un seul fil et un autre calendrier.

Le [relevé compact](mesures-fe2a512.json) conserve l'ordre, les durées
mesurées et les compteurs. Il inclut les deux campagnes appariées du
135 et les six passages du 582. Il reprend les résultats des réducteurs
pour les écarts de trajectoire et les contrôles de limites. Les
empreintes identifient les journaux, les exécutables et les trajectoires
contrôlées lors du calcul initial. Depuis la racine du dépôt, la commande
suivante recalcule les statistiques et les confronte aux trois README
avec la bibliothèque standard de Python 3.10 ou plus récent.

```bash
python3 -B docs/science/validation/benchmarks/d14-full-networks/verifier_mesures.py
```

## Reproduction

### B13, transitoire publié sur GasLib-135

Préparer les données avec `scripts/fetch-import-corpus.sh` et utiliser
l’image backend du projet déjà construite (Rust, IPOPT, Python 3.10 ou plus récent).

#### Chronométrage exploratoire sur poste partagé

Depuis la racine du dépôt sous Linux avec cgroup v2, relever les ressources
visibles sur l’hôte puis passer par le [lanceur CPU](../../../../../scripts/cpu/budget.py).
Il attribue une part du budget global de quatre CPU au maximum, sans fixer
l’affinité. Avec 22 processeurs accessibles et une part de deux CPU, le
banc compare un et deux fils. Le palier quatre reste indisponible.
Une part inférieure à deux CPU ne donne que la référence séquentielle.
Pour que le plafond global reste respecté, les autres travaux GazFlow
simultanés doivent également passer par ce lanceur.

```bash
set -eu
D=docs/science/validation/benchmarks/d14-full-networks
mkdir -p docs/temp
out=$(mktemp -d docs/temp/b13.XXXXXXXX)
python3 -B "$D/measure_d14.py" host --shared > "$out/host.json"
python3 -B scripts/cpu/budget.py --workers 2 --scenarios 1 --threads 2 -- \
  bash -eu -c '
    D=$1
    out=$2
    cargo bench --locked -p gazflow-io --features nlp-ipopt,d14-timings \
      --bench d14_full_networks --no-run --message-format=json > "$out/build.jsonl"
    D14_BINARY=$(python3 -B -c "
import json, sys
path, = [m[\"executable\"] for m in map(json.loads, sys.stdin)
         if m.get(\"executable\") and m[\"target\"][\"name\"] == \"d14_full_networks\"]
print(path)" < "$out/build.jsonl")
    export D14_BINARY
    python3 -B -m unittest discover -s "$D" -v
    python3 -B "$D/measure_d14.py" run "$D14_BINARY" "$out/raw.jsonl" \
      --host "$out/host.json" --pairs 1 > "$out/summary.json"
  ' b13 "/app/$D" "/app/$out"
python3 -B "$D/measure_d14.py" reduce "$out/raw.jsonl"
```

Le relevé `host --shared` porte la mention `mode: shared`. Le journal
conserve la part attribuée et les plafonds de calcul. Le lancement et la
relecture confrontent la capacité relevée, la part et le quota effectif.
Les processeurs logiques d’un même cœur physique peuvent rester accessibles.
Un quota absent, une demande excessive ou l’option `--dedicated`
interrompent la recette. Les temps restent exploratoires même après
vingt paires. Le rapport indique `decision_eligible: false`.

#### Protocole historique à affinité fixée et qualification

Ce protocole permet de relire les anciens journaux et de préparer une
qualification sur une machine déjà dédiée au banc. Sur un poste partagé,
utiliser la commande précédente. Respecter le
[budget commun](../../../../plans/plan-implementation-simone.md#calcul-multicœur-et-vectorisation).
Exécuter `host` directement sur le poste, avant la restriction Docker. Il relève
l’affinité, les couples processeur physique et cœur, les quotas cgroup v2
visibles jusqu’à la racine et propose un CPU logique par cœur distinct.
Vérifier que les quotas des groupes parents sont visibles.
La commande ci-dessous effectue un essai à une paire. Les conditions de
qualification sont rappelées après la commande.

```bash
set -eu
D=docs/science/validation/benchmarks/d14-full-networks
mkdir -p bench-results
out=$(mktemp -d "$PWD/bench-results/b13.XXXXXXXX")
python3 -B "$D/measure_d14.py" host > "$out/host.json"
quota=$(python3 -c 'import json,sys; print(json.load(sys.stdin)["cpus"])' < "$out/host.json")
cpuset=$(python3 -c 'import json,sys; print(json.load(sys.stdin)["cpuset"])' < "$out/host.json")
docker run --rm -i --cpus="$quota" --cpuset-cpus="$cpuset" \
  -e CARGO_HOME=/usr/local/cargo -e CARGO_BUILD_JOBS=1 -e RUST_TEST_THREADS=1 \
  -e RAYON_NUM_THREADS=1 -e OMP_NUM_THREADS=1 -e OPENBLAS_NUM_THREADS=1 -e MKL_NUM_THREADS=1 \
  -e D="/app/$D" -v "$PWD:/app:ro" -v "$out:/results" \
  -v "${GASLIB_DAT:-$PWD/back/dat}:/app/back/dat:ro" \
  -v gazflow-b13-target:/app/back/target -v gazflow-b13-registry:/usr/local/cargo/registry \
  -w /app/back "${GAZFLOW_BACK_IMAGE:-gazsim-back:latest}" bash -eu -s <<'SH'
cargo test --locked -p gazflow-core --features d14-timings --lib timings::
cargo bench --locked -p gazflow-io --features nlp-ipopt,d14-timings \
  --bench d14_full_networks --no-run --message-format=json > /results/build.jsonl
D14_BINARY=$(python3 -c '
import json
paths = [m["executable"] for m in map(json.loads, open("/results/build.jsonl"))
         if m.get("executable") and m["target"]["name"] == "d14_full_networks"]
path, = paths
print(path)')
export D14_BINARY
python3 -B -m unittest discover -s "$D" -v
python3 -B "$D/measure_d14.py" run "$D14_BINARY" /results/raw.jsonl \
  --host /results/host.json --pairs 1 > /results/summary.json
SH
python3 -B "$D/measure_d14.py" reduce "$out/raw.jsonl"
```

Le [lanceur](measure_d14.py) vérifie avant et après chaque passage
l’empreinte du binaire, le modèle de CPU, le quota du conteneur et
l’affinité. Il conserve les trois limites natives à un fil. Le banc
contrôle avant l’étude la taille du groupe Rayon, le budget déclaré
`GAZFLOW_D14_WORKERS` entre 1 et 4, le parallélisme disponible et
`OMP_NUM_THREADS=1`. Une capacité hôte inférieure à deux oblige à
limiter le temps CPU du travailleur unique à la moitié de la capacité.
Le relevé initial reste une déclaration de l’opérateur pour les quotas
hôtes invisibles depuis Docker. Le lanceur ne coordonne pas les clients
du serveur ou les autres conteneurs.

Le même binaire exécute deux comparaisons séparées, 1 contre 2 puis
1 contre 4 fils Rayon, selon les paliers autorisés. Sous un seul fil,
il exécute uniquement la référence. Chaque comparaison commence par
une chauffe de chaque variante puis alterne l’ordre à chaque paire.
Avec quatre fils disponibles, la commande réalise huit passages au total.
Pour comparer deux binaires instrumentés, ajouter
`--candidate /chemin/variante --threads 1` et ne changer qu’un paramètre.
Conserver les versions du compilateur et des dépendances, les options
de construction, les entrées, la configuration et le journal brut.
L’option `--dedicated` atteste une machine dédiée et exige au moins
`--pairs 20`, soit 84 passages au total pour les deux comparaisons.
Une série sur poste partagé demeure exploratoire quel que soit son effectif.
Les mesures historiques à huit fils restent séparées.

La réduction refuse les séries tronquées, les paires hors ordre et les
écarts d’entrées, de trajectoire sérialisée, de compteurs ou de diagnostics
dès la chauffe. Elle calcule, hors chauffe, la médiane, le p95 au rang
supérieur, le maximum, l’accélération des médianes T(1)/T(n) et son
rapport au nombre de fils. La cible de 2 s porte sur `simulate` uniquement.
Les temps de Newton incluent notamment l’assemblage et les résolutions
linéaires. Les durées des phases ne s’additionnent donc pas. Les propriétés
du gaz restent comprises dans les durées des opérations appelantes.
Le temps écoulé du processus, son temps CPU et son pic résident en Kio
incluent aussi l’import, la préparation, la sérialisation en mémoire
des échantillons et leur empreinte SHA-256. Ce pic inclut le tampon
JSON de l’instrumentation. Ce banc ne couvre ni l’archivage, ni
l’interface, ni une campagne de scénarios concurrents.

### Autres études

Dans le même conteneur borné, les quatre variables
`GAZFLOW_D14_WORKERS=1 RAYON_NUM_THREADS=1 OMP_NUM_THREADS=1 GAZFLOW_D14_STUDY=steady`
peuvent préfixer `"$D14_BINARY" --bench`. Sans `d14-timings`, les
compteurs de phases et la sérialisation des échantillons sont désactivés.

`GAZFLOW_D14_DATASET` peut sélectionner un réseau et
`GAZFLOW_D14_STUDY` une étude parmi `steady`, `thermal_quality`,
`transient`, `n1` et `nova`. Avec `GAZFLOW_D14_SCENARIO=synthetic`,
le lancement applique les faibles débits et les commandes détaillés
plus haut. Le banc imprime un enregistrement JSON par étude et
renvoie un code non nul si une cible est dépassée ou si une étude
échoue ou reste non résolue.

## Relevés historiques sur le poste de référence

Les [relevés JSONL](measurements.jsonl) conservent les inventaires, les
empreintes, les commandes, les tours de Newton, les verdicts, la taille
du pool Rayon et la liste des CPU épinglés par exécution. Le
[tableau D14](../../../model/07-numerics.md#budget-d14-sur-les-réseaux-complets)
reprend les dix cibles. Le laboratoire de mesure est un seul poste
Core Ultra 7 155H (Linux x86-64, Rust 1.88 dans Docker). Ces relevés
précèdent les campagnes appariées du 20 décembre 2026. Des simulations
et compilations concurrentes ont chargé le poste pendant plusieurs
reprises. Les mesures sous forte charge sont signalées.

- **GasLib-135, stationnaire.** La première médiane est 6,659884 ms et
  les reprises sous forte charge donnent 18,870069 et 28,536634 ms.
  Le solveur utilise neuf itérations à chacun des cinq échantillons
  de chaque passage.
- **GasLib-135, transitoire.** Les deux passages achèvent 86 400 s
  simulées en 81,076531 s puis en 567,421207 s sous forte charge.
  L'initialisation stationnaire est hors chronométrage. Dans les deux
  cas, les 141 conduites couvrent 3 533 cellules, la rampe s'achève
  avec 288 pas acceptés, aucun rejet et 5 184 factorisations. L'erreur
  cumulée de bilan du stock vaut `6,103153e-6 kg`.
- **GasLib-582, nomination publiée.** Le premier calcul à froid
  s'arrête sur le rang structurel 574/575 et un pivot numérique nul.
  Les temps au rejet sont 177,793 ms pour l'isotherme, 551,711 ms pour
  la thermique et les deux recettes, et 662,714 ms pour
  l'initialisation du transitoire. Dans le transitoire, le rang du
  système maillé est 1 810/1 811. La continuation pseudo-transitoire
  épuise sa limite d'itérations aux trois passages.
- **GasLib-4197, nomination publiée.** Avec toutes les vannes ouvertes
  le solveur rejette la circulation indéterminée au by-pass de la
  station 10. Les commandes CDF suppriment ce premier obstacle. Les
  deux essais à froid qui suivent ont été arrêtés par l'ancienne loi,
  qui exigeait un débit de référence pour les pertes terminales fixes
  de détendeur. Le contrôle
  à deux fils a pris 42,364 ms en stationnaire et 59,549 ms à
  l'initialisation du transitoire. Les mêmes rejets sont confirmés
  sur huit fils avec 150,823 et 125,821 ms au rejet.
- **GasLib-4197, faible débit synthétique.** Les références de pertes
  déclarées permettent d'assembler le système. Newton atteint un
  palier de mérite et la continuation épuise sa limite d'itérations
  sur les 4 466 arcs, après 4,118 s au stationnaire et 10,042 s à
  l'initialisation du transitoire.
- **GasLib-582, faible débit synthétique.** La simulation stationnaire
  isotherme converge sur les 609 arcs en 29,416507 ms, avec quatre
  itérations aux cinq résolutions à froid. Le couplage thermique et
  qualité est rejeté après 1,790 s car une circulation à `source_4`
  demeure sans provenance dans l'état transmis au mélangeur. La
  sonde hydraulique avant correction donne `−1,387779e-17 kg/s` dans
  `shortPipe_31`, orienté de `source_22` vers `source_4`. Ces deux
  entrées ont des injections exactement nulles. Le vrai débit de
  `pipe_248` vaut `0,04 kg/s`. Le résidu relatif de bilan, `1,013e-16`,
  est inférieur au seuil de `1e-12`. Le test de récupération des
  débits contractés reproduit ce résidu aux deux signes. Après
  correction, la sonde retrouve un débit exactement nul sur
  `shortPipe_31`, avec le même débit de `pipe_248` et le même résidu
  relatif de bilan. En release, les cinq résolutions à froid du
  couplage thermique convergent sur le même réseau. La médiane vaut
  28,619123 s pour des temps allant de 27,138 à 30,581 s. La reprise
  isotherme sous charge donne une médiane de 107,772689 ms et les
  cinq résolutions conservent quatre itérations de Newton. Le
  transitoire isotherme achève 86 400 s simulées en 189,532276 s sur
  huit fils sous charge. Il couvre 896 cellules sur 278 conduites
  avec 288 pas acceptés, aucun rejet et 5 184 factorisations.
  Le bilan cumulé du stock est de `−6,751130e-9 kg`.
- **N−1 GasLib-582, nomination publiée.** Les 641 demandes couvrent
  601 arcs, neuf machines et 31 entrées. Le nominal ayant échoué, le
  banc mesure une campagne diagnostique à froid et signale
  l'indisponibilité du démarrage à chaud. Les 641 demandes reviennent
  en 42,450 s sur huit fils sous charge et 59,761 s sur quatre fils.
  Les deux passages aboutissent à 96 isolements, huit cas dont
  l'impossibilité hydraulique est prouvée et 537 cas non résolus.
  Le synthétique réemploie le nominal à chaud. Il prend 22,803 s pour
  259 isolements et 382 cas non résolus sur les 641 demandes.
- **NoVa GasLib-135.** Le calcul continu à commandes fixées examine
  une configuration sur les 170 arcs et rejoue un point faisable.
  IPOPT termine la seconde phase avec le statut 0. Le passage à
  quatre fils prend 3,892 s et celui à huit fils sous forte charge
  6,564 s. La conformité au budget de 5 s reste non confirmée.

## Journée à pas imposé sur 582 (lot 2C)

Le test `gazflow-io/tests/transient_day_582.rs` reprend le scénario
synthétique 582 de ce banc avec un profil de soutirage sinusoïdal de
±10 %, un pas imposé de 300 s et des sorties horaires. Le relevé
historique donne 313 pas sans réduction, un bilan cumulé de
`4,65e-8 kg` et 62 s en debug. [Détails et hypothèses](../../../model/07-numerics.md)

Le noyau transporte le gaz décrit par grandeurs globales en
transitoire. Le test `transient_global_gas.rs` le vérifie sur un Y à
deux sources. Sur GasLib-4197, l'essai C05 du 17 décembre 2026 sans
réduction des parcelles a atteint 24 h en 808 pas acceptés, avec
701 pressions nodales hors limites à la fin. Le témoin à 256 parcelles
par conduite s'est arrêté à 81 225 s. La comparaison C05 reste
incomplète et le scénario « tout ouvert » viole les plages publiées.
Les chronos du 582 portent sur son propre scénario.
[Gaz global et journée C05](../../transient/c05/README.md)

## Reprises du transitoire 135

Le réemploi des facteurs seuls (`cbbad9b`) conserve la nomination,
les commandes, le maillage, les 288 pas acceptés et zéro rejet. Il
réduit le nombre de LU numériques de 5 184 à 1 730, soit 66,6 %.
Le résidu cumulé de linépack est de `6,111289e-6 kg`, à
`8,136285e-9 kg` du relevé de référence. Sur les huit mêmes cœurs,
cette reprise a duré 645,972408 s. La charge moyenne du poste sur
une minute a varié de 56,69 à 74,41 pendant la mesure.

La contraction des by-pass avec le réemploi (`d3a449a`) ramène le
compteur à deux factorisations numériques sur 24 h. La nomination
et les commandes ont les mêmes empreintes, l'affinité CPU est
identique et le maillage compte toujours 3 533 cellules. Les 288 pas
sont acceptés sans rejet et les 29 stations restent en mode by-pass.
Le maximum
local du résidu de continuité est de `9,102e-12 kg/s`, soit au plus
`3,105e-12` en relatif aux termes dynamiques. Le résidu cumulé de
linépack est de `1,195e-5 kg`, à `5,844e-6 kg` du relevé de
référence. L'empreinte des pressions et débits de l'état terminal
figure dans le relevé JSONL.

Cette reprise a duré 518,265138 s avec une charge moyenne sur une
minute observée entre 38,83 et 48,16. La cible de 2 s reste dépassée.
Les variations de charge entre passages empêchent d'attribuer
l'écart des durées à la seule variante.

## Profil du transitoire intégral 135

Le profil gperftools du premier passage complet compte 25 641
échantillons CPU sur quatre cœurs Efficient distincts de la mesure de
référence. L’exécution profilée atteint les mêmes 86 400 s simulées,
3 533 cellules, 288 pas acceptés et 5 184 factorisations. Le temps de
cette exécution instrumentée, 282,374 s, caractérise uniquement ce
profil.

| Fonction | Part des échantillons, fonction et appels |
|---|---:|
| Fermeture locale des cellules dans l’assemblage | 48,1 % |
| Calcul de masse volumique | 23,5 % |
| Interpolation hydraulique de la table GERG | 16,2 % |
| Facteur de Darcy via Colebrook, variante principale | 15,5 % |
| Factorisation numérique LU | 11,9 % |

Les pourcentages inclusifs se recouvrent. Les 18 factorisations par
pas accepté comprennent l’essai sur le pas entier et les deux
demi-pas. Les deux leviers à éprouver sur ce cas sont la réutilisation
des facteurs lorsque les branches actives restent compatibles et la
réduction du coût local des évaluations de table et de Colebrook.
La condensation locale des conduites peut aussi réduire la taille
du système. [Profil détaillé](profile-135.txt)

## Transitoire 135, doublement et pas imposé

`GAZFLOW_D14_ADAPTIVE=0` fait passer le banc au mode à pas imposé (pas
maximal de 300 s, deux étages par pas, [fiche](../../../model/07-numerics.md#mode-dexploitation-à-pas-imposé)).
Sur GasLib-135, 24 h, 8 fils Rayon, une passe par mode sur un poste
chargé en parallèle, le doublement prend 10,39 s avant la modification
et 9,94 s après (288 pas, 1 728 étages), et le pas imposé 3,24 s avant et
3,33 s après (288 pas, 576 étages, aucune réduction). Deux passes
supplémentaires, sous une charge de 6 à 7, donnent 10,98 et 11,58 s pour
le doublement et 3,80 et 3,75 s pour le pas imposé : l'écart entre passes
dépasse celui des deux versions, qui exécutent le même code sur ce chemin.
Le pas imposé divise le temps par 3 environ. L'écart de trajectoire entre
les deux modes est publié sur `transient_reference` dans la fiche numérique.

`GAZFLOW_D14_OUTPUT_EVERY=3600` ajoute des ruptures horaires (même courbe
de demande) et calcule les résultats détaillés seulement à ces instants ;
`GAZFLOW_D14_ON_DEMAND=0` garde les ruptures mais calcule tout. Sur six
passes entrelacées sous charge (6 à 7), les trois variantes donnent
10,98 à 11,99 s (doublement, hors une passe à 15,3 s sous charge) et 3,55 à 3,96 s
(pas imposé), sans écart attribuable au calcul à la demande : le dernier
étage seul construisait déjà le résultat détaillé, et les bilans, l'état
et les diagnostics de cellules restent calculés à chaque pas.

## Historique du 20 décembre 2026, table de gaz préparée

Le moteur prépare une vue de la ligne isotherme lorsque la table contient
une recette unique. Le calcul du résidu et de sa première dérivée ne
construit plus les secondes dérivées. Les diagnostics scalaires conservent
les huit propriétés et leurs contrôles de validité. Les chemins généraux
restent disponibles pour les mélanges, les tables thermiques et les
secondes dérivées. Voir le [modèle de gaz](../../../model/01-gas.md).

Deux exécutables instrumentés construits avec les mêmes options, deux
fils Rayon, quota de deux CPU partagé, sans affinité. Deux chauffes puis
vingt paires alternées AB et BA, sans autre campagne GazFlow simultanée.
Les durées de simulation excluent l’initialisation et la sérialisation.
Le temps écoulé pour le processus les comprend.

| Mesure sur le 135, 24 h | Base 16bf133 | Table préparée |
|---|---:|---:|
| Médiane de simulation | 18,556 s | 15,202 s |
| 95e centile | 19,153 s | 15,613 s |
| Maximum | 19,332 s | 15,777 s |
| Médiane du processus | 19,499 s | 16,102 s |
| Temps CPU médian | 30,713 s | 24,158 s |
| Pic résident médian | 572,15 Mio | 571,88 Mio |
| Assemblage, médiane | 7,667 s | 6,408 s |
| Historique, médiane | 2,637 s | 1,954 s |
| Résultats, médiane | 3,009 s | 1,615 s |

Les vingt paires favorisent la table préparée. La réduction des médianes de
simulation est de 18,1 %. Les durées de phase sont imbriquées. Le solveur
linéaire reste proche de 0,4 s, la factorisation de 0,003 s. Aucun passage
sous 2 s. Les 42 exécutions conservent les mêmes empreintes des échantillons
et de l’état terminal, les compteurs d’appels, les bilans et tous les
1 728 étages des 288 pas acceptés sans rejet. Une exécution complémentaire
par binaire produit deux fichiers de 2 653 739 octets identiques pour les
pressions, débits et stocks. Les empreintes identifient les exécutables
de ce poste et dépendent de la chaîne de compilation.

| Objet | SHA-256 |
|---|---|
| Exécutable de base | `f4987009e3ac82e6a0da16e7293c305d47402e3dcc35a4951cd5204678ee7c37` |
| Exécutable avec table préparée | `c77ff501ef9f696d3537efb19ca96e968731ab6d6fef6a9c191094c47eab8962` |
| Échantillons sérialisés | `bf79d17259f07e38ab8620bb7841164f7fc0f8ab185b1bd090347543407b505c` |
| Pressions, débits et stocks | `69fcd265a87b45e3141f5f3f5f812585ca33d66e12f349db6cd3ccdcc582ff4e` |

Le réducteur a été relancé sur le journal et les deux rapports sont
identiques. La comparaison porte sur deux versions de GazFlow et reste
exploratoire sur ce poste partagé. Voir les [repères externes](../reperes-publics.md).

## Historique du 20 décembre 2026, réutilisation des tableaux de travail

Comparer le binaire avec table préparée de la campagne précédente et le
binaire qui réutilise également les tableaux de Newton et l’historique
des cellules. Même procédure, même réseau, 288 pas et 1 728 étages,
deux fils sans affinité. Les valeurs de la base diffèrent entre les deux
campagnes sur poste partagé. Utiliser les paires de cette série pour
mesurer l’effet supplémentaire de la modification.

| Mesure | Table préparée | Avec réutilisation |
|---|---:|---:|
| Médiane de simulation | 14,173 s | 12,545 s |
| 95e centile | 14,716 s | 12,798 s |
| Médiane du processus | 15,035 s | 13,401 s |
| Temps CPU médian | 22,634 s | 20,901 s |
| Pic résident médian | 572,18 Mio | 572,54 Mio |
| Historique, médiane | 1,828 s | 1,244 s |
| Préparation, médiane | 0,865 s | 0,625 s |
| Newton, médiane | 8,990 s | 8,298 s |
| Assemblage, médiane | 6,040 s | 6,111 s |

Un premier passage isolé avait donné un résultat défavorable à la
réutilisation. Les 20 paires alternées après chauffe la favorisent toutes,
avec une réduction de 11,5 % des médianes de simulation. Le pic mémoire
reste voisin de 572 Mio et le coût de l’assemblage ne diminue pas. Les
temps des phases sont imbriqués. Aucun passage ne tient le budget de 2 s.
Le [premier essai à pas horaire](../../transient/b13/README.md#historique-du-20-décembre-2026-avant-la-reprise-finale)
utilisait le binaire à table préparée. La reprise finale de cet essai
utilise `fe2a512`.

La trajectoire physique des 288 pas est identique à l’octet près à celle
de la version de départ. Le réducteur retrouve les mêmes empreintes des
échantillons et du dernier état dans les 42 exécutions. Les mesures
restent indicatives. Ne pas additionner les pourcentages des deux séries.

| Objet | SHA-256 |
|---|---|
| Binaire avec table préparée | `c77ff501ef9f696d3537efb19ca96e968731ab6d6fef6a9c191094c47eab8962` |
| Binaire avec réutilisation | `37589fa3644e28b98acae87a244e4aaf2f86616a645a7c8059ac6d8a36f51b74` |
| Journal de la deuxième campagne | `fe3e82a030f197e49f60a373aed6cd4cd8c8aafbdf2f5ceda17bdfda9e8d4d10` |

### Contrôles sur d’autres régimes

Les dix trajectoires du [triangle](../../transient/osiadacz_triangle/simone.md)
avec les paramètres initiaux sont reproduites à l’octet près. Les quatre
trajectoires [Yamal](../../transient/yamal/README.md), les deux charges
synthétiques D02 et les six passages du [582 en charge](../temoin-582/README.md)
sont inchangés hors champs de durée. Le 582 à 300 s donne 2,322 s,
2,358 s et 2,437 s. Ces trois chronométrages de rejeu ne constituent pas
une comparaison appariée. Le contrôle des limites et du raffinement
conserve le même verdict. Les huit essais de planification avec la
fonctionnalité Cargo `c12-prefix` passent, y compris les refus en cas
d’historique incomplet ou modifié.
