# Transport à débits fixes, lots 63 et 65

## Domaine et invariants

Le [mélange direct](transport58.md) s'applique quand les organes sans
stockage, orientés par les débits de la phase, forment un graphe sans
cycle et que les injections garantissent l'hétérogénéité. Les conditions
d'admission du lot 58 restent en vigueur. L'audit de livraison et les
parcelles avec enthalpie conservent leur chemin d'origine. Le stockage
hydraulique en relaxation peut, lui, utiliser le mélange direct si le
transport de composition ne porte pas d'enthalpie.

Pendant une phase à débits fixes, le [balayage indexé](../../../back/crates/gazflow-core/src/quality/transport/sweep.rs)
associe une fois chaque colonne à son débit et à sa règle locale de fusion.
Le premier front est le minimum des temps de vidange des parcelles
visibles. Pour les fronts suivants, chaque colonne recalcule ce temps
juste après le retrait et l'alimentation de ses deux extrémités. Les
colonnes ne lisent alors que les recettes nodales déjà calculées. Le
minimum peut donc être déterminé pendant ce parcours. L'horloge compensée
et le dernier échantillonnage des mélanges restent communs à tous les modes.

Le [mélange nodal](../../../back/crates/gazflow-core/src/quality/transport/forward.rs)
conserve les fractions reçues sur une entrée unique. Les deux termes du
bilan de chaque constituant y valent exactement le même produit du débit
massique et de la concentration. Un produit fini donne un résidu nul.
Un produit non fini déclenche le diagnostic complet. Sur une liaison
directe alimentée par un seul nœud, on réutilise ses concentrations
effectives dans la même base. Les jonctions conservent le calcul et
le contrôle par constituant du lot 58. Une arrivée de fractions identiques
incrémente directement la masse de la parcelle, avec le même contrôle
de dépassement numérique et sans modifier les signes des zéros.

Un retrait complet ou une fusion modifiant la composition visible
invalide les nœuds de sortie. Chaque bloc réutilise sa liste de conduites
modifiées. Une fois les deux blocs terminés, le mélange propage les
invalidations dans l'ordre topologique initial. Les échanges extérieurs,
le combustible, les défauts hydrauliques et les inventaires conservent
l'ordre initial de sommation. En cas de refus simultanés, l'erreur retenue
est celle de la première conduite dans l'ordre des identifiants. Le calcul
abandonne la copie de travail et laisse l'état de départ intact.

## Choix d'exécution

En Rust, la méthode `TransportState::set_execution` reçoit le choix
`TransportExecution` de l'application. Le noyau ne lit aucune variable
d'environnement. Les copies de l'état conservent le choix et partagent
le même groupe de travailleurs. Ce réglage est absent du format de
reprise. À la construction et après désérialisation, le noyau choisit
`Reference` jusqu'à une nouvelle sélection par l'application.

Le [lanceur de la campagne](../validation/transient/c05/calcul66/calcul.patch)
lit la variable facultative `GAZFLOW_TRANSPORT` pour comparer les modes
sur un même exécutable.

| Valeur du lanceur | Variante Rust | Parcours pour les phases admissibles |
| --- | --- | --- |
| `reference` | `Reference` | Parcours historique des colonnes, des fronts et du mélange. |
| `serial` ou variable absente | `Serial` | Balayage indexé séquentiel. |
| `parallel` | `Parallel(Arc<rayon::ThreadPool>)` | Deux blocs contigus à partir de 512 conduites si le budget le permet. Sinon, balayage indexé séquentiel. |

Les trois modes vérifient les identifiants avant de parcourir ensemble
les deux tables ordonnées des éléments et des débits. Après acceptation,
ils écrivent les nouvelles compositions à leurs clés existantes.

Le nombre 512 est un seuil d'ordonnancement, sans signification physique.
Le noyau ne crée aucun groupe de travailleurs. Il exige un groupe
explicite de deux travailleurs pour ce découpage. Un appel depuis un
travailleur Rayon reste séquentiel. Le lanceur de la campagne réserve
le groupe dédié au transport si `RAYON_NUM_THREADS=2` et si le budget
le permet. L'assemblage hydraulique et le transport interviennent
successivement. Le plafond de calcul vérifié par le lanceur vaut
$\min(4, \lfloor C/2 \rfloor)$, avec $C$ la capacité accessible au processus
ou la capacité hôte `GAZFLOW_CPU_HOST_CAPACITY` si un quota de conteneur
`GAZFLOW_CPU_QUOTA` accompagne cette déclaration. Un quota déclaré supérieur
au plafond interdit le découpage. La capacité visible, le quota éventuel
et `GAZFLOW_MAX_THREADS` doivent chacun permettre deux travailleurs par
place de simulation. Le nombre de places est
`GAZFLOW_MAX_CONCURRENT_SIMULATIONS` ou un par défaut pour la commande
isolée. Le [lanceur CPU](../../testing/cpu-budget.md) assure le
partage entre commandes et la limite de temps CPU du conteneur.
Avec la fonctionnalité `d14-timings`, les compteurs `transport_serial`
et `transport_two_blocks` identifient le parcours indexé effectivement pris.

## Contrôle de non-régression

