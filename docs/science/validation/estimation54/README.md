# D02 · Retrouver plusieurs injections manquantes à partir des pressions

La méthode optionnelle [`MeshEstimator::estimate_with_pressure_recovery`](../../../../back/crates/gazflow-study/src/state_estimation/mesh/recovery.rs)
traite un instant du rejeu D01. Elle concerne le
[réseau horizontal passif](../../model/estimation-d02-mesh.md) à topologie
et coefficients connus. Si tous les compteurs d’injection sont disponibles,
elle restitue exactement l’instantané ordinaire. Les appels existants à
`estimate` conservent leurs critères de refus, y compris en fenêtre.

## Quand peut-on remplacer un compteur par un manomètre ?

La référence et chaque nœud privé de compteur doivent disposer d’une
pression absolue ponctuelle reçue à temps, de qualité bonne, avec une
incertitude strictement positive. Les autres injections sont mesurées ou
nulles par construction. Une injection suspecte reste utilisée avec un
écart-type triplé. Une mesure mauvaise ou absente, une moyenne ou une
valeur encore en transit ne peut fournir la donnée courante.

On note R l’ensemble des nœuds dont on fixe la pression. Ailleurs, on
impose le bilan de masse. Cette condition d’observabilité est suffisante.
Un manomètre situé ailleurs pourrait parfois compléter le système, mais
cette méthode ne vérifie pas le rang de telles configurations. Elle refuse
alors le réseau entier et indique les nœuds sans ancrage dans
`unanchored_nodes`. Le moteur ne remplace jamais une pression manquante
par une valeur ancienne pour déduire une injection.

## Calcul et unicité

Le [solveur de mailles](../../../../back/crates/gazflow-study/src/state_estimation/mesh.rs)
construit une forêt par parcours en largeur depuis toutes les racines R.
Pour N nœuds et M conduites en service, la forêt a N − |R| branches.
En remontant les injections imposées jusqu’aux racines, on obtient un
premier débit équilibré aux nœuds hors de R. Chaque conduite hors forêt
ajoute une direction indépendante de correction, soit M − N + |R| au
total. Chaque direction conserve tous les bilans imposés. Elle parcourt
une boucle dans un même arbre ou un chemin entre deux racines.

Pour un débit orienté q, on note bᵣ(q) la somme des débits sortant de
la racine r moins les entrants. Sur les débits respectant les bilans
imposés, le potentiel s’écrit

```text
Φ(q) = Σᵢ Kᵢ |qᵢ|³ / 3 − Σᵣ∈R pᵣ² bᵣ(q)
```

Le terme linéaire conserve la stricte convexité et la croissance vers
l’infini du potentiel. Le minimum est unique. Pour une direction orientée
c allant de a à b, sa dérivée s’annule lorsque

```text
Σᵢ cᵢ Kᵢ qᵢ |qᵢ| = pₐ² − pᵦ² = T
```

Pour une boucle on prend T = 0. La correction δ le long de c se cherche
par dichotomie entre −H et H, avec H = max |qᵢ| + √(|T| / max Kᵢ)
sur le trajet. Aux deux extrémités, tous les termes orientés sont de même
signe et celui de plus grand K couvre à lui seul |T|. Aucun calcul ne
divise par q. La fermeture simultanée conserve le plafond de 256 passages,
avec pour chaque direction la tolérance 64 ε max(1 Pa², |T| + Σᵢ Kᵢ qᵢ²)
sur les branches du trajet. Une non-convergence entraîne un refus numérique.

Les pertes le long des arbres donnent les pressions intérieures. Toute
pression non positive ou non finie invalide la résolution. L’injection
retrouvée à chaque racine vaut bᵣ(q). Le résidu nodal à une racine vérifie
donc seulement la cohérence du calcul. Le contrôle de précision des
injections utilise séparément la vérité analytique masquée.

## Incertitude et contrôle

Pour chaque entrée utilisée, pression ou injection, deux nouvelles
résolutions appliquent ± un écart-type. Pour chaque sortie, on additionne
les plus grands écarts absolus par entrée. Cette échelle locale tient
compte du changement possible du sens des débits. La demi-largeur publiée
vaut 1,96 fois cette somme. Une perturbation impossible bloque le résultat.
La règle `WideInterval` porte sur le seuil des pressions de l’étude. Il
n’y a pas de seuil d’acceptation automatique en kg/s.

