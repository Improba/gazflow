# B14 · Équilibre à l’instant zéro avec compression

Le [banc journalier](journee.md) impose à chaque variante son propre départ
stationnaire. Le contrôle réévalue le système transitoire au point de départ,
dérivées temporelles nulles. Il compare le résidu normalisé, l’écart relatif
de pression et l’écart relatif de masse volumique au seuil de 10⁻⁸, puis le
déséquilibre relatif de masse au seuil de 10⁻¹². Ces seuils sont ceux de
`SolverOptions::default()`. La convergence du stationnaire et la poursuite
du calcul sur 24 h ne suffisent chacune qu’à vérifier une partie de la recette.

## Origine et correction

Les pressions, débits et masses volumiques des conduites sont disponibles
dans l’état initial. Pour une station équipée en service, il faut aussi les
inconnues algébriques locales. La préparation de Newton initialise les
vitesses à leur valeur nominale, le combustible à l’aspiration à zéro, les
débits en parallèle à parts égales et les pressions intermédiaires suivant
une progression géométrique. Réutiliser cette estimation pour tester le
stationnaire revient à évaluer une autre configuration physique. Une vitesse
peut alors manquer sa consigne et le bilan de masse ignorer le prélèvement
de la station.

Le calcul stationnaire conserve désormais les inconnues locales en SI,
avec la configuration et le nom de chaque inconnue, y compris les variables
de recyclage lorsque le circuit existe. Le contrôle à zéro les remet à
l’échelle dans sa propre copie du vecteur et assemble à nouveau les équations
avec les conditions du calendrier. Ni la commande ni les résidus ne sont
recopiés du stationnaire. La préparation de Newton des pas reste inchangée.

Le champ JSON facultatif `TransientState.stationary_station_values` est omis
quand il est vide, en particulier après un pas accepté. Le rapport de station
publié garde sa forme. Les profils et les anciens états sans ces inconnues
restent lisibles et utilisent l’estimation de départ historique pour le
diagnostic. Elle peut encore donner un faux négatif sur une station équipée.
Pour ces états, refaire le stationnaire permet de retrouver les valeurs
physiques. Les constructions explicites de la structure Rust doivent
initialiser le champ, par exemple avec `Default::default()` pour un profil.

Une station inconnue, une valeur non finie ou un ordre d’inconnues incohérent
dans une configuration conservée provoquent une erreur. Si une configuration
change à zéro, les anciennes valeurs de cette station ne sont pas injectées
et l’équilibre ne peut pas être certifié. Une nouvelle consigne dans la même
configuration reste soumise au calcul du résidu. Comme pour les autres
départs hors équilibre, le calcul transitoire peut poursuivre l’étude.

## Reproduction

Utiliser le conteneur backend limité de la [recette](journee.md) et lancer
les tests successivement depuis `/app/back`. Seul le second requiert le
corpus GasLib.

```sh
cargo test --locked --release -p gazflow-core --test transient_station station_departure_uses -- --test-threads=1
cargo test --locked --release -p gazflow-io --test transient_day_active active_day_initial_equilibrium -- --ignored --nocapture --test-threads=1
```

Le [premier essai](../../../../../back/crates/gazflow-core/tests/transient_station.rs)
emploie une machine à piston, avec entraînement électrique puis à gaz.
Il vérifie le passage par JSON, l’équilibre après restitution, l’identité
des échantillons acceptés avec et sans le champ, et le rejet des valeurs
incohérentes. Une consigne ramenée de 40 à 39,9 kg/s et une vitesse majorée
de 1 % doivent chacune empêcher le diagnostic positif.

Le [second essai](../../../../../back/crates/gazflow-io/tests/transient_day_active.rs)
compare octet par octet les conditions sérialisées du stationnaire et du
calendrier à zéro sur les trois variantes du réseau à 40 nœuds. Il demande
300 s de simulation pour faire calculer le diagnostic initial par la voie
ordinaire. Chaque ligne `B14-INITIAL` contient l’empreinte des conditions,
le nombre de mailles, les grandeurs de station, les deux rapports de résidus,
les écarts de pression et de masse volumique et les seuils. Le test s’arrête
au premier refus. La journée et son rejeu restent à contrôler séparément.

## Résultats du contrôle à zéro, 17 décembre 2026

Le témoin sans correction s’est arrêté au premier refus, sur le cas
nominal de GasLib-40. L’équation du combustible de `compressorStation_4`
porte le plus grand résidu. Le régime stationnaire donne 63,236111 kg/s à
l’entrée de cette station, 63,092182 kg/s à la sortie et 0,143929 kg/s
prélevé à l’aspiration. Mettre ce dernier débit à zéro dans le contrôle
initial crée un défaut de continuité.

