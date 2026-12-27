# S3. Newton et TR-BDF2 avec relaxation thermique

L’expérience sépare trois questions. La boîte implicite utilise-t-elle
la bonne densité à chaque étage ? Quel travail de Newton peut-on éviter
à précision constante ? La norme locale détecte-t-elle une erreur de
pression si la masse est correctement intégrée ?

## Cache des densités

**Preuve analytique locale.** À 3 MPa, un gaz parfait de constante
spécifique 500 J/(kg K) passe de 20 kg/m³ à 300 K à 19,672131 kg/m³
à 305 K. Dans une conduite de 1 000 m de diamètre 0,8 m, on modifie
seulement la température du demi-volume amont. Pour deux débits de
10 kg/s et un pas de 60 s, le résidu de continuité vaut
`(π D² L / 8) × (p/(R × 305) − p/(R × 300)) / 60 = −1,37337384 kg/s`.
Ce calcul porte sur un essai de Newton, avant convergence.

À la révision `26714570`, si les pressions et débits retrouvaient les
mêmes bits, le résidu scalaire pouvait relire les deux densités antérieures
et renvoyer zéro dans cet exemple. L’assemblage avec dérivées recalculait
les densités avant de certifier la convergence. Le défaut portait donc
sur une direction possible et sur la recherche linéaire. Il ne chiffre
pas une erreur de masse de la solution publiée.

La [boîte corrigée](../../../back/crates/gazflow-core/src/transient/pipe.rs)
recalcule les densités, sauf si l’ancien et le nouveau stockage sont tous
deux isothermes aux deux ports. Le terme spatial sans convection utilise
le gaz fixe à la pression moyenne et reste réutilisable à ports identiques.
Avec convection, le flux `q²/ρ` impose aussi l’identité des densités.
Le test `unchanged_ports_do_not_freeze_a_new_storage_law` confronte cache
et calcul neuf avec et sans convection, enchaîne deux écarts thermiques,
un retour isotherme et une isentrope, puis vérifie le refus d’un écart
hors domaine. Les [essais d’assemblage](../../../back/crates/gazflow-core/src/assembly/system/reuse_tests.rs)
contrôlent le maillage, les données SI, la remise à zéro après échec
et la comparaison au dernier bit sur la table GERG.

## Deux expériences indépendantes

Cette section décrit le banc de la campagne initiale. La [mise à disposition
dans le noyau](newton58.md) précède le [réglage actuel](newton60.md).

Le [solveur](../../../back/crates/gazflow-core/src/steady/newton.rs)
conserve la référence corrigée. Seul le [banc D14](../../../back/crates/gazflow-io/benches/d14_full_networks.rs)
compilé avec `d14-timings` lit `GAZFLOW_D14_NEWTON`. Il choisit explicitement
`TransientConfig::newton_experiment` pour chaque étude. La reconstruction
du cache conserve ce choix et efface l'historique. Une valeur inconnue est
refusée par le banc. Les [variantes](../../../back/crates/gazflow-core/src/steady/newton/policy.rs)
visent TR-BDF2 avec relaxation, table fixe homogène, uniquement des
mailles de conduite et des facteurs compatibles. Les stations du
banc sont en dérivation forcée. Le transport thermique ou de qualité,
les lois actives conservées et les gaz locaux sont exclus.

* `reference` garde la recherche d’Armijo avec résidu scalaire et
  assemble la jacobienne courante pour confirmer la convergence.
* `candidate` mémorise le nombre de mises à jour de la résolution
  précédente du même type d’étage. À ce rang, si la direction réutilise
  des facteurs et que le pas est entier, l’essai d’Armijo calcule en
  même temps la jacobienne. En cas d’échec de la dérivation, le résidu
  scalaire est réessayé au même point. Si la prédiction est trop tardive,
  la vérification habituelle a déjà eu lieu. Si elle est trop précoce,
  le calcul se poursuit avec les mêmes critères. Une jacobienne anticipée
  coûte alors plus cher qu’un résidu scalaire. L’optimisation vise
  l’identité des échantillons, des bilans et des facteurs comptés.
* `refresh` change l’algorithme de Newton modifié. À facteurs inchangés,
  chaque étage met à jour son compteur `c ← max(0, c + itérations − 2)`.
  Si `c ≥ 8`, le prochain étage de ce type repart de son amorce avec
  une tangente neuve. La refactorisation remet le compteur à zéro.
  Les constantes 2 et 8 sont des hypothèses de coût expérimentales.
  Le changement de direction peut modifier les arrondis et la trajectoire.

