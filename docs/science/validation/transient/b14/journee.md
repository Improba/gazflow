# B14 · Journée avec compression sur les trois réseaux complets

Cette recette vérifie un calcul hors ligne sur 24 h et son rejeu à froid. Les débits et les commandes d’étude sont synthétiques. Les réseaux publics fournissent topologie, bornes et cartes de machines. Ils ne fournissent aucune chronique dynamique de référence. Une réussite ne qualifie ni une nomination commerciale, ni l’interface de préparation d’une étude, ni le stockage en réservoir.

## Entrées fixées avant les calculs

Le [test Rust](../../../../../back/crates/gazflow-io/tests/transient_day_active.rs) importe les trois fichiers GasLib de chaque réseau et vérifie leurs empreintes contre les cas de [service](../../stations/service.md) et de [comparaison stationnaire](../../stations/README.md). Il conserve tous les nœuds, conduites, stations et vannes. Les commandes et la sollicitation varient selon le tableau.

| Réseau | Alimentation et demande de base | Compression nominale | Indisponibilité pendant 24 h |
|---|---|---|---|
| 11 nœuds, 11 arcs | [Étude de service](../../stations/gaslib11-service.json), pression absolue de 6 MPa à entry01 | CS01 à 4 100 tr/min et CS02 à 5 500 tr/min, configuration 1 | Groupe CS01 indisponible, by-pass ouvert, CS02 en service |
| 40 nœuds, 45 arcs | 40 % des débits de la nomination, source_1 à 6 MPa absolus | Station 4 à 7 000 tr/min, config_1 | Injection de source_2 nulle |
| 135 nœuds, 170 arcs | 40 % des débits de la nomination, source_1 à 6 MPa absolus | Station 2 à 5 000 tr/min, config_1 | Injection de source_2 nulle |

Sur 40 et 135, les autres stations restent en by-pass. Le facteur 0,40 et les vitesses sont des hypothèses destinées à solliciter une machine sur un transfert positif. Sur chaque réseau, l’entrée à pression fixée fournit le complément de débit, combustible compris. L’indisponibilité est connue avant l’initialisation. Chaque cas part de son propre équilibre. Un échelon de panne en cours de journée demanderait un essai distinct.

Le gaz idéal de l’étude de service a une densité normale de 0,785 kg/m³ à 101 325 Pa et 273,15 K. Le rapport des capacités thermiques vaut 1,3. Températures de ligne et ambiante de 288,15 K, PCI de 50 MJ/kg pour les entraînements à gaz. Frottement de Nikuradse, isotherme, sans transport de composition. Profil de retrait aux heures entières interpolé linéairement, avec s = sin(2πt/86 400). Les cas nominal et indisponibilité multiplient les retraits par 1 + 0,01 s. La pointe ajoute 0,02 max(0, s), soit 3 % au-dessus de la base à 6 h. Les autres injections imposées restent fixes. TR-BDF2 à pas imposé plafonné à 300 s, mailles de 2 km au plus, réductions du pas consignées.

## Contrôles et lecture du rapport

Les critères s’appliquent séparément à chaque cas.

* L’état initial doit être en équilibre. L’intégration atteint 86 400 s avec les 24 sorties horaires et tous les pas acceptés détaillés. Le journal conserve les réductions du pas, les extrema et le dernier état de bilan même après un arrêt numérique.
* Chaque pression nodale et chaque pression maximale de conduite est confrontée aux bornes SI avec 1 Pa de tolérance. Les débits de nœuds, d’arcs et des points de conduite utilisent 10⁻⁶ kg/s. Le champ `margins` conserve, pour chaque borne, la marge minimale signée et le premier instant où elle est observée, état initial inclus. `failures` date les premières violations au-delà de la tolérance. Le tableau affiche la plus petite marge de pression du réseau, toutes bornes confondues.
* Les groupes commandés doivent produire une compression avec puissance, débit livré et combustible positifs. Le contrôle du bilan de station à 10⁻⁶ kg/s distingue le combustible prélevé à l’aspiration de celui prélevé sur un autre nœud. Un avertissement du moteur, une limite de machine violée, une couverture incomplète ou un changement du mode prévu entraînent un refus. Le champ `balance.stations` restitue pour chaque limite la marge minimale, l’unité, le sujet, les compteurs d’observation, d’activation et de violation, ainsi que l’heure de la première violation sur les pas acceptés.
* Le stock est la masse de gaz dans les conduites. Le contrôle recalcule la somme des volumes de cellules multipliés par la moyenne des densités aux deux extrémités, avec une tolérance relative de 10⁻¹⁰ pour la sommation. Le bilan signé cumulé du moteur est limité à 10⁻⁷ kg, comme pour le [profil journalier](../../../../../back/crates/gazflow-io/tests/support/day_profile.rs). La différence entre variation de stock et flux net intégré doit rester inférieure ou égale à 10⁻⁷ kg plus 10⁻¹⁰ du stock initial. La somme absolue des résidus est publiée séparément. La quadrature utilise le champ de densité issu du calcul et le flux intégré vient du moteur. Elle ne constitue pas une trajectoire hydraulique indépendante.
* Le rapport affiche le dernier stock connu et la variation sur le préfixe calculé. Seule une fin à 86 400 s permet de parler de stock final. Des stocks ou demandes différents interdisent de conclure à une économie de combustible. Le banc ne fixe aucun objectif économique de stock.
* L’empreinte de trajectoire est le SHA-256 de la liste sérialisée des empreintes SHA-256 de chaque tuple (instant, état accepté, rapports des stations), dans l’ordre des pas. Le rejeu compare les neuf lignes en entier, hors durée de calcul. Une répétition identique d’un cas refusé conserve ce refus.

## Reproduction sans édition manuelle de données

Récupérer le [corpus d’import](../../../../../scripts/fetch-import-corpus.sh), puis vérifier le [budget CPU partagé](../../../../plans/plan-implementation-simone.md#calcul-multicœur-et-vectorisation) avant tout calcul. Dans le conteneur backend limité, depuis `/app/back`, lancer la première commande puis exécuter la seconde deux fois dans des processus distincts. Capturer les deux flux et conserver le statut de chaque processus, avec un journal neuf par exécution.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_active
cargo test --locked --release -p gazflow-io --test transient_day_active active_day_matrix -- --ignored --exact --nocapture --test-threads=1
```

Le test long poursuit la matrice après un refus, puis signale l’échec. Lire les journaux même en cas d’échec. Depuis la racine du dépôt, avec les chemins des deux journaux dans `JOURNAL` et `REJEU`, lancer les contrôles ci-dessous. Omettre `--replay` et sa valeur pour un premier diagnostic.

```sh
A=docs/science/validation/transient/b14
python3 -B -m unittest discover -s "$A"
python3 -B "$A/check_active_day.py" "$JOURNAL" --replay "$REJEU"
```

Un code 1 du lecteur indique au moins un refus du banc. Le code 2 signale un journal illisible, une matrice incomplète, des entrées incompatibles ou un rejeu différent. Toute conclusion positive exige les deux processus Rust et le lecteur terminés avec succès. Les temps comprennent l’import, le calcul, les contrôles et les empreintes. Ils ne mesurent pas la cible de performance D14.

La [vérification de la station 4](station40.md) recalcule localement le refoulement et le combustible sur GasLib-40. Elle prend comme donnée la pression d’aspiration publiée par le banc.
