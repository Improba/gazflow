# Plan d'amélioration GazFlow, décembre 2026

> **État au 6 décembre 2026.** Ce plan a été exécuté le 6 décembre 2026. Le résultat lot par lot figure dans la [section 5 du suivi des lots](plan-noyau-v2-lots.md#5-campagne-damélioration-du-6-décembre-2026). Restent ouverts :
>
> - B1, estimateur embarqué robuste : prototype de filtre de raideur essayé puis retiré, le doublement de pas reste le défaut ; B3 n'est pas commencé.
> - Cible de 2 s sur 24 h de GasLib-135 au pas maximal de 300 s : non tenue (environ 11,5 s après B2).
> - C1 : GasLib-4197 n'est toujours pas calculable de bout en bout, faute de composition publiée.
> - Premier étage mixte (MILP) : décision d'architecture non prise.
> - GasLib-582 (`mild_618`) et GasLib-135 restent `not_found`.
>
> Le corps du plan ci-dessous est conservé dans son état d'avant exécution.

Ce document est un rail d'exécution pour un agent de développement. Il part de l'état du dépôt au commit `5cb79a9` (branche `main`, version `1.0.0-rc`) et décrit, lot par lot, l'objectif, la démarche, les fichiers concernés et les tests qui prouvent que le lot est terminé.

Le plan n'a pas été exécuté à blanc. Les chemins et les symboles cités ont été relevés dans le code ; les démarches sont des recommandations, pas des certitudes. Quand une démarche est marquée « à vérifier d'abord », l'agent lit le code avant de s'engager et s'écarte du plan si le code le contredit, en le disant dans son rapport.

## 1. But et priorités

GazFlow vise à être une alternative à SIMONE. Trois manques empêchent aujourd'hui de traiter les grands réseaux publics :

1. **Nominations sur grands réseaux.** Sur GasLib-582 (`mild_618`) et GasLib-135, NoVa rend `not_found`. Sur 582, seules 4 des 76 combinaisons de décisions publiées s'assemblent. La cause est connue : régulateurs actifs à perte fixe non assemblables, composantes isolées refusées, aucun tri préalable des décisions discrètes.
2. **Vitesse du transitoire.** 24 h sur GasLib-135 prennent 11,2 s pour un objectif de 2 s. Un estimateur d'erreur embarqué donne 3,5 s mais reste en option faute de robustesse.
3. **GasLib-4197.** Le jeu n'est pas utilisable : pas de masse volumique normale aux sorties, 113 pertes fixes de régulateur sans débit de référence.

Les lots sont rangés par chantier. L'ordre conseillé figure en section 8. Le chantier A est celui qui fait le plus avancer le produit.

| Lot | Titre | Taille | Dépend de |
|---|---|---|---|
| A1 | Régulateur actif à perte de charge fixe | quelques jours | — |
| A2 | Composante isolée dans NoVa | 2 à 3 jours | — |
| A3 | Partage de charge des stations en parallèle | 2 à 3 jours | — |
| A4 | Modes des régulateurs et configurations de station comme alternatives | 2 jours | A1, A3 |
| A5 | Filtre de bilan avant le NLP | 3 à 4 jours | A2 |
| A6 | Ordre d'exploration par relaxation | 1 à 2 semaines | A5 |
| A7 | Exposition serveur et front | 2 jours | A4 |
| A8 | Diagnostic de zone sans référence de pression | 1 à 2 jours | — |
| A9 | Fermeture d'une station dont la consigne exige p₂ < p₁ | 3 jours | — |
| B1 | Estimateur embarqué robuste, puis par défaut | 3 à 5 jours | — |
| B2 | Coût de Newton par étage | 3 à 5 jours | — |
| B3 | Remontée d'ordre après une discontinuité | 2 jours | B1 |
| C1 | GasLib-4197 : débits de sortie en volume normal | 3 à 5 jours | A1 |
| C2 | Terme cinétique optionnel en stationnaire | 2 jours | — |

## 2. Règles communes à tous les lots

Lire `AGENTS.md` à la racine avant de commencer. Les règles ci-dessous le complètent.

### 2.1 Environnement

Ni `cargo` ni `npm` sur l'hôte : tout passe par Docker. Sur le poste de développement, `docker compose run` échoue ; utiliser `docker run --rm --network host`. Commande type pour le back, depuis la racine du dépôt :

```bash
docker run --rm --network host -e CARGO_HOME=/usr/local/cargo -e OMP_NUM_THREADS=1 \
  -v "$PWD/back:/app/back" -v "$PWD/docs:/app/docs" -v "$PWD/scripts:/app/scripts:ro" \
  -v "$PWD/front/src/fixtures/gaslib11:/app/front/src/fixtures/gaslib11:ro" \
  -v gazsim_cargo-registry:/usr/local/cargo/registry -v gazsim_cargo-git:/usr/local/cargo/git \
  -v gazsim_back-target:/app/back/target -w /app/back gazsim-back:latest \
  cargo test -p gazflow-core --test nova_search
```

- Les fonctions NoVa demandent IPOPT : ajouter `--features gazflow-server/nlp-ipopt,gazflow-io/nlp-ipopt`.
- `back/dat` (jeux GasLib) n'est pas versionné ; `scripts/fetch_gaslib.sh` les installe.
- `cargo fmt` n'est pas installé dans l'image : respecter le style à la main.
- Front : image `gazsim-front:latest`, volume `gazsim_front-node-modules`.

### 2.2 Discipline

- Un lot = une branche = une suite de commits atomiques. Messages en français, à l'infinitif (« Assembler le régulateur actif… »), sans ligne d'attribution.
- Ne jamais relâcher une assertion ni une tolérance pour faire passer un test. Si un test existant échoue, c'est une information : comprendre pourquoi avant de toucher au test.
- Toute modification de loi physique ou numérique s'accompagne d'un test et de la mise à jour de la fiche `docs/science/model/` correspondante, de `docs/science/limitations.md` si l'écart y figure, et de la liste des écarts ouverts à la fin de `docs/plans/plan-noyau-v2-lots.md`.
- Toute modification de l'API modifie `docs/contracts/openapi-v2.yaml`, puis les types du front sont régénérés. `scripts/check-openapi-v2.py` doit passer.
- Aucune donnée inventée dans le dépôt. Une valeur absente d'un jeu public reste absente ; une hypothèse de l'utilisateur se déclare dans l'étude, avec sa source.
- Si un lot s'avère plus gros que prévu ou touche une loi d'une façon non décrite ici : s'arrêter et rapporter, ne pas improviser.
- Les calculs de plus de deux minutes tournent en arrière-plan, sortie vers un fichier ; ne lire que la fin du fichier.

### 2.3 Garde-fous de non-régression

À faire passer à la fin de chaque lot. Ce sont les résultats acquis qu'aucun lot ne doit dégrader.

| Garde-fou | Commande ou fichier | Résultat attendu |
|---|---|---|
| Lint | `cargo clippy --workspace --all-targets` (avec et sans IPOPT) | aucun avertissement |
| Tests back | `cargo test --workspace` | 332 tests ou plus sans IPOPT, 353 ou plus avec, 0 échec |
| Référence transitoire | `gazflow-core/tests/transient_reference.rs` | empreinte identique au bit près tant que le lot ne dit pas explicitement la changer |
| Démos GasLib-11 | `scripts/validate-nominations.py` | démo du jour vérifiée en by-pass, démo de pointe vérifiée stations en service |
| Matrice de validation | `scripts/validation.sh`, `docs/science/validation/README.md` | 25 comparaisons, 24 réussies, aucune nouvelle en échec |
| Contrat d'API | `scripts/check-openapi-v2.py`, `gazflow-server/tests/api_v2.rs` | valide, réponses réelles conformes |
| Front | tests et build du front | 250 tests ou plus, build sans erreur |

Un lot qui change volontairement un résultat de référence le dit dans son commit et dans la fiche de modèle, avec l'ancienne et la nouvelle valeur.

### 2.4 Mesure

Deux bancs servent de juge. Les noter avant et après chaque lot qui les concerne.

- **NoVa** : `cargo run --release -p gazflow-io --example nominated_study --features gazflow-io/nlp-ipopt` sur GasLib-582 `mild_618` et GasLib-135. Relever : nombre de combinaisons assemblées, meilleure somme normalisée des violations, statut. Valeurs de départ : 582 → 4 sur 76, somme 1,348, `not_found` ; 135 → somme 0,0794, `not_found`.
- **Transitoire** : `cargo bench -p gazflow-io --bench d14_full_networks` (variables `GAZFLOW_D14_ESTIMATOR`, `GAZFLOW_D14_MAX_STEP`, `GAZFLOW_D14_DUMP`). Valeurs de départ sur GasLib-135, 24 h, pas maximal 300 s, 8 fils : 11,2 à 11,7 s par défaut (1 728 étages), 3,5 s avec l'estimateur embarqué (580 étages). Mesurer sur un poste au calme, trois passes, garder la médiane.

Une somme de violations qui baisse n'est pas un succès en soi : sur 135, 0,103 → 0,079 était un autre point local, pas un gain physique. Le seul succès d'un lot NoVa est un point **vérifié par le rejeu** ou un diagnostic plus exact.

## 3. Chantier A : nominations sur grands réseaux

Lecture préalable obligatoire : `docs/science/validation/diagnostics/gaslib582-nomination-feasibility/README.md` (étude sourcée, tableau de confrontation et essais E1 à E10) et `docs/science/model/08-nova.md`.

Architecture en place :

- `gazflow-core/src/nova/enumerate.rs` : `Alternative { id, switches }`, groupes d'alternatives, budget de configurations.
- `gazflow-core/src/nova/search.rs` : `search(...)`, `StudyOptions`, journal `ConfigurationAttempt { label, choices, verified, reason, scaled_violation_sum }`.
- `gazflow-core/src/nova/nlp.rs` et `assembly/system/nlp.rs` : NLP (IPOPT), phase 1 de minimisation des violations.
- `gazflow-core/src/nova/verify.rs` : rejeu hydraulique indépendant, `FuelAllowance`, `Tolerance`.
- `gazflow-io/src/v2/gaslib/decisions.rs` : `decision_alternatives(...)` transforme les groupes du `.cdf` en alternatives.
- `gazflow-io/examples/nominated_study.rs` : étude de bout en bout sur les jeux GasLib.

### A1. Régulateur actif à perte de charge fixe

**Objectif.** Assembler, en stationnaire, en transitoire et dans le NLP, un régulateur (`controlValve` GasLib) en mode actif dont les pertes d'entrée et de sortie sont des Δp constants, sans débit de référence.

**Pourquoi.** GasLib publie `pressureLossIn` et `pressureLossOut` comme des pertes constantes en mode actif. Le moteur les convertit en coefficient quadratique, ce qui exige un débit de référence (`OpenLoss::from_fixed_loss` dans `elements/regulator.rs`, fonction `terminal` dans `elements/active.rs`, erreur « positive fixed regulator loss requires a reference flow and source »). Faute de ce débit, 21 des 23 régulateurs de 582 sont forcés en by-pass et 12 combinaisons échouent à l'assemblage. L'essai E10 de l'étude, avec un débit de référence d'essai, fait tomber la somme à 0,36 : c'est le verrou le plus rentable. Le même verrou bloque 113 régulateurs de GasLib-4197.

**Démarche.**

1. Lire `elements/regulator.rs` (loi, `OpenLoss`), `elements/active.rs` (construction, `terminal`), la fiche `docs/science/model/03-elements.md` et le diagnostic `docs/science/validation/diagnostics/gaslib4197-fixed-loss-branches/`.
2. Introduire une seconde forme de perte terminale, par exemple `TerminalLossModel::Constant { pressure_loss_pa }` à côté de la forme quadratique. La loi du régulateur actif devient : pression régulée appliquée entre `p_amont − Δp_entrée` et `p_aval + Δp_sortie`. La condition d'ouverture devient `p_amont − p_aval ≥ Δp_entrée + Δp_sortie`.
3. Réutiliser la régularisation déjà validée de la résistance à perte fixe (`PassiveElement::residual`, branche `Resistance::FixedLoss` dans `elements/passive.rs`) : le signe suit le débit par `ṁ/√(ṁ² + ε²)`, la perte s'annule à débit nul. Ne pas écrire une seconde régularisation.
4. Sémantique des modes, à écrire dans la fiche : en by-pass la perte fixe ne s'applique pas (convention GasLib) ; fermé, débit nul ; actif, perte constante. Quand la consigne ne peut pas être tenue (régulateur grand ouvert), la perte constante reste appliquée.
5. Vérifier le traitement à débit nul dans `assembly/system.rs` (`is_fixed_loss`, `zero_flow_residual`, test `initializer_has_no_arbitrary_fixed_loss_at_equal_reference_pressures`) et l'étendre au régulateur : l'initialisation à pressions égales ne doit pas créer de perte arbitraire.
6. Brancher la forme constante dans le NLP (`assembly/system/nlp.rs`) : le nombre de lignes d'un régulateur ne doit pas dépendre de son état, sous peine de retrouver le dépassement d'indice corrigé en décembre.
7. Import GasLib (`gazflow-io/src/v2/gaslib/network.rs`) : `pressureLossIn/Out` d'un `controlValve` deviennent la forme constante. `internalBypassRequired=1` signifie « by-pass à représenter », pas « by-pass imposé » : retirer le forçage en by-pass dans `nominated_study.rs` (il sera remplacé par des alternatives au lot A4).
8. La forme quadratique avec débit de référence reste disponible pour les jeux qui la déclarent.

**Tests d'acceptation.**

- `gazflow-core/tests/regulation_contract.rs` (ou un nouveau `regulator_fixed_loss.rs`) : un tronçon source – régulateur actif – puits avec Δp_entrée = 0,5 bar, Δp_sortie = 0,3 bar ; la pression aval tient la consigne, la chute totale vaut la détente plus 0,8 bar à 1 Pa près, pour trois débits dont un proche de zéro.
- Même cas en sens inverse du lien : résultat identique (indépendance à l'orientation).
- Débit nul : pas de perte, pas d'échec de factorisation.
- Dérivées : comparaison de la jacobienne AD à une différence finie complexe ou centrée, écart relatif < 1e-7 (suivre le modèle des tests existants de `elements_l4.rs`).
- `gazflow-io/tests/l3_contract.rs` : le test `gaslib4197_needs_declared_densities_and_lacks_loss_reference_flows` doit changer : la partie « pertes sans débit de référence » n'est plus un manque. Le réécrire pour ne garder que la partie masses volumiques, et le dire dans le commit.
- Banc NoVa 582 : les 12 combinaisons qui échouaient par « régulateur actif à perte fixe » s'assemblent. Relever la nouvelle meilleure somme.

**Documentation.** `03-elements.md`, `limitations.md`, diagnostic `gaslib4197-fixed-loss-branches`, liste des écarts ouverts.

**Pièges.** La perte constante rend le résidu non différentiable en ṁ = 0 sans régularisation ; elle crée aussi un saut de pression quand un régulateur passe d'actif à by-pass, ce qui est voulu mais peut gêner une continuation : garder les modes discrets, ne pas lisser entre modes.

### A2. Composante isolée dans NoVa

**Objectif.** Qu'une configuration où une station arrêtée ou des vannes fermées isolent une partie du réseau soit assemblée et jugée, au lieu d'être rejetée par « active component requires an explicit fixed pressure ». 60 des 76 combinaisons de 582 tombent sur ce refus.

**Démarche.**

1. Le refus vient de `Network::validate` (`network/validate.rs`, vers la ligne 225) : chaque composante connexe, une fois les éléments fermés retirés, doit contenir une pression fixée. C'est correct pour le calcul direct. Pour le NLP, la pression est une variable bornée : aucune référence n'est nécessaire.
2. À vérifier d'abord : par où NoVa appelle cette validation (probablement à la construction des conditions de chaque configuration dans `nova/search.rs` ou `nova/nlp.rs`), et si `require_pressure` peut déjà être désactivé.
3. Classer chaque composante sans référence de pression :
   - **morte** : toutes ses frontières sont nominées à débit nul. Elle est exclue du NLP et du rejeu, et publiée comme « hors service » dans le rapport.
   - **vivante** : elle porte des débits non nuls. Son bilan de masse est alors une condition nécessaire, à tester avant tout calcul : si la somme des débits nominés de la composante (bornes comprises) ne peut pas s'annuler, la configuration est infaisable par bilan ; l'inscrire au journal avec une raison explicite et ne pas lancer IPOPT.
   - **vivante et équilibrable** : assembler le NLP sans référence de pression pour cette composante.
4. Pour le rejeu d'une composante vivante, il faut une référence : prendre la pression du point NLP en un nœud de la composante (choix déterministe : le nœud de frontière de plus fort débit entrant, à défaut le premier par ordre d'identifiant), la fixer, et libérer le débit de cette frontière. Le rejeu vérifie ensuite que ce débit libéré retombe sur sa nomination à la tolérance. Publier ce choix dans le rapport (`replay_references`).
5. Ne pas toucher à la validation du calcul direct : un stationnaire sans référence de pression reste `ill_posed`.

**Tests d'acceptation.**

- `gazflow-core/tests/nova_search.rs` : réseau à deux zones reliées par une station ; station arrêtée, chaque zone équilibrée → point vérifié, deux références de rejeu publiées.
- Même réseau, zones non équilibrées → tentative rejetée avec la raison « bilan de la composante », sans appel à IPOPT (le vérifier par l'absence de rapport de phase 1).
- Zone à débits nuls → exclue, point vérifié sur le reste.
- Démos GasLib-11 : les alternatives « arrêt » doivent maintenant s'assembler ; les réintroduire dans `demoNominations.ts` seulement si elles sont vérifiées.
- Banc NoVa 582 : compter les combinaisons qui passent de « non assemblée » à « jugée ».

**Pièges.** Un NLP sans référence de pression a un degré de liberté de pression par composante si rien ne le borne : s'assurer que les bornes de pression existent sur ces composantes, sinon ajouter au critère une préférence faible et documentée (par exemple la pression la plus basse admissible) pour que le point soit déterminé.

### A3. Partage de charge des stations en parallèle

**Objectif.** Que des stations en parallèle avec la même consigne de pression donnent un calcul direct bien posé, au lieu du statut `ill_posed` actuel.

**État.** Le diagnostic existe (`assembly/structure.rs`, `steady/mod.rs`, test `gazflow-core/tests/steady_station_parallel.rs`). Le rejeu de NoVa sait déjà émettre des commandes à partage de débit. Il manque la règle dans le calcul direct.

**Démarche.**

1. Choix de modèle à écrire dans `docs/science/model/` (fiche des stations) : dans un groupe de stations en parallèle (mêmes nœuds d'aspiration et de refoulement après contraction) portant la même consigne, une station garde la consigne de pression, les autres reçoivent une équation de partage `ṁ_i = w_i · Σ ṁ`. Poids par défaut : égaux. Poids déclarables par l'étude (`load_sharing`), par exemple au prorata du débit nominal.
2. Détecter les groupes dans `assembly/structure.rs`, là où le diagnostic actuel les nomme. Remplacer, pour les stations « suiveuses », la ligne de commande par la ligne de partage. Le nombre de lignes par station ne change pas.
3. Une station du groupe qui sort de service (arrêt, by-pass, limite d'enveloppe) quitte le partage : les poids se renormalisent sur les stations restantes. À vérifier d'abord : comment la loi de station (`elements/station/law.rs`) signale un changement d'état, pour que le partage suive.
4. Publier dans le résultat le groupe, le meneur et les poids.
5. Aligner les commandes de rejeu de NoVa sur cette même règle, pour qu'il n'y ait qu'une seule définition du partage dans le code.

**Tests d'acceptation.**

- `steady_station_parallel.rs` : le cas aujourd'hui `ill_posed` converge ; deux stations identiques portent chacune la moitié du débit à 1e-9 près ; trois stations avec poids 2/1/1 portent 50 %, 25 %, 25 %.
- Une station du groupe arrêtée : les autres se partagent le débit, le calcul converge.
- Consignes différentes dans le groupe : comportement inchangé (pas de partage imposé).
- Le test actuel `parallel_stations_with_one_pressure_setpoint_are_reported_as_ill_posed` est remplacé, pas supprimé en silence : le dire dans le commit.

### A4. Modes des régulateurs et configurations de station comme alternatives

**Objectif.** Laisser NoVa choisir le mode de chaque régulateur (actif, by-pass, fermé) et la configuration de chaque station (`config_n` du `.cs` GasLib), dans les limites que publie le `.cdf`.

**Démarche.**

1. `gaslib/decisions.rs` : vérifier ce que `decision_alternatives` lit déjà pour les `controlValve` et les stations dans le `.cdf` (modes et configurations y sont publiés par décision). Compléter les `switches` des alternatives pour porter le mode du régulateur et l'identifiant de configuration de la station.
2. Pour un régulateur absent de tout groupe du `.cdf` : groupe propre à deux alternatives (actif, by-pass) si `internalBypassRequired=1`, une seule (actif) sinon.
3. Le nombre de combinaisons explose : ne pas augmenter le budget par défaut. Les lots A5 et A6 servent à choisir quelles combinaisons essayer. En attendant, ordonner : d'abord les combinaisons du `.cdf` avec régulateurs actifs, puis les variantes.
4. La configuration parallèle de la station 5 (« undetermined load sharing ») doit s'assembler grâce à A3.

**Tests d'acceptation.**

- `gazflow-io/tests/l9_nomination.rs` : sur GasLib-582, le nombre d'alternatives par groupe et la présence des modes de régulateur ; une combinaison donnée du `.cdf` produit exactement les commandes attendues (comparer à une liste écrite à la main pour un groupe).
- Banc NoVa 582 : nombre de combinaisons assemblées, meilleure somme. L'essai E10 de l'étude (0,36) doit être retrouvé ou amélioré sans débit de référence d'essai.

### A5. Filtre de bilan avant le NLP

**Objectif.** Écarter sans calcul non linéaire les combinaisons infaisables par simple conservation de la masse, et expliquer pourquoi. L'étude montre que l'impasse de la décision `d2_2_1` se détecte par le seul bilan.

**Démarche.**

1. Nouveau module `gazflow-core/src/nova/screen.rs`. Entrée : réseau, configuration (éléments fermés, sens imposés des clapets, des régulateurs actifs et des stations), nomination avec bornes de débit. Sortie : faisable ou non, et si non, la coupe qui le prouve.
2. Formulation : problème de flot réalisable avec bornes. Chaque arc ouvert a une capacité (bornes de débit de l'élément, sens unique pour un clapet, un régulateur actif ou une station) ; chaque frontière a ses bornes nominées. Résoudre par un flot maximal avec bornes inférieures (transformation classique en circulation). Aucune dépendance nouvelle : un algorithme de Dinic sur quelques milliers d'arcs suffit et tient en moins de 200 lignes.
3. En cas d'échec, la coupe minimale donne l'ensemble de nœuds en excès ou en défaut et les arcs saturés : c'est la raison à inscrire dans `ConfigurationAttempt.reason` (« la zone {…} doit évacuer X kg/s et n'a que Y kg/s de capacité sortante par {…} »).
4. Appeler le filtre dans `search` avant l'assemblage du NLP. Une combinaison écartée compte dans le journal mais pas dans le budget de configurations.
5. Le gaz combustible : avec `AnchorCoversFuel`, élargir la borne de l'ancre de la consommation maximale possible des stations en service.

**Tests d'acceptation.**

- Tests unitaires du flot : cas faisable, cas infaisable par coupe, bornes inférieures, sens unique.
- `nova_search.rs` : une configuration qui laisse une zone productrice en impasse est écartée avec la coupe nommée, sans appel à IPOPT.
- Propriété : toute configuration aujourd'hui vérifiée (démos GasLib-11) passe le filtre. Le filtre ne doit jamais écarter un point faisable : il ne teste qu'une condition nécessaire.
- Banc NoVa 582 : temps total de l'étude, nombre de combinaisons écartées par le filtre.

### A6. Ordre d'exploration par relaxation

**Objectif.** Essayer d'abord les combinaisons les plus prometteuses, pour qu'un budget de quelques dizaines de NLP suffise sur 582.

**Cadre.** La littérature de référence (Schmidt et al., Pfetsch et al.) traite les décisions discrètes par un premier étage mixte puis un NLP. Ce lot ne vise pas un MILP complet. Il vise un score par combinaison, calculé vite, qui ordonne l'énumération.

**Démarche.**

1. Pour chaque combinaison qui passe le filtre A5, résoudre une relaxation convexe du réseau : variables `π = p²` aux nœuds et débits sur les arcs ; conduites par la relation de Weymouth relâchée `π_i − π_j ≥ k·ṁ·|ṁ|` dans le sens du flot du filtre ; stations par une borne de taux de compression ; régulateurs actifs par `π_aval ≤ π_amont`. Critère : somme des violations des bornes de pression.
2. Mise en œuvre sans nouvelle dépendance : réutiliser IPOPT sur ce petit problème convexe (quelques centaines de variables, convergence en quelques dizaines d'itérations), via l'interface de `nova/nlp/`. À vérifier d'abord : coût d'un appel sur 582 ; s'il dépasse la seconde, simplifier en linéarisant Weymouth autour du flot du filtre.
3. Trier les combinaisons par score croissant, puis dépenser le budget de NLP complets dans cet ordre. Publier le score dans le journal (`relaxation_score`).
4. Garde-fou : le score ordonne, il n'élimine pas. Seul le filtre de bilan élimine.

**Tests d'acceptation.**

- Sur un réseau d'essai à 4 combinaisons dont une seule est faisable, la combinaison faisable sort première.
- Sur les démos GasLib-11, la configuration vérifiée est dans les deux premières.
- Banc NoVa 582 et 135 : rang de la meilleure combinaison connue ; résultat final.

**Critère de sortie du chantier A.** L'un des deux, à constater sur le banc :

- un point **vérifié par le rejeu** sur `mild_618` ou sur une autre nomination publiée de 582 (en essayer plusieurs : la littérature ne résout que 394 des 500 nominations de 582 au premier étage, et aucune source ne dit que `mild_618` est faisable) ;
- à défaut, un rapport qui nomme, pour chaque combinaison, la raison de son rejet (bilan, relaxation, NLP, rejeu), sans combinaison « non assemblée ».

Si ni l'un ni l'autre n'est atteint après A1 à A6, la suite est un vrai premier étage mixte (MILP sur les décisions, avec un solveur comme HiGHS). C'est une décision d'architecture et de dépendance : s'arrêter et la soumettre, ne pas l'engager seul.

### A7. Exposition serveur et front

**Objectif.** Rendre accessibles par l'API ce que le cœur sait faire : option de gaz combustible, alternatives de décision, journal complet.

**Démarche.**

1. `gazflow-server/src/api/v2/nova.rs` : accepter `fuel` (`fixed` | `anchor_covers_fuel`) dans les options ; accepter des groupes d'alternatives génériques (pas seulement les stations) ; renvoyer `choices`, `reason`, `relaxation_score`, `replay_references` et le partage de charge.
2. `docs/contracts/openapi-v2.yaml`, exemples, régénération des types du front.
3. Front (`StudiesV2Page.vue`) : tableau des tentatives lisible (configuration, statut, raison), sélection de l'option combustible.

**Tests d'acceptation.** Tests `api_v2` pour chaque champ nouveau ; `check-openapi-v2.py` ; tests du front.

### A8. Diagnostic de zone sans référence de pression

**Objectif.** Quand le stationnaire échoue parce qu'une zone qui porte une demande n'est reliée à aucune pression fixée que par des organes à l'arrêt, le dire, en nommant la zone et les organes.

**Démarche.** Le diagnostic dépend de l'itéré (une station s'arrête parce que la consigne est sous l'aspiration : `compression_target_below_suction`). À l'échec de factorisation dans `steady/mod.rs`, recalculer les composantes en retirant les organes dont la loi est à l'arrêt à l'itéré courant ; toute composante sans pression fixée et avec un débit de frontière non nul est rapportée dans `SolveError::IllPosed { reason, objects }`.

**Test d'acceptation.** Reproduire en petit le cas 582 : une station dont la consigne de refoulement (55 bar) est sous la pression d'aspiration initiale (88 bar) et qui alimente une zone en demande. Le statut `ill_posed` nomme la zone et la station.

### A9. Fermeture d'une station dont la consigne exige p₂ < p₁

**Objectif.** Une station sous consigne d'aspiration, de débit ou de vitesse qui exigerait un refoulement sous l'aspiration doit se fermer (comme le fait déjà la consigne de refoulement), au lieu d'être publiée « en service, hors enveloppe ».

**Antécédent à connaître.** Une première tentative par marge dans le résidu (rôle `NonnegativeHead`, commit `43ae81b`) a été annulée (`c9e2b70`) : elle faisait perdre le point vérifié de la démo de pointe et la convergence du stationnaire sur GasLib-11. Ne pas la refaire à l'identique. Lire les deux commits avant de commencer.

**Démarche recommandée.** Traiter la fermeture hors de Newton, dans la boucle d'états : après convergence, si une station en service présente `p₂ < p₁`, basculer son état sur « fermée par clapet » et résoudre à nouveau, avec une règle d'hystérésis pour éviter les oscillations (ne rouvrir que si le point fermé donne `p₁ < p₂` côté réseau avec une marge). À vérifier d'abord : la mécanique d'états existante (`gazflow-core/tests/station_state.rs`, `elements/station/law.rs`) et sa façon de traiter la consigne de refoulement, pour l'étendre plutôt que la doubler.

**Tests d'acceptation.** Un cas par type de consigne (aspiration, débit, vitesse) où la consigne exige `p₂ < p₁` : la station sort fermée, débit nul, statut explicite. Les garde-fous de la section 2.3 passent, démos GasLib-11 comprises : c'est le critère qui a fait échouer la première tentative.

## 4. Chantier B : vitesse du transitoire

Lecture préalable : `docs/science/model/07-numerics.md` (schéma TR-BDF2, section « Budget D14 »), `gazflow-core/src/transient/step_control.rs`, tests `transient_reference.rs` et `transient_estimator.rs`.

État : TR-BDF2 (γ = 2 − √2), contrôle du pas par doublement (6 étages par pas) par défaut ; estimateur embarqué de Hosea et Shampine en option (`step_control.error_estimator = embedded`, 2 étages par pas). Profil mesuré sur 12,6 s : Newton 7,0 s, résultats 1,5 s, bilans 0,5 s. La factorisation est déjà réemployée (2 factorisations sur l'étude).

### B1. Estimateur embarqué robuste, puis par défaut

**Objectif.** Faire de l'estimateur embarqué le mode par défaut, ce qui divise le nombre d'étages par trois.

**Pourquoi il est encore en option.** Plus de rejets, échec à tolérance très serrée sur le réseau de `transient_reference`, pas de filtre de raideur.

**Démarche.**

1. Ajouter le filtre de raideur de Hosea et Shampine : l'estimation brute `est` est remplacée par la solution de `(I − d·h·J)·est_filtrée = est`, avec la matrice d'itération déjà factorisée de l'étage. C'est une résolution triangulaire supplémentaire par pas, sans nouvelle factorisation. Sans ce filtre, l'estimation surévalue l'erreur des modes raides, d'où les rejets et l'échec à tolérance serrée.
2. À vérifier d'abord : que la factorisation de l'étage est accessible depuis `error_estimate` / `embedded_estimate` (sinon faire remonter une poignée depuis le solveur d'étage), et que la matrice factorisée est bien celle du même `d·h`.
3. Reprendre le cas d'échec documenté (plancher de Courant sur le réseau de `transient_reference`) et montrer qu'il passe.
4. Comparer les deux estimateurs sur tous les tests `transient_*` : trajectoires dans la tolérance demandée, nombre de pas, de rejets.
5. Si tout passe : basculer le défaut de `ErrorEstimator` (`gazflow-core/src/options.rs`) sur `Embedded`, garder `step_doubling` en option. Ce changement modifie l'empreinte de `transient_reference` : la régénérer une seule fois, dans un commit dédié qui donne l'écart maximal entre anciennes et nouvelles trajectoires, rapporté à la tolérance.

**Tests d'acceptation.**

- `transient_estimator.rs` : le cas à tolérance serrée qui échouait converge ; le nombre de rejets avec filtre est inférieur ou égal à celui du doublement de pas sur les cas de référence.
- Ordre de convergence : sur un cas à solution lisse, l'erreur globale en fonction de la tolérance suit la pente attendue avec les deux estimateurs.
- Banc D14 GasLib-135 : temps médian, nombre d'étages, rejets. Cible : moins de 4 s par défaut.

**Si le filtre ne suffit pas.** Laisser l'option en l'état, documenter ce qui a été essayé, ne pas basculer le défaut.

### B2. Coût de Newton par étage

**Objectif.** Réduire les 7 s de Newton. Cible conjointe avec B1 : 2 s sur le banc D14.

**Démarche.** Mesurer avant de modifier.

1. Profiler un passage du banc (compteurs par phase déjà présents dans `d14_full_networks`, ou `perf` dans le conteneur) pour séparer : évaluation du résidu, assemblage de la jacobienne (différentiation automatique), recherche linéaire, résolutions triangulaires.
2. Pistes, à retenir selon le profil :
   - **Newton modifié** : ne réassembler la jacobienne que si la convergence ralentit (taux de contraction au-dessus d'un seuil), puisque la factorisation est déjà réemployée.
   - **Prédicteur d'étage** : initialiser chaque étage par extrapolation des étages précédents au lieu de l'état courant ; moins d'itérations par étage.
   - **Recherche linéaire** : accepter le pas plein sans évaluation supplémentaire quand la norme décroît déjà.
   - **Tolérance de Newton liée à la tolérance du pas** : inutile de converger à 1e-10 un étage dont l'erreur de troncature admise est 1e-4 ; viser une fraction fixe (un dixième) de la tolérance du contrôleur.
   - **Parallélisme de l'assemblage** par cellule, comme pour `map_cells`, en conservant l'ordre pour rester déterministe.
3. Chaque piste est un commit séparé, avec sa mesure. Une piste qui change les résultats au-delà du bit près (toutes sauf le parallélisme ordonné) doit rester dans la tolérance demandée par l'étude et le dire.

**Tests d'acceptation.** Garde-fous de 2.3 ; banc D14 avant et après chaque commit ; un test qui compte les assemblages de jacobienne sur un cas fixe, pour verrouiller le gain.

### B3. Remontée d'ordre après une discontinuité

**Objectif.** Éviter le dépassement de TR-BDF2 après un échelon de commande. Aujourd'hui un seul pas d'Euler implicite précède la reprise.

**Démarche.** Après une discontinuité déclarée (`transient/schedule.rs`), enchaîner plusieurs pas d'Euler implicite de taille croissante tant que l'estimateur signale un contenu raide, puis reprendre TR-BDF2. Le nombre de pas n'est pas fixé : il sort du contrôleur.

**Test d'acceptation.** `transient_acoustics.rs` ou `transient_box.rs` : sur une fermeture de vanne en échelon, la pression ne dépasse pas l'enveloppe de la solution de référence de plus de la tolérance ; le nombre de pas total n'augmente pas de plus de 5 %.

## 5. Chantier C : couverture

### C1. GasLib-4197 : débits de sortie en volume normal

**Objectif.** Rendre GasLib-4197 calculable sans inventer de donnée.

**Constat.** Le `.net` déclare huit masses volumiques normales aux sources et aucune aux sorties, dont les débits sont publiés en volume normal. Convertir un débit de sortie en kg/s demande la masse volumique normale du gaz **qui arrive** à cette sortie, laquelle dépend du mélange : c'est un résultat du calcul de qualité, pas une donnée manquante. Le second manque (pertes fixes des régulateurs) est levé par A1.

**Démarche.**

1. Nouvelle forme de condition de frontière : débit nominé en volume normal (`normal_volume_flow`), sans masse volumique déclarée.
2. Résolution couplée : point fixe entre l'hydraulique (débits massiques) et la qualité (`gazflow-core/src/quality/`, masse volumique normale du mélange à chaque sortie). Départ : moyenne des sources pondérée par leur débit. Arrêt quand les débits massiques des sorties varient de moins que la tolérance de masse. À vérifier d'abord : ce que `steady_quality.rs` couple déjà.
3. Publier dans le résultat la masse volumique normale retenue à chaque sortie.
4. Import : `gazflow-io/src/v2/gaslib/` produit cette forme quand la sortie n'a pas de masse volumique. Réécrire le test `gaslib4197_needs_declared_densities_and_lacks_loss_reference_flows` et `steady_gaslib4197.rs`.
5. Ajouter 4197 au catalogue seulement si un stationnaire converge.

**Tests d'acceptation.**

- Réseau en Y, deux sources de masses volumiques différentes, une sortie en volume normal : le débit massique de la sortie vaut le volume nominé fois la masse volumique du mélange, à la tolérance ; le bilan de masse ferme.
- Une seule source : résultat identique à la forme massique actuelle.
- GasLib-4197 : l'import ne rapporte plus de manque ; résultat du stationnaire relevé tel quel, convergé ou non.

**Réserve.** Le succès du stationnaire sur 4197 n'est pas garanti par ce lot : il dépend aussi du chantier A (stations, décisions). Le critère du lot est que le jeu s'importe et s'assemble.

### C2. Terme cinétique optionnel en stationnaire

**Objectif.** Offrir en stationnaire le terme d'inertie convective que le transitoire convectif porte déjà, pour que l'état initial d'un transitoire convectif soit cohérent avec lui.

**Démarche.** Option de modèle (désactivée par défaut) dans la loi de conduite (`elements/pipe.rs`) ; même expression que dans `transient/pipe.rs` à dérivée temporelle nulle. Fiche `docs/science/model/` de la conduite.

**Tests d'acceptation.** À faible vitesse, écart négligeable avec le modèle sans terme (borne chiffrée) ; à vitesse élevée, comparaison à une intégration fine de l'équation de quantité de mouvement stationnaire ; un transitoire convectif initialisé avec l'option ne présente plus de transitoire parasite au premier pas.

## 6. Hors périmètre

Ces écarts restent ouverts et ne sont pas traités ici, pour les raisons indiquées.

- **Équilibrage des lignes et des colonnes** : mesuré sans effet sur la singularité de 582 (elle est structurelle).
- **GERG (h, s) exact** : n'intervient que dans la thermodynamique fine des machines ; aucun des trois manques n'en dépend.
- **MILP complet des décisions discrètes** : voir le critère de sortie du chantier A.
- **Tolérance des enveloppes dans `Tolerance`** : cosmétique tant que le rejeu applique déjà la tolérance du solveur.

### Constats ouverts de la relecture du 24 décembre

La [relecture du 24 décembre 2026](../science/relecture-2026-12-24.md), section 3, liste les
constats non traités avec leur ordre de grandeur et la suite proposée. Par valeur décroissante :
assemblage parallèle dans les études (ING-05), plancher relatif de l'erreur locale de débit (T3),
couronne de sol en anneaux (T2), option de stockage polytropique (T1), by-pass en N-1 (S-2),
avertissements hors domaine des équations d'état (G4, G7), découpage automatique des conduites en
permanent (P-4), et les trois corrections de l'estimateur D02 qui demandent une révision de son
protocole figé (E-07, E-08, E-09).

## 7. Ce que chaque lot doit rendre

Un rapport de 30 lignes au plus :

1. branche et commits ;
2. ce qui a été fait, et ce qui a été écarté et pourquoi ;
3. fichiers touchés ;
4. tests ajoutés et leur résultat ; résultat des garde-fous de 2.3 ;
5. mesures avant et après sur le banc concerné ;
6. ce qui n'a pas été vérifié ;
7. écarts au présent plan.

## 8. Ordre conseillé

1. **A1**, puis **A2** et **A3** (indépendants entre eux, à mener l'un après l'autre car ils touchent tous l'assemblage).
2. **A4**, puis banc NoVa complet : c'est le premier moment où un point vérifié sur 582 est plausible.
3. **A5**, **A6**, puis constat du critère de sortie du chantier A.
4. **B1**, **B2** : indépendants du chantier A, peuvent être menés en parallèle sur une autre branche (ils ne touchent que `transient/` et le solveur d'étage).
5. **A7**, **A8**, **A9**, **B3**.
6. **C1** après A1 ; **C2** quand on veut.

Après chaque étape numérotée : garde-fous complets, mise à jour de `docs/plans/plan-noyau-v2-lots.md` (écarts ouverts) et de `docs/science/limitations.md`.