Les manomètres supplémentaires exploitables restent exclus de l’ajustement.
Pour chacun, on compare la pression calculée à la lecture. Un écart supérieur
à quatre fois la racine de la somme des carrés de leurs échelles bloque la
publication de l’état et de toutes les injections. Le rapport sépare les
nœuds vérifiés (`checked_nodes`) de ceux en conflit (`conflicting_nodes`).
Sans témoin supplémentaire, une reconstruction reste possible. Une erreur
commune aux manomètres ou un biais sur une frontière peuvent alors passer
inaperçus. Un conflit ne désigne pas le capteur fautif.

La liste `excluded_sensors` et le diagnostic `FlowMissing` restent visibles
même en cas de succès. Le champ `recovered_injections_kg_s` contient
uniquement les injections reconstituées, indexées par nœud. La référence
reste dans `estimate.state.slack_injection_kg_s`. Le rejeu reste intact.

## Reproduction

Le [protocole](protocole.md) et les [tests](../../../../back/crates/gazflow-study/tests/multiloop_estimation/recovery.rs)
utilisent une vérité analytique synthétique, sans donnée GasLib. Depuis la
racine du dépôt, exécuter dans Docker

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-study --test multiloop_estimation --test mesh_estimation --test state_estimation -- --nocapture
```

## Résultats du 22 décembre 2026

Empreinte SHA-256 du protocole de développement avant implémentation,
`a832753388bd9d364dbcd5af5df20ae58729372c42e743c754416aeecb424c4b`.

Sur la série exacte, les deux injections manquent à chaque instant.
Les 48 états des trois configurations satisfont les tolérances, y compris
les reflux et les débits nuls. Sur une conduite unique à pressions égales,
le débit nul conserve une demi-largeur non nulle, contrôlée par inversion
analytique. Si la perturbation d’une pression atteint zéro, le calcul
refuse l’état.

Sur la série perturbée de 16 instants, les méthodes ordinaires instantanée
et en fenêtre refusent les 12 instants sans compteurs B et C. L’option
récupère 8 de ces 12 instants. Aux quatre instants où les deux compteurs
sont disponibles, le résultat reste celui de l’instantané ordinaire.
Les quatre refus restants ont des causes distinctes.

| Indice | Observation | Décision |
|---:|---|---|
| 5 | Pression de C reçue une seconde trop tard | Ancrage C absent |
| 6 | Pression de référence suspecte | Ancrage A refusé |
| 7 | Pression en B moyennée sur 60 s | Ancrage B refusé |
| 8 | Manomètre D décalé de +900 Pa | Conflit en D, aucune injection publiée |

Les erreurs et intervalles ci-dessous portent seulement sur les huit
instants récupérés. Le maintien conserve les dernières mesures disponibles
en B et C et le dernier instantané ordinaire en E.

| Grandeur masquée | Valeurs | Erreur absolue moyenne du maintien | Erreur absolue moyenne reconstruite | Erreur absolue maximale | Demi-largeur moyenne | Couverture observée |
|---|---:|---:|---:|---:|---:|---:|
| Injections B et C (kg/s) | 16 | 4,32206 | 0,02031 | 0,13285 | 0,20388 | 16/16 |
| Pression E (Pa) | 8 | 3 941,62 | 9,40 | 20,12 | 163,75 | 8/8 |

Sur cette exécution de développement, la moyenne des 16 appels à
`estimate_with_pressure_recovery` vaut 5,476 ms. Le profil de test Rust
est non optimisé dans un conteneur limité à deux CPU, avec un seul fil
d’essai. La mesure inclut les refus, les calculs ordinaires et les reprises,
et exclut la préparation des données ainsi que l’avancement du rejeu.
Elle ne fixe aucun budget de cycle.

Une contre-épreuve complémentaire, ajoutée après le protocole, déplace
le manomètre de D vers E, rétablit les compteurs B et C et masque
uniquement celui de E. Les pressions de référence et du terminal sont
séparées par la jonction D. Les 16 états exacts retrouvent la pression
en D à moins de 10⁻⁵ Pa et l’injection en E à moins de 10⁻⁸ kg/s.

Ces effectifs sont insuffisants pour valider une couverture à 95 %.
Les manomètres d’ancrage restent proches de la vérité sur les instants
récupérés. Le banc ne mesure ni les erreurs de coefficients et de topologie,
ni les effets du stock variable, des stations ou d’un régime transitoire.
La validation sur réseau instrumenté reste ouverte.