| Départ sur 40 nœuds | Résidu normalisé stationnaire | Résidu normalisé à zéro | Déséquilibre relatif de masse à zéro | Équilibre |
|---|---:|---:|---:|---|
| Nominal, avant correction | 1,110 × 10⁻¹⁵ | 2,279 × 10⁻³ | 1,139 × 10⁻³ | Refusé |
| Nominal, après correction | 1,110 × 10⁻¹⁵ | 1,110 × 10⁻¹⁵ | 1,044 × 10⁻¹⁶ | Vérifié |
| Pointe, après correction | 1,110 × 10⁻¹⁵ | 1,110 × 10⁻¹⁵ | 1,044 × 10⁻¹⁶ | Vérifié |
| Indisponibilité, après correction | 1,955 × 10⁻¹⁴ | 1,955 × 10⁻¹⁴ | 9,674 × 10⁻¹⁷ | Vérifié |

Les quatre évaluations utilisent 580 mailles, 2 km au plus, et la même
consigne de 7 000 tr/min sur la machine 4. Dans chaque cas, les
conditions du calendrier à zéro sont identiques aux conditions de son
stationnaire. Les écarts relatifs de pression et de masse volumique sont
nuls. Après correction, le contrôle sans itération retrouve à chaque fois
le résidu et le déséquilibre de masse du stationnaire. La pointe et le
nominal partagent le même état à zéro. L’indisponibilité de la source 2
change l’état initial et le prélèvement de combustible, à 0,141909 kg/s.

Le contrôle indépendant sur machine à piston a réussi, y compris les
refus et le test d’identité des échantillons acceptés. Ces essais ciblés
ne qualifient ni les 24 h ni les autres topologies du banc.

| Élément contrôlé | SHA-256 |
|---|---|
| Conditions nominales à zéro, avant et après correction, et pointe à zéro | `7e5cad188bf205a73aed86ddb74ed679c7b863dfaf190de0250ea32ca46e5e26` |
| Conditions à zéro avec indisponibilité | `4061444cef80668e1a1bcdde4b9dfcf63112f23ef5da30b6fe95d7f6243d9255` |
| Journal du témoin refusé | `47d0b768b538d5493c76cf8a257fae2c7da9d6c8c4988bbf483e300020b2b966` |
| Journal des deux tests après correction | `47af2f132fa8245dd7f4939f2552aaa93d846f301d55679a7e7c79d86a5a8f57` |

## Contrôle des journées originales après correction

Le 17 décembre 2026, deux invocations distinctes du test long
`active_day_matrix` en profil release ont reproduit les neuf lignes
de résultat à l’identique, durées exclues. La comparaison au premier
passage historique ne trouve qu’un champ modifié hors durée sur chacune
des cinq journées terminées. Le champ `outcome.initial_equilibrium`
passe de faux à vrai sur les deux journées terminées du 11 et les trois
du 40. Les empreintes de trajectoire, les bilans et les marges sont
inchangés, tout comme les motifs des quatre échecs de départ.

| GasLib-40 | Pas | Marge minimale de pression (Pa) | Variation de stock (kg) | Bilan signé (kg) |
|---|---:|---:|---:|---:|
| Nominal | 288 | 2 082 097 | +14 041,31 | −2,02 × 10⁻⁹ |
| Pointe | 288 | 2 082 803 | +12 156,93 | +1,09 × 10⁻¹⁰ |
| Indisponibilité | 288 | 2 101 325 | +19 733,10 | −4,23 × 10⁻¹⁰ |

Les trois cas ci-dessus satisfont les contrôles du [banc de 24 h](journee.md).
Ils ne démontrent pas la faisabilité d’un seul plan commençant dans un état
commun. Chaque variante dispose de sa propre initialisation. Le 11 nominal
et en pointe dépasse encore 10⁻⁷ kg de bilan signé, avec respectivement
6,73 × 10⁻⁷ et 8,08 × 10⁻⁷ kg. La marge de pression en pointe est
négative de 330 013 Pa. L’indisponibilité du 11 et les trois études du
135 ne démarrent pas. Les deux invocations du test global ont donc signalé
un échec, et le lecteur comparatif a confirmé le même refus dans les deux cas.

| Journal complet | SHA-256 |
|---|---|
| Avant correction | `22e0b60227fb69085be942a75eeb2a114af652be53710f2a74129c7933c8eba9` |
| Après correction, premier passage | `21e3a2a1a10e5bdad6353b07ccf3d4e3803a00a79968e09078d9886b392f096e` |
| Après correction, second passage | `1fdb24851f8321adcc4d03815ec8e0909d21192ccb4e3422af019a94f0ef8181` |
