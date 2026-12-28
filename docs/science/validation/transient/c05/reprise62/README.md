# Reprise à 23 h du pilote de stock sur GasLib-4197

Le [pilote du lot 60](../pilotage60/README.md#pression-de-fin-de-journée-à-classes-uniformes)
ajuste la pression de `source_11` à 24 h. Le banc reprend sa nomination
chaude 1590, le stockage à relaxation thermique, les classes de
composition uniformes de largeur 0,001 et les 8 192 parcelles au plus
par conduite. L'expérience cherche à reproduire les huit trajectoires
archivées, avec moins de calculs pendant les deux corrections du pilote.

## Quelles observations peut-on réutiliser ?

Le témoin à 75 s part du permanent et couvre toute la journée. À 23 h
la pression imposée dépend uniquement des commandes déjà exécutées.
La consigne de 24 h détermine ensuite la pente de la dernière rampe.
Le [lanceur](reprise.patch) garde en mémoire les observations jusqu'à
23 h incluses. Il publie le témoin avant d'accepter une autre consigne
sur l'entrée standard. Le [pilote externe](../../../../model/stock60.md)
demande chaque sonde ou proposition à partir des journées relues.
Aucune commande de l'archive ne lui est fournie.

La [session Rust](../../../../../../back/crates/gazflow-core/src/transient/step_control/stock.rs)
emprunte le même réseau, la même configuration et le même état initial.
Elle contrôle l'empreinte du réseau, de cet état, des options, du régime
d'évaluation thermodynamique, des instants de sortie et du calendrier.
Seule la pression de `source_11` au dernier instant est exclue de cette
empreinte. Les débits imposés à 24 h en font partie. Le calendrier doit
avoir 25 points horaires et 24 segments linéaires, sans limite gauche
distincte, événement conditionnel ni changement de recette ou de
température d'injection.

L'intégrateur ne crée un point de reprise qu'après un pas accepté à
82 800 s. Le dernier échantillon porte les masses cumulées, modes,
écarts de température et parcelles. La session conserve également
la durée du dernier pas, la prochaine durée proposée, les compteurs,
les diagnostics et les facteurs de Newton. Les facteurs restent privés
et ne sont pas inclus dans le condensat du point. Aucun fichier de
reprise externe n'est accepté. Les reprises conservent les temps absolus,
les ruptures et la fin à 86 400 s. L'assemblage de la journée recopie
les observations du témoin jusqu'au gel puis ajoute uniquement les
nouveaux pas.

Le partage est limité au mode imposé TR-BDF2 à 75 s, avec transport de
qualité et relaxation thermique. Il exclut les plafonds locaux, le pas
initial imposé, le raffinement après rupture et la session C12.
Une incompatibilité des entrées ou une reprise indisponible entraîne
un calcul complet. Une correction de front encore active à 23 h
empêche la capture. Une erreur de calcul interrompt l'essai. Le
[contrôle](regler62.py) distingue un repli complet d'un suffixe et
n'accorde le gain de cinq préfixes que si les cinq ont été réutilisés.

## Vérification

Les [traces du lot 60](../pilotage60/stock.json) ont 1 179 pas acceptés
par journée à 75 s, dont 1 126 jusqu'à 23 h. Le dernier de ces pas
dure 30,475537 s. Le suivant dure 60,951075 s. Un redémarrage direct
à 75 s changerait donc la grille. Les trois sondes et deux propositions
doivent chacune calculer les 53 derniers pas. Le lanceur ferme la
session avant la confirmation. Il lance ensuite deux processus
distincts de `sources59` pour la confirmation à 75 s et la vérification à
37,5 s. Ces processus recalculent chacun le permanent et toute la journée.

| Travail attendu | Témoin | Sondes et propositions | Confirmation | Vérification |
|---|---:|---:|---:|---:|
| Journées | 1 | 5 | 1 | 1 |
| Pas observés | 1 179 | 5 895 | 1 179 | 2 325 |
| Pas recalculés | 1 179 | 265 | 1 179 | 2 325 |
| Pas repris | 0 | 5 630 | 0 | 0 |

La relecture conserve les [contrôles du lot 60](../pilotage60/controle.py),
dont 100 728 pressions horaires, cinq débitmètres par pas, le bilan
recalculé à chaque pas et les compteurs de limites. Le plafond de bilan
reste à 10⁻⁷ kg. Les seuils de restitution restent strictement inférieurs
à 0,05 kg puis 1 kg. Pour chaque reprise on vérifie aussi le point, les
durées de part et d'autre du gel, les empreintes des entrées et des
observations gelées et le décompte des étages résolus. Une fois la
campagne terminée, les historiques et décisions doivent être identiques
au registre du lot 60. L'empreinte de trajectoire couvre la journée
complète, sauf le temps de calcul et la mémoire. L'instrumentation de
reprise est enregistrée séparément sous `work62`.

Le critère de fidélité numérique `qualified` est indépendant de la
cible de durée de 3 600 s. `integration_s` additionne les durées des
intégrations instrumentées, comme au lot 60. `wall_s` mesure la campagne
depuis le premier contrôle des entrées jusqu'au verdict du pilote, avec
permanents, écritures et relectures, hors compilation. En relecture seule,
la durée murale d'origine et les empreintes des exécutables ne peuvent
pas être rétablies. La comparaison porte sur deux chemins du même
simulateur et un scénario construit. Il manque des mesures synchronisées
sur ce réseau pour juger la précision physique du stock.

## Campagne série

Le [registre](registre62.json) reproduit les observations et les décisions
des huit calculs du lot 60. Le point de 23 h comprend 11 rejets et
2 262 étages implicites déjà résolus. Chaque calcul du suffixe ajoute
53 pas acceptés, trois rejets et 109 étages. Sur les 10 578 pas observés,
5 630 sont repris et 4 948 sont calculés. Le nombre d'étages effectivement
résolus passe de 21 258 à 9 948. Le bilan maximal vaut 1,3494 × 10⁻⁸ kg.

| Étape | Durée d'intégration (s) | Variation de stock (kg) |
|---|---:|---:|
| Témoin à 75 s | 1 030,53 | −1 330,794304 |
| Première sonde | 68,10 | −1 318,327701 |
| Première proposition | 70,13 | −1,451416 |
| Sonde basse | 67,68 | −13,890762 |
| Sonde haute | 86,19 | +10,987371 |
| Seconde proposition | 85,65 | −0,000011 |
| Confirmation à froid à 75 s | 1 320,56 | −0,000011 |
| Vérification à froid à 37,5 s | 2 039,96 | −0,759551 |

Les cinq suffixes cumulent 377,75 s. Les intégrations durent 4 768,80 s
au total, contre 7 729,72 s dans l'archive du lot 60. Le temps mural
de **4 785,17 s dépasse la cible de 3 600 s**. Les deux campagnes ont
eu lieu à des dates et sous des charges différentes. Les compteurs
établissent la quantité de travail évitée. La différence de durée ne
permet pas d'isoler le seul effet de la reprise.

Le témoin et les suffixes utilisent le parcours indexé séquentiel du
[transport](../../../../model/transport63.md). Pour cette première campagne
les deux processus froids utilisent le lanceur `sources59` et le moteur
de `3c6fa3e8`, avant les changements du transport. Les empreintes des
exécutables figurent dans le registre. La comparaison couvre donc aussi
le changement de parcours. Pour retrouver cette combinaison, construire
`sources59` dans une copie séparée à cette révision et passer son chemin
à `--cold`. La recette ci-dessous construit les deux lanceurs avec le
moteur réuni. L'identité des huit trajectoires reste exigée.

## Reproduire

Dans une copie jetable, générer `sources59.rs` selon la
[recette précédente](../fenetre59/README.md#reproduire). Depuis la racine
du dépôt, le script suivant ajoute deux exemples jetables. Il fixe explicitement
le mode indexé séquentiel sur les deux lanceurs pour reproduire le
réglage mesuré, car le noyau conserve le chemin historique par défaut.

```bash
sh docs/science/validation/transient/c05/reprise62/preparer.sh
```

Sous le [budget CPU](../../../../../testing/cpu-budget.md), monter le corpus
dans `/app/back/dat` et les amorces `i1590.json`, `i1590-seed.json` dans
`/evidence/reference/s2/inputs`. Réserver un répertoire de résultats vierge
en dehors de ces entrées. Dans le conteneur backend, exécuter les commandes
suivantes.

```bash
set -eu
cd /app/back
d=/app/docs/science/validation/transient/c05/reprise62
out=/evidence
export RAYON_NUM_THREADS=2 OMP_NUM_THREADS=1 GAZFLOW_MAX_THREADS=2 CARGO_BUILD_JOBS=2
export RUSTFLAGS="-C target-cpu=native"
cargo build --release --locked -p gazflow-io --example froid62
cargo build --release --locked -p gazflow-study --example stock60
cargo build --release --locked -p gazflow-io --features gazflow-core/c12-prefix --example reprise62
b=target/release/examples
python3 -B "$d/regler62.py" dat "$out" "$b/stock60" --simulate "$b/reprise62" --cold "$b/froid62" > "$out/registre62.json"
python3 -B "$d/regler62.py" dat "$out" "$b/stock60" > "$out/relecture62.json"
python3 -B "$d/test_reprise62.py"
cargo test --locked -p gazflow-core --features c12-prefix --lib transient::step_control::stock
```

Les tests Rust comparent aussi chaque échantillon du suffixe au rejeu
complet d'une conduite avec parcelles, puis vérifient les changements
de commande, de grille, d'état et de tolérance. Les tests Python
distinguent le repli du partage, refusent une preuve incohérente et
vérifient qu'une nouvelle écriture préserve la trace précédente.

## Vérification parallèle facultative

Le mode `--parallel-verification` change l'ordonnancement des deux
dernières journées. Après la demande de confirmation du pilote, le
[lanceur](froid62.py) ferme la session de reprise et démarre les deux
processus froids avec les mêmes commandes. Ils recalculent chacun
le permanent et 24 h, avec un plafond de 75 s pour la confirmation
et de 37,5 s pour la grille fine. Chaque processus utilise un CPU
distinct et un seul fil Rayon. Les calculs du témoin et des sondes
restent séquentiels entre journées, avec deux fils Rayon disponibles.

La journée fine attend dans un répertoire temporaire, même si elle
se termine en premier. La confirmation est relue et soumise au
pilote. Seule une nouvelle demande explicite du pilote pour le même
candidat, le même programme et le plafond de 37,5 s permet de
publier et de relire la seconde journée. Une divergence ou un refus
de confirmation empêche sa publication. Le lanceur interrompt les
processus restants et supprime les résultats temporaires en sortie.
Le réglage ne reçoit donc jamais d'information de la grille fine.
Un refus à l'une des deux étapes exclut la qualification.

### Résultat de la deuxième campagne

Le [registre parallèle](parallele62.json) donne un temps mural de
**2 258,30 s**, soit 37 min 38 s, sous la cible de 3 600 s. Les huit
trajectoires et les décisions du pilote sont identiques à celles du
registre série. Les cinq reprises économisent toujours 5 630 pas.
Le défaut de bilan maximal reste de 1,3494 × 10⁻⁸ kg. La variation de
stock vaut −0,000011 kg à la confirmation et −0,759551 kg à pas fin.

| Durée (s) | Campagne série | Campagne avec vérification parallèle |
|---|---:|---:|
| Intégration du témoin | 1 030,53 | 725,10 |
| Intégration des cinq suffixes | 377,75 | 255,95 |
| Confirmation à 75 s | 1 320,56 | 1 042,00 |
| Vérification à 37,5 s | 2 039,96 | 1 267,36 |
| Somme des intégrations | 4 768,80 | 3 290,41 |
| Recouvrement des deux processus froids | 0,00 | 1 044,25 |
| Temps mural de la campagne | 4 785,17 | 2 258,30 |

Les processus de confirmation et de vérification ont été affectés
respectivement aux CPU 1 et 6. Les deux ont reçu les mêmes commandes que
la proposition retenue. Le journal de la campagne confirme que le pilote
a accepté la confirmation avant de demander la lecture de la grille fine.

La différence de temps mural entre les deux passages atteint 2 526,87 s.
Le recouvrement mesuré en explique une partie. Les deux exécutables de
simulation ont aussi été recompilés. Cette fois, la confirmation et la
vérification utilisent le même moteur de transport que le témoin et les
sondes. La durée du témoin, calculé avant le lancement de la paire, baisse
déjà de 305,43 s. Les conditions de charge peuvent varier. Ces deux
passages ne permettent donc pas d'attribuer le gain à une seule cause
ni de garantir le délai sur une autre machine.

### Reproduire la vérification parallèle

Pour reproduire cette variante, réserver une autre destination, avec
les mêmes amorces. Utiliser les deux exemples construits à partir du
même arbre. Dans le conteneur, la commande doit disposer de deux CPU
en affinité et d'un quota cgroup v2 de deux CPU. Le garde-fou vérifie
ces valeurs, la capacité hôte déclarée, la réservation des deux places
de simulation et le nombre de fils avant le témoin et à la confirmation.
Conserver la valeur de `GAZFLOW_CPU_HOST_CAPACITY` donnée par le
lanceur de budget, égale à 22 sur la machine de mesure.

```bash
export GAZFLOW_CPU_QUOTA=2 GAZFLOW_MAX_CONCURRENT_SIMULATIONS=2
export GAZFLOW_MAX_THREADS=2 RAYON_NUM_THREADS=2
export OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1
pair=/evidence/parallele62
mkdir -p "$pair/reference/s2/inputs"
cp "$out/reference/s2/inputs/i1590.json" "$out/reference/s2/inputs/i1590-seed.json" "$pair/reference/s2/inputs/"
python3 -B "$d/regler62.py" dat "$pair" "$b/stock60" --simulate "$b/reprise62" --cold "$b/froid62" \
  --parallel-verification > "$pair/registre62.json"
python3 -B "$d/regler62.py" dat "$pair" "$b/stock60" > "$pair/relecture62.json"
python3 -B "$d/test_froid62.py"
```

Le champ `parallel_verification` consigne le numéro du CPU, l'empreinte
des commandes et les temps de début et de fin de chaque exécution
froide, en secondes depuis le lancement de la paire. La durée de
recouvrement couvre aussi les opérations sur les fichiers. Elle
doit être positive. La somme `integration_s` additionne toujours
les durées des deux simulations. Seule `wall_s` mesure le délai de
la campagne avec leur exécution en parallèle. Une relecture des
traces seules ne permet pas de mesurer ce recouvrement.
