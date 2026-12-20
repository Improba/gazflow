# Que mesurent les temps de calcul de GazFlow ?

**Sur GasLib-135, aucune des cinq simulations de référence ne tient les 2 s.**
Sur le triangle, une journée coûte quelques dizaines de millisecondes.
La taille, les réglages et le périmètre du chronométrage diffèrent.
La comparaison avec SIMONE porte sur des [courbes publiées](../../transient/osiadacz_triangle/simone.md).
Il manque une mesure de SIMONE dans les mêmes conditions pour comparer les vitesses.

[Relevés du 20 décembre 2026](mesures-20-decembre.json) · [Matrice de validation](../../README.md) · [Protocole D14](README.md)

## Deux simulations de 24 h

Les deux séries utilisent le moteur [f20088e](https://github.com/Improba/gazflow/commit/f20088ebd23ad72e844e9d8746efd49087753e98)
dans Docker, sur un Core Ultra 7 155H partagé, avec un plafond de deux CPU sans affectation exclusive.
Le premier passage est écarté de chaque série.

| Cas | Périmètre | Fils Rayon | Mesures | Médiane | Minimum | Maximum |
|---|---|---:|---:|---:|---:|---:|
| GasLib-135 | Simulation seule | 2 | 5 | 9,858 s | 9,787 s | 10,088 s |
| Triangle | Processus complet | 1 | 20 | 30,287 ms | 27,246 ms | 39,259 ms |

### GasLib-135, journée calme

La demande augmente de 0,01 % jusqu’à midi puis revient à son niveau initial.
Les 29 stations restent en dérivation forcée. TR-BDF2 avec doublement du pas
couvre 3 533 cellules en 288 pas acceptés, sans rejet, avec un plafond de 300 s.
La cible interne de 2 s concerne l’appel à `simulate`. Le premier état stationnaire
et le contrôle des empreintes sont hors chronométrage. Les chronomètres par phase
sont désactivés.

Les six passages, chauffe comprise, reproduisent les empreintes des échantillons
et de l’état terminal du [banc instrumenté](residus-compacts-mesures.json).
Le pic de mémoire résidente médian du processus est de 202 068 Kio.
La vérification écrit les échantillons en flux. L’ancien banc conservait un tampon
JSON en mémoire. Les écarts de mémoire ne mesurent donc pas un gain du solveur.
Pour estimer le gain des résidus compacts, utiliser la [comparaison appariée](residus-compacts-mesures.md)
sur vingt paires, avec les mêmes instruments des deux côtés.

**Où chercher le temps restant ?** Sur les vingt essais instrumentés du candidat,
on retranche le temps de Newton de chaque simulation, puis on calcule la médiane
des différences. Il reste **4,109 s en médiane**. Le temps d’assemblage fait déjà
partie de Newton. À coût identique pour les autres opérations, accélérer Newton seul
ne suffirait donc pas à atteindre 2 s. Cette estimation utilise uniquement les
[mesures instrumentées](residus-compacts-mesures.json).

### Triangle, trois conduites

Le temps inclut le lancement, la lecture des données, l’état stationnaire,
480 pas de 180 s et la restitution JSON de 49 instants. Le 95e centile
est de 35,815 ms, dix-neuvième durée dans la série triée de vingt.
Les 21 sorties reproduisent à l’octet près la ligne du cas principal du
[programme complet](../../../../../back/crates/gazflow-core/examples/simone_triangle.rs).
Les écarts aux 343 lectures des courbes sont reproduits. Le stock reste
inférieur aux lectures de SIMONE à chaque instant. Une sortie reproductible
peut conserver un biais physique ou un écart lié aux données d’entrée.

## Que change le plafond de pas ?

Le [banc des trois pointes](../../transient/b13/pointes/README.md) échantillonne les frontières
aux heures rondes et calcule les résultats à chaque pas accepté.
Avec une pointe de 1 % et un plafond de 3 600 s, le doublement prend **2,280 s**
en médiane et l’estimateur embarqué **1,567 s**. Ce dernier passe cinq fois sur cinq
sous 2 s pour la simulation seule et trois fois pour le processus complet.
La référence à 75 s révèle un creux de stock de 139,64 kg entre deux relevés horaires.

Avec une pointe de 10 %, les deux méthodes s’arrêtent à midi au plancher de 60 s du banc.
Avec un minimum demandé de 15 s, le doublement respecte les critères numériques
au plafond de 300 s en **21,923 s** sur un passage. Au plafond de 3 600 s, il termine
en 6,346 s mais dépasse le seuil de 10 kg sur le stock. L’embarqué échoue encore
aux deux plafonds. Le doublement reste la méthode par défaut.

## Contrôle de régression GitHub du 20 décembre

La [vérification n° 135](https://github.com/Improba/gazflow/actions/runs/50678457844)
compare `f20088e` à `32c8b22`. Les tests Docker et les cas de validation passent.
**Le contrôle de performance échoue aux deux tentatives.** Le [comparateur](../../../../../scripts/compare-bench.py)
refuse toute hausse strictement supérieure à 20 % des médianes Criterion
avant arrondi, sur chaque opération. Il s’agit d’un seuil relatif entre révisions.
La cible de 2 s du transitoire est une durée absolue.

| Opération | [Premier passage](https://github.com/Improba/gazflow/actions/runs/50678457844/job/156378451279) | [Second passage](https://github.com/Improba/gazflow/actions/runs/50678457844/job/156395171238) |
|---|---:|---:|
| Factorisation à 100 000 inconnues | 3,039 à 4,909 ms (+61,6 %) | 5,897 à 5,385 ms (−8,7 %) |
| Compressibilité et dérivées sur table de mélange | 649 à 686 ns (+5,7 %) | 769 à 947 ns (+23,1 %) |
| Comparaisons au-dessus du seuil | 1 sur 54 | 1 sur 54 |
| Cas stationnaires GasLib au-dessus du seuil | 0 sur 12 | 0 sur 12 |

Chaque colonne compare la révision de départ puis la révision proposée sur la même machine.
Les deux révisions ont le même arbre Git pour `back` et les mêmes scripts de mesure.
Aucune opération ne dépasse le seuil aux deux passages.
On ne peut pas attribuer une cause à ces écarts à partir de ces observations.

### Contrôle local à binaire constant

Une chauffe exclue puis dix exécutions consécutives du même binaire par opération
donnent cinq paires. Entre le premier et le second passage de chaque paire,
la variation va de −3,83 % à +5,89 % pour la factorisation et de −4,65 % à +9,21 %
pour les dérivées de compressibilité. Les deux séries locales restent sous le seuil.
Elles évaluent la répétabilité sur ce poste et laissent les deux verdicts GitHub inchangés.

Pour mesurer une prochaine évolution du moteur, fixer le protocole et les seuils
avant la campagne, alterner l’ordre des versions, vérifier les trajectoires et
inclure un contrôle à binaire constant sur la machine de mesure.

## Reproduire les contrôles

Le [relevé compact](mesures-20-decembre.json) sépare les secondes de simulation, les
millisecondes du processus et les nanosecondes de Criterion. Les deux triplets
de chaque comparaison GitHub contiennent les médianes entières affichées dans
les journaux et la variation publiée à une décimale. Les variations avant arrondi
restent celles du comparateur. Depuis la racine du dépôt, lancer
`python3 -B scripts/check_science.py` pour contrôler les chiffres archivés sans solveur.

Pour refaire les mesures, utiliser une copie du moteur `f20088e` et les scripts de
la présente fiche. Garder les sorties hors du dépôt. Les commandes Cargo se lancent
dans le conteneur de développement depuis `back`.

1. **GasLib-135.** Préparer le corpus selon le [protocole D14](README.md#reproduction).
   Pour ajouter uniquement le calcul d’empreinte en flux au lanceur, appliquer le
   dernier bloc du [correctif des pointes](../../transient/b13/pointes/lanceur.patch)
   (à partir de la ligne 13, avec `tail -n +13 lanceur.patch | patch --fuzz=0 fichier.rs`)
   au fichier `crates/gazflow-io/benches/d14_full_networks.rs`. Vérifier le SHA-256
   `gaslib135.launcher_sha256`. Compiler avec
   `cargo bench --locked -p gazflow-io --features nlp-ipopt --bench d14_full_networks --no-run`.
   Utiliser l’exécutable annoncé par Cargo avec `--bench`, les variables de
   [measure_d14.py](measure_d14.py) pour le transitoire publié et deux fils
   (`RAYON_NUM_THREADS=2`, `GAZFLOW_D14_WORKERS=2`).
   Garder le calendrier d’origine sans imposer de dates de sortie supplémentaires.
   Relever six fois `duration_ms`, convertir en secondes et écarter la chauffe.
2. **Triangle.** Copier `simone_triangle.rs` sous le nom `triangle_seul.rs` dans le même
   répertoire. Dans cette copie, conserver `const GRIDS: [(usize, u32); 1] = [(1, 180)];`
   et `for fixed in [false]`. Vérifier `triangle.launcher_sha256`. Compiler avec
   `cargo build --locked --release -p gazflow-core --example simone_triangle --example triangle_seul`.
   Avec `RAYON_NUM_THREADS=1`, lancer 21 fois `target/release/examples/triangle_seul` sur
   [reference-input.json](../../transient/osiadacz_triangle/reference-input.json).
   Chronométrer sur horloge monotone jusqu’à la lecture complète de la sortie.
   Comparer chaque sortie à la première ligne de `simone_triangle`, retour à la ligne compris.
3. **Criterion.** Les [commandes GitHub](../../../../../scripts/bench-ci.sh) mesurent toute
   la série. Pour le contrôle local sur `32c8b22`, compiler les bancs `sparse_saddle`
   et `gas_eos` du noyau en profil bench sans option supplémentaire. Lancer chaque
   exécutable avec `--bench --noplot --exact` suivi respectivement de
   `sparse_saddle/factorize/100000` ou `gerg_simplex_table/compressibility_with_derivatives`.
   Utiliser un dossier Criterion distinct par passage et conserver la médiane de chaque processus.