Le trapèze et l’étage BDF ont leurs historiques séparés lorsque la
pente de stockage dépend de la durée. Les essais au pas entier et au
demi-pas ont aussi leurs propres caches. Une topologie, une commande
de dérivation, un modèle ou une échelle incompatibles empêchent la
réutilisation des facteurs. Les replis existants restent actifs si la
direction échoue, si Armijo refuse le pas ou si la norme du résidu
ne diminue pas au moins de moitié. Le [test de Newton](../../../back/crates/gazflow-core/src/steady/newton/policy/tests.rs)
compare les deux types d’étages, compte les essais scalaires, vérifie
la jacobienne, le changement de pas de 30 à 60 s et l’indépendance
des deux compteurs.

Lors d’une reprise, Euler implicite et le trapèze utilisent le même
emplacement pour les facteurs numériques. Un pas d’Euler de 30 s
et le premier étage d’un pas TR-BDF2 de 100 s ont des poids implicites
proches (30 et 29,29 s), mais la relaxation s’applique sur des durées
différentes (30 et 58,58 s). Si les autres conditions le permettent,
Newton peut réutiliser les facteurs. Le test vérifie que le pas d’Euler
efface l’historique expérimental de cet emplacement et ne fournit
ni prédiction ni excédent d’itérations au trapèze. Le premier trapèze
résolu après cette reprise initialise son propre historique.

## Limite des deux estimateurs sur une conduite courte

Le [test de 48 s](../../../back/crates/gazflow-core/tests/transient_newton57.rs)
utilise une seule maille de 20 m de diamètre 0,5 m, avec quantité de
mouvement algébrique, méthane GERG à 288,15 K et pression de départ
de 6 MPa à l’entrée. Les deux débits sont ensuite imposés. La sortie
reste à 10 kg/s. L’entrée monte linéairement de 10 à 10,1 kg/s en
16 s, redescend en 16 s, puis passe de 10 à 9,95 kg/s à 40 s.
Le premier pas après le saut doit être un pas d’Euler implicite.

**Preuve analytique de masse.** Le triangle de 32 s ajoute 1,6 kg.
Les 8 dernières secondes en retirent 0,4 kg. À chaque pas, le test
vérifie l’intégrale exacte, le stock et le défaut de bilan à 10⁻⁷ kg
près. La norme adaptative suit ici la masse volumique moyenne.
Le débit algébrique en est exclu. Une intégration exacte de la masse
peut donc coexister avec une erreur de pression liée à l’écart de
température de stockage.

**Comparaison numérique temporelle.** Deux facteurs d’échange visent
respectivement 40 s et 0,4 s pour le temps de relaxation initial à
l’entrée. Le coefficient est ensuite recalculé par étage. Les maxima
portent sur la pression aval et l’écart de température du port aval
à 8, 16, 24, 32, 40 et 48 s, sans interpolation. On compare aux pas
imposés fins sur le même maillage. Il n’y a pas de mesure de terrain
ni de validation de la résolution spatiale. En particulier, une maille
unique ne résout pas la propagation d’un front.

| Temps d’échange initial visé | Estimateur | Norme locale maximale avant saut, plafond 4 s | Écart de pression à 4 s puis 1 s (Pa) | Écart thermique à 4 s puis 1 s (mK) |
|---|---|---:|---:|---:|
| 40 s | Doublement | 3,45 × 10⁻¹⁰ | 3,841 puis 0,497 | 0,143 puis 0,010 |
| 40 s | Embarqué | 1,64 × 10⁻⁹ | 12,821 puis 0,935 | 0,467 puis 0,037 |
| 0,4 s | Doublement | 2,09 × 10⁻¹⁰ | 3,456 puis 0,322 | 0,125 puis 0,012 |
| 0,4 s | Embarqué | 1,02 × 10⁻⁹ | 11,386 puis 1,085 | 0,407 puis 0,040 |

Les écarts sont calculés face au pas imposé de 1/32 s. Les deux pas
imposés de 1/16 et 1/32 s diffèrent au plus de 0,0271 Pa et 0,000606 mK
pour 40 s, de 0,00483 Pa et 0,000206 mK pour 0,4 s. Au plafond de 4 s,
chacun des quatre essais accepte 13 pas sans rejet, dont un redémarrage
Euler. Le doublement demande 73 étages et l’embarqué 33. Pour les quatre
essais, un écart de pression supérieur à 1 Pa existe déjà sur les cinq
dates antérieures au changement de débit, malgré la très faible norme
locale. Celle-ci est adimensionnelle. Les maxima de pression et de
température du tableau couvrent aussi la sixième date, après reprise.

