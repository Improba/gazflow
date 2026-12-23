# Quotas CPU du serveur et des campagnes

## Choisir une enveloppe

Sur Linux avec cgroup v2, utiliser le [lanceur](../../scripts/cpu/budget.py)
depuis l’hôte du moteur Docker local. Le dépôt doit disposer de son image
backend et de son corpus. Le lanceur conserve les volumes et les ports du
projet. Il publie les ports uniquement sur demande. Il refuse une image
absente. La construction de l’image compte séparément dans le budget.

```bash
python3 -B scripts/cpu/budget.py --show --scenarios 2 --threads 32
python3 -B scripts/cpu/budget.py -- cargo test --locked -p gazflow-server --bin gazflow-back --test cpu_budget
python3 -B scripts/cpu/budget.py -- cargo test --locked -p gazflow-server --bin gazflow-back --test cpu_budget --features nlp-ipopt
python3 -B scripts/cpu/budget.py --service-ports --scenarios 2 -- cargo run --locked -p gazflow-server --features nlp-ipopt --bin gazflow-back
```

Le lanceur applique la [règle du plan](../plans/plan-implementation-simone.md#calcul-multicœur-et-vectorisation).
La capacité C est le minimum du nombre de processeurs accessibles par
affinité et des quotas CPU visibles de la tâche et de ses parents.
Pour C ≥ 2, le plafond cumulé est B = min(4, ⌊C/2⌋). En dessous de deux,
un travailleur reçoit un quota Docker de C/2, arrondi vers le bas pour
une période de 100 000 µs. Les quotas inférieurs à 0,01 CPU sont refusés.

Le pilote ordinaire partage B entre deux commandes dès que B ≥ 2.
La première part vaut ⌈B/2⌉, la seconde ⌊B/2⌋. Chaque commande conserve
sa part pendant toute son exécution, même si elle est seule. L’option
`--workers` peut encore la réduire. Le lanceur laisse Linux choisir les
processeurs parmi ceux accessibles au conteneur. Il ne fixe aucun cœur.

| Capacité C | Plafond cumulé | Quota de la part 0 | Quota de la part 1 |
|---:|---:|---:|---:|
| 1 | 0,5 | 0,5 | indisponible |
| 1,5 | 0,75 | 0,75 | indisponible |
| 2 | 1 | 1 | indisponible |
| 4 | 2 | 1 | 1 |
| 6 | 3 | 2 | 1 |
| 22 | 4 | 2 | 2 |

`--show` affiche la surcharge Compose de la part 0 sans prendre de place.
Pour une exécution, le lanceur prend la première part libre au moyen
d’un socket Unix abstrait par part dans l’espace de noms réseau Linux.
Les noms Docker `gazflow-backend-cpu-v2-0` et `gazflow-backend-cpu-v2-1`
empêchent la réutilisation d’une part dont le conteneur survit au lanceur.
Le lanceur refuse une part indisponible ou un conflit Docker sans arrêter
l’autre commande ni rejouer celle qui a échoué. Les ports de service et
les dossiers de travail partagés restent à coordonner séparément.

Ce partage couvre les lancements de cette version sur un même moteur
Docker local, à capacité hôte stable. Avant de changer de version ou de
quota hôte, vérifier la fin des anciens travaux. Les commandes directes,
la CI, les constructions d’image et les autres moteurs restent à compter
séparément. Le [contrôle fonctionnel C12](../science/validation/planning/c12.md)
fonctionne sous quota sans affinité imposée. Les mesures de temps de C12
conservent leur lanceur dédié, un masque identique au quota entier de
1, 2 ou 4 CPU et une mémoire bornée. Exclure les autres charges pendant
les mesures chronométrées.

## Démarrage du serveur

Sans lanceur, le serveur retient **tous les threads visibles sauf deux**, avec un
minimum d’un travailleur. `GAZFLOW_MAX_THREADS` fixe un autre maximum, ramené à
la capacité visible. Cette capacité combine l’affinité et les quotas cgroup v1
ou v2 sous Linux, et le nombre de processeurs logiques sous Windows. Voir le
[déploiement](../../deployment/README.md#nombre-de-threads).

`gazflow-back` calcule le plafond avant de créer les travailleurs Tokio
et Rayon et conserve l’affinité héritée. OpenMP, OpenBLAS et MKL reçoivent
chacun une limite de un fil. Si nécessaire, le serveur relance son propre
exécutable avec ces variables avant la création des travailleurs.

Le lanceur transmet `GAZFLOW_CPU_HOST_CAPACITY` avec C mesuré sur l’hôte,
`GAZFLOW_CPU_SHARE` avec le numéro de part et `GAZFLOW_CPU_QUOTA` avec
le quota de la commande. Dans le conteneur, il vérifie le quota effectif,
les processeurs accessibles et les limites de compilation, de test et de
simulation avant de transférer la main à la commande. Par défaut, il
demande une place de simulation et quatre fils, réduits au quota.
Sur C = 22 avec deux places demandées par commande, chacune reçoit deux
travailleurs et un fil Rayon.

Le serveur vérifie que le quota effectif reste dans B lorsque la capacité
hôte est déclarée. L’opérateur d’un lancement manuel est responsable de
la déclaration et du partage entre conteneurs. Sans déclaration, le
serveur applique la règle locale ci-dessus. Ce mode dimensionne les
travailleurs et ne garantit aucun plafond global de temps CPU.

Le serveur conserve par défaut deux places de simulation, réduites au
budget effectif. `GAZFLOW_MAX_CONCURRENT_SIMULATIONS` règle la demande.
Le même sémaphore couvre HTTP, les flux et le consommateur de la file
persistante. Une seule tâche de cette file s’exécute à la fois par
instance. Le groupe Rayon est commun au processus. Sa taille ne dépasse
pas la demande positive `RAYON_NUM_THREADS`. Sous le lanceur, elle ne dépasse
pas non plus le quotient entier du nombre de travailleurs par le nombre de
places. En mode local, elle vaut au plus le nombre de travailleurs moins les
autres places, car une étude attend pendant que le groupe calcule pour elle. Le quota Docker
borne le cumul des activités sur sa période, y compris les fils auxiliaires.
Le nombre de fils système en attente peut dépasser le nombre de CPU.

Si le budget est impossible à vérifier, le serveur garde les routes de
consultation et suspend les calculs. Ce cas couvre un `GAZFLOW_MAX_THREADS` invalide, une
déclaration hôte incompatible et une déclaration hôte sur un système sans
cgroup v2. Les nouvelles études et soumissions reçoivent
HTTP 503 avec le champ `cpu_budget`. En mode protégé, le contrôle d’accès
et le journal d’audit s’appliquent en amont. Sans IPOPT, les routes
dépendantes conservent leur réponse 501. La file ne réclame aucun travail
avant un démarrage doté d’un budget valable. Un préfixe existant
reste en base et devra être reproduit avant ajout de blocs. Les commandes
`backup` et `restore` restent disponibles. Les contrôles sont faits au
démarrage, redémarrer le service après changement des quotas hôtes.

## Contrôles sous charge

Sur l’hôte, exécuter `python3 -B -m unittest discover -s scripts/cpu -v`.
Pour le [témoin à deux clients](../../scripts/cpu/check_clients.py),
préparer un conteneur backend avec le quota de sa part, sans `cpuset`,
avec `--network none`, le binaire compilé, les répertoires usuels sous
`/app`, les fixtures du front et les fichiers GasLib-11. Déclarer la
capacité hôte mesurée comme ci-dessus. Dans le conteneur depuis
`/app/back`, lancer la commande suivante.

```bash
python3 -B /app/scripts/cpu/check_clients.py target/debug/gazflow-back
```

Le témoin contrôle l’affinité héritée, le mode quota et les valeurs de
`workers`, `slots`, `rayon` et `affinity_count` dans le journal du serveur.
Il utilise une base éphémère et un port aléatoire. Il demande deux
places et 32 fils, soumet une journée GasLib-11 en file puis la même étude
en HTTP et compare les résultats hors identifiant de publication. Les
observations de chevauchement concernent les demandes en cours. Elles ne
prouvent pas une exécution simultanée de deux solveurs. Le temps CPU cumulé
du processus est contrôlé entre le lancement HTTP et la fin des deux
réponses, avec deux tops d’horloge de tolérance et une période de 100 ms
pour un quota fractionnaire. Ce contrôle vérifie le plafond sur ce
témoin. Les comparaisons de débit entre répartitions, l’ordonnancement
adaptatif et les plateformes non Linux restent à qualifier.

### Essai sous quota du 17 décembre 2026

Sur le poste de 22 processeurs logiques, les 22 restent accessibles au
serveur. Le quota de deux CPU est vérifié dans le conteneur. Un calcul
indépendant en cours dispose de l’autre part de deux CPU. Avec 32 fils
Rayon et deux places demandés, le serveur utilise deux travailleurs,
deux places et un fil Rayon. Le témoin relève 115 échantillons de
chevauchement des demandes. Les résultats des 288 pas et 18 blocs
coïncident hors identifiant de publication. Le processus du serveur
consomme 6,73 secondes CPU en 3,615 secondes écoulées en profil debug.
Le test porte sur le plafond et la fidélité des résultats pendant une
autre simulation. Il ne mesure pas un gain de vitesse.

### Essai historique avec affinité fixe du 17 décembre 2026

Ce relevé concerne le lanceur précédent.

Sur le poste de 22 processeurs logiques, la demande de 32 fils Rayon et
de deux créneaux aboutit à un plafond commun de quatre CPU, avec affinité
sur 0, 1, 3 et 6. Le témoin relève 75 échantillons de chevauchement de
demandes. Les résultats des 288 pas et 18 blocs coïncident hors
identifiant de publication. Les traitements consomment 4,73 secondes
CPU en 2,922 secondes écoulées sur ce passage en profil debug. Ce
contrôle porte sur le respect du plafond et la fidélité des résultats.