Les [tests](../../../back/crates/gazflow-core/src/quality/transport/sweep_tests.rs)
comparent les états sérialisés et les bilans après chaque phase, avec
reprise entre les phases et deux inversions. Le témoin comprend deux
injections vers une jonction, une liaison directe, deux sorties, une
conduite qui se vide aux deux bouts, une autre alimentée aux deux bouts
et une conduite au repos. Deux conduites ont des classes affinées.
Des essais distincts imposent une capacité insuffisante sur plusieurs
conduites et des dépassements numériques de masse ou de flux molaire.
Le test de découpage force les deux blocs sur sept conduites et emploie
un seul travailleur si le processus ne dispose que d'un CPU. Un autre
test vérifie le repli pour un groupe de taille inadéquate, pour un
appel imbriqué et sous le seuil de 512 conduites.

La comparaison à l'algorithme historique contrôle l'identité numérique.
Elle ne fournit aucune mesure de terrain ni estimation de l'erreur de
discrétisation.

## Origine du choix des opérations

Le [profil instrumenté](../validation/transient/c05/calcul66/profil.patch)
de la révision `3c6fa3e8` couvre les 86 400 secondes simulées de la
nomination 1590 en relaxation, à pas maximal de 75 s, avec la
[commande combinée](../validation/transient/c05/pilotage60/README.md#contrôle-croisé-sans-nouvelle-correction).
L'empreinte de trajectoire des 1 179 pas acceptés reproduit celle du lot 60.
La simulation dure 1 876,811 s sur le poste partagé. Les 5 920 appels
à l'avance du transport cumulent 1 305,844 s, soit 69,6 % du total.
Ils comprennent 702 479 sous-intervalles à fronts fixes.

| Opération | Durée cumulée (s) | Part de l'avance |
| --- | ---: | ---: |
| Déplacement et fusion des parcelles | 604,285 | 46,3 % |
| Mélange | 483,157 | 37,0 % |
| Recherche du prochain front | 52,266 | 4,0 % |
| Échanges et défauts hydrauliques | 46,987 | 3,6 % |
| Inventaires | 13,332 | 1,0 % |
| Copie des colonnes | 9,281 | 0,7 % |

Les autres opérations, dont la préparation des plans, ne sont pas
ventilées. La portée `forward` est comprise dans `mix`. La portée
`transport` du pilote hydraulique ne couvre qu'une partie des appels
à `advance`. Les 216,743 s de Newton comprennent 106,844 s d'assemblage
et 48,628 s de factorisation. Ces durées expliquent la priorité donnée
au déplacement et au mélange. Pour mesurer le gain, le [contrôle de campagne](../validation/transient/c05/calcul66/performance.py)
compare les exécutions sur la journée entière après contrôle des trajectoires.

## Premier passage comparatif sur le poste partagé

Le [rapport de la journée](../validation/transient/c05/calcul66/performance.json)
retrouve sur chaque variante l'empreinte du lot 60, ses 1 179 pas,
un défaut maximal de bilan de 1,114 × 10⁻⁸ kg et une variation finale
du stock de −0,0418 kg. Aucun passage ne tient la cible de 300 s.

| Ordre et mode | Simulation (s) | Newton (s) | Portée `transport` (s) | Pic résident (Kio) |
| --- | ---: | ---: | ---: | ---: |
| 1. Indexé séquentiel | 1 564,741 | 203,571 | 533,990 | 504 752 |
| 2. Indexé à deux blocs | 1 766,162 | 206,427 | 613,172 | 505 172 |
| 3. Référence | 1 272,662 | 144,932 | 465,271 | 504 684 |

Le même exécutable a servi aux trois variantes. Les compteurs du
balayage indexé enregistrent 5 920 appels de chaque variante, pour
913,875 s en séquentiel et 1 037,423 s à deux blocs. La durée totale
augmente de 12,9 % entre ces deux passages. Le découpage reste facultatif.

L'indexation séquentielle prend 23,0 % de plus que la référence sur
ces deux passages. Cependant, les 2 374 résolutions de Newton prennent
aussi 40,5 % de plus en dehors du parcours modifié. Les conditions
d'exécution n'étaient donc pas comparables. Une répétition en ordre
alterné, avec le même processeur, est nécessaire pour décider si
l'indexation réduit la durée sur ce cas. Le profil détaillé précédent
utilise un autre binaire instrumenté et ne sert pas de référence de
vitesse.

## Comparaison en ordre alterné et choix par défaut

Sur le seul CPU 3, avec un fil Rayon et un même exécutable, les
[quatre passages](../validation/transient/c05/calcul66/abba.json)
reproduisent les 1 179 pas de la journée historique. Les temps de
référence, indexé, indexé puis référence sont respectivement de
1 156,60, 1 178,10, 828,05 et 930,72 s. Le calcul indexé coûte 1,86 %
de plus dans la première paire et 11,03 % de moins dans la seconde.
Les moyennes valent 1 043,66 et 1 003,08 s. Les deux passages indexés
à eux seuls diffèrent de près de 30 %. Le gain n'est pas reproductible
sur les deux paires. Le noyau conserve donc le parcours historique
par défaut. Le réglage des lanceurs reste explicite.