Le [contre-exemple analytique de décroissance raide](07-numerics.md#contrôle-analytique-sur-une-décroissance-raide)
reste applicable. L’estimateur embarqué brut surestime fortement cette
erreur pour `hλ = −100`. La protection des fronts, la reprise Euler et
le doublement de pas par défaut restent en place.

## Journée D14 sur GasLib-135

Le [banc D14](../validation/benchmarks/d14-full-networks/README.md)
garde la nomination publique, 29 stations en dérivation, 3 533 cellules
et la hausse de soutirage de 0,01 % à midi. Le contrôle utilise les
135 pressions nodales, les 170 débits d’éléments et le stock total aux
288 dates communes. L’empreinte des échantillons couvre aussi les
états internes sérialisés. Les compteurs de résolutions et d’assemblages
incluent le travail du solveur. Les durées imbriquées ne s’additionnent
pas. Le pic résident du processus inclut l’initialisation et la
sérialisation après la simulation.

### Travail et empreintes

Les [dix calculs en mode release](../validation/benchmarks/d14-full-networks/newton57.json)
utilisent deux fils sur un poste partagé. Tous atteignent 86 400 s
sans rejet, avec quatre factorisations numériques chacun. À 300 s,
ils acceptent 288 pas. Le doublement utilise 1 728 étages et l’embarqué
580. La colonne GERG compte les évaluations directes de l’équation
d’état pendant le transitoire, hors interpolations de la table. Le
temps de simulation exclut l’amorce et la sérialisation des échantillons.

| Estimateur | Variante | Plafond (s) | Assemblages | Résolutions linéaires | GERG | Simulation (s) | Pic résident (Kio) |
|---|---|---:|---:|---:|---:|---:|---:|
| Doublement | `26714570` | 300 | 8 216 | 4 877 | 2 817 | 18,48 | 668 000 |
| Doublement | Référence corrigée | 300 | 6 843 | 3 456 | 2 817 | 27,09 | 667 848 |
| Doublement | Prédiction | 300 | 5 123 | 3 456 | 2 817 | 24,78 | 668 020 |
| Doublement | Renouvellement | 300 | 6 843 | 3 456 | 2 817 | 30,49 | 667 816 |
| Embarqué | `26714570` | 300 | 2 858 | 1 730 | 1 669 | 6,16 | 667 076 |
| Embarqué | Référence corrigée | 300 | 2 300 | 1 160 | 1 669 | 8,72 | 667 044 |
| Embarqué | Prédiction | 300 | 1 726 | 1 160 | 1 669 | 7,42 | 666 988 |
| Embarqué | Renouvellement | 300 | 2 300 | 1 160 | 1 669 | 10,61 | 666 764 |
| Doublement | Référence corrigée | 150 | 13 584 | 6 907 | 4 545 | 55,06 | 1 304 480 |
| Doublement | Référence corrigée | 75 | 26 240 | 13 711 | 8 001 | 99,95 | 2 577 004 |

**Correction du cache.** Entre `26714570` et la référence corrigée, les
empreintes changent pour les deux estimateurs. Les écarts restent
inférieurs à 4,29 × 10⁻⁷ Pa, 2,05 × 10⁻¹⁰ kg/s et 1,26 × 10⁻⁶ kg.
Avec le doublement, le nombre d’assemblages baisse mais leur durée
cumulée passe de 9,64 à 15,22 s. L’historique passe aussi de 3,36 à
5,18 s et la production des résultats de 1,98 à 3,20 s. Le temps CPU
du processus complet baisse de 31,08 à 28,63 s. Ces passages uniques
sur deux versions ne séparent pas le coût de la correction, celui de
l’instrumentation, la charge de la machine et l’état des caches.

**Prédiction.** Pour chaque estimateur, la prédiction conserve les
empreintes de la référence corrigée, les bilans et le nombre de
résolutions. Avec le doublement, les assemblages scalaires passent
de 5 111 à 3 387 et les assemblages avec dérivées de 1 732 à 1 736.
L’économie nette est de 1 720 assemblages sur 6 843, soit 25,1 %.
Avec l’embarqué, elle est de 574 sur 2 300, soit 25,0 %.

**Renouvellement.** Aucun des deux essais ne déclenche
`newton_refresh`. Les compteurs et les sorties restent identiques à
ceux de la référence corrigée. Les durées augmentent pourtant de
12,6 % et 21,6 %. Il n’y a aucune factorisation supplémentaire à
laquelle imputer ces écarts. Cette journée ne permet pas de juger
le bénéfice d’un renouvellement effectif.

### Vingt paires par estimateur

Le [rapport des paires](../validation/benchmarks/d14-full-networks/paires57.json)
provient du moteur `24633380` avec instrumentation, sur les mêmes deux cœurs
réservés, pendant la campagne 4197 sur deux autres cœurs. Ce second binaire
inclut la vérification d'un rejet embarqué après redémarrage. Cette voie
n'est pas déclenchée ici. Les deux empreintes d'échantillons concordent
avec les mesures détaillées précédentes. Les 84 exécutions, dont quatre
chauffes, conservent l'empreinte propre à leur estimateur et le même nombre
de résolutions linéaires.

Ces vingt paires par estimateur ont été mesurées avant la correction
qui exclut les itérations d’Euler de l’historique expérimental. La journée
mesurée ne comporte aucune reprise Euler. Les temps ci-dessous restent
ceux de `24633380` et ne renseignent pas sur le coût d’une reprise.
Un passage de contrôle de chaque combinaison sur `9293b12c` retrouve
les quatre mêmes empreintes d’échantillons, avec le binaire
`9a93c896970d9c9756985017920b0d2c239a32b3d0f795e9e31deac383775714`.
Ces quatre contrôles ne sont pas ajoutés aux vingt paires.
Après déplacement du paramétrage dans le banc, le binaire
`6333188f4a27c38f7e8419cb4b5a287b6dea784538226f35b94161e99be9e418`
retrouve à son tour les quatre empreintes et les comptes de travail.
En doublement, le nombre d'assemblages passe de 6 843 à 5 123 pour
3 456 résolutions linéaires. En embarqué, il passe de 2 300 à 1 726
pour 1 160 résolutions. Les choix sont désormais indépendants entre
études d'un même processus.

| Estimateur | Newton | Médiane (s) | 95e centile (s) | Temps CPU médian (s) | Pic résident maximal (Kio) |
|---|---|---:|---:|---:|---:|
| Doublement | Référence | 20,608 | 22,921 | 27,117 | 668 072 |
| Doublement | Prédiction | 17,751 | 19,419 | 23,751 | 668 116 |
| Embarqué | Référence | 7,252 | 7,858 | 9,054 | 667 184 |
| Embarqué | Prédiction | 6,232 | 7,084 | 8,225 | 667 180 |

La variation médiane **des rapports appariés** atteint −12,92 % en
doublement et −13,47 % en embarqué. La prédiction est plus rapide
dans 19 puis 18 paires sur 20. Le 95e centile des variations atteint
−4,23 % et +10,67 % respectivement. Ces chiffres ne se calculent pas
par le quotient des deux médianes de la table. Le temps CPU cumulé
ne se lit pas comme une durée murale. Aucun de ces profils n'atteint
une médiane de 5 s ou de 2 s. Les conclusions sont limitées à la charge
et au réseau essayés. Une répétition sur machine dédiée reste nécessaire
avant de promouvoir la prédiction.

### Sensibilité au pas

Ces maxima absolus comparent les références corrigées aux 288 dates
communes, sans interpolation. Un milligramme par seconde vaut 10⁻⁶ kg/s.

| Deux trajectoires comparées | Pression (mPa) | Débit (mg/s) | Stock total (g) |
|---|---:|---:|---:|
| Doublement à 300 et 150 s | 0,595 | 0,610 | 0,174 |
| Doublement à 150 et 75 s | 0,233 | 0,319 | 0,048 |
| Doublement à 300 et 75 s | 0,735 | 0,629 | 0,222 |
| Embarqué à 300 s et doublement à 75 s | 2,996 | 1,685 | 0,920 |

Le maximum de pression se déplace de `sink_4` à 43 500 s pour le
premier raffinement à `sink_36` à 43 800 s pour le second. Le maximum
de stock apparaît à midi dans les quatre comparaisons. Le défaut
absolu de bilan de fin de journée atteint 0,0241 g à 75 s, valeur
distincte des écarts de stock entre simulations. Ces essais montrent
une diminution des écarts successifs sur une sollicitation faible.
Ils ne déterminent ni un ordre asymptotique ni une erreur par rapport
au terrain. Le doublement et la politique de Newton de référence
étaient les choix par défaut lors de cette campagne.

Le [témoin SIMD](../validation/benchmarks/b13-simd/README.md) isole la
continuité d’Euler, données déjà rangées en colonnes. Il exclut notamment
la préparation des lois de stockage, les interpolations et les dérivées.
Son résultat ne s’applique donc pas directement aux assemblages ci-dessus.
Aucun noyau GPU n’a été évalué. Le [partage du préfixe d’une campagne](../validation/planning/c12-135.md)
suppose un départ et un historique communs, absents de la comparaison
entre deux estimateurs.

### Reproduction

Depuis `back` dans le conteneur du banc, avec le [budget CPU partagé](../../testing/cpu-budget.md),
le corpus en lecture seule et `/results` inscriptible, construire dans
chaque arbre le banc avec `cargo build --locked --release -j 1 -p gazflow-io --bench d14_full_networks --features nlp-ipopt,d14-timings --message-format=json`.
Copier le fichier `executable` de la cible `d14_full_networks` sous `/results/base` pour
`26714570` et `/results/corrected` pour la version étudiée. Lancer
ensuite dans le second arbre, sans autre option `GAZFLOW_D14_*` définie,
les commandes suivantes.

```bash
set -eu
D=../docs/science/validation/benchmarks/d14-full-networks
export RAYON_NUM_THREADS=2 OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1
export GAZFLOW_D14_DATASET=GasLib-135 GAZFLOW_D14_STUDY=transient GAZFLOW_D14_WORKERS=2
export GAZFLOW_D14_SCENARIO=published GAZFLOW_D14_PIPE_STORAGE=thermal_relaxation
export GAZFLOW_D14_ADAPTIVE=1 GAZFLOW_D14_MAX_STEP=300
for arm in base reference candidate refresh
do
    binary=/results/corrected
    if [ "$arm" = base ]; then binary=/results/base; fi
    export GAZFLOW_D14_NEWTON="$arm"
    for estimator in step_doubling embedded
    do
        export GAZFLOW_D14_ESTIMATOR="$estimator"
        python3 -B "$D/mesure57.py" "/results/$arm-$estimator" "$binary"
    done
done
export GAZFLOW_D14_NEWTON=reference GAZFLOW_D14_ESTIMATOR=step_doubling
for h in 150 75
do
    export GAZFLOW_D14_MAX_STEP="$h"
    python3 -B "$D/mesure57.py" "/results/reference-$h-step_doubling" /results/corrected
done
python3 -B -m unittest discover -s "$D" -p test_newton57.py
python3 -B "$D/newton57.py" /results > /results/newton57.json
python3 -B "$D/paires57.py" /results/corrected /results
unset GAZFLOW_D14_NEWTON
cargo test --locked --profile validation -j 1 -p gazflow-core --lib -- \
    steady::newton transient::pipe assembly::system::reuse_tests transient::step_control::tests --test-threads=1
cargo test --locked --profile validation -j 1 -p gazflow-core \
    --test transient_newton57 --test transient_reference --test transient_estimator \
    --test transient_thermal_relaxation -- --test-threads=1 --nocapture
```

Le [lanceur](../validation/benchmarks/d14-full-networks/mesure57.py)
utilise un processus distinct par passage. Le [contrôle](../validation/benchmarks/d14-full-networks/newton57.py)
vérifie les empreintes des fichiers bruts, la fin de journée, les entrées,
les pas, les ressources et les maxima. Les fichiers de trajectoire restent
hors dépôt.

Le [banc par paires](../validation/benchmarks/d14-full-networks/paires57.py)
utilise le même binaire avec et sans prédiction, sans export de trajectoire.
Pour chaque estimateur, il lance d’abord une chauffe de la référence et de
la prédiction, puis vingt paires en alternant l’ordre. Le premier passage
mesuré utilise la prédiction. Il vérifie à chaque exécution les empreintes
des échantillons complets, les diagnostics et les compteurs. Le temps CPU
et le pic résident sont ceux de chaque processus enfant sous Linux. Pour
chaque métrique, le 95e centile est la 19e valeur sur vingt après tri.
La variation par paire est `100 × (candidat / référence − 1)`.
Relancer `python3 -B "$D/paires57.py" /results` sans binaire recalcule le
bilan `paires57.json` depuis le journal `paires57.jsonl`. Pour une nouvelle
mesure, fournir un répertoire où ce journal n’existe pas.

Une décision sur la vitesse exige une chauffe, vingt paires alternées
sur un poste dédié, la médiane, le 95e centile et la mémoire. Les cibles
de 5 s puis de 2 s restent à qualifier.
