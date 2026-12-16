# Plan d'action : parité « outil d'étude » avec SIMONE

Date : 6 décembre 2026. Fait suite à [plan-ameliorations-2026-12.md](plan-ameliorations-2026-12.md).

> **Suite du 16 décembre 2026.** Le [plan d’implémentation par agents](plan-implementation-simone.md) reprend les limites ouvertes, les étapes 5B et 6, puis étend le périmètre à la planification et à l’exploitation. La stratégie de preuve de 5B est actualisée, les résultats techniques historiques restent inchangés.

## 1. But et périmètre

Un ingénieur d'un transporteur doit pouvoir refaire dans GazFlow une étude qu'il mène aujourd'hui dans SIMONE : stationnaire et transitoire sur son réseau réel, avec des stations et des régulateurs pilotés par consignes et limites, et une journée d'exploitation décrite par profils et manœuvres.

Hors périmètre de ce plan : le temps réel (estimation d'état sur mesures, prévision glissante, détection de fuite), la dynamique mécanique des machines, l'inertie thermique du sol.

## 2. Règles communes

- Celles d'`AGENTS.md` et de la section 2 du plan de décembre restent en vigueur : Docker seulement, aucun test affaibli, aucune tolérance relâchée, aucune donnée inventée, toute loi modifiée a son test et sa fiche `docs/science`.
- Un lot = un agent, une branche, un périmètre de fichiers. Le test d'acceptation est écrit avant le code.
- Un lot qui devient un problème de recherche s'arrête et rapporte. L'échec documenté vaut mieux qu'un contournement.
- Conception des lois et découpage : session principale. Réalisation : agents Sonnet. Opus seulement pour une loi physique ou numérique délicate, et pour la relecture de fin d'étape.
- La suite complète et la matrice de validation tournent une fois par étape, avant fusion sur `main`.

## 3. Étapes

### Étape 1 — Échelle : rendre GasLib-4197 calculable

**1A. Gaz décrit par grandeurs globales (Sonnet).**
Les 11 sources de GasLib-4197 publient masse volumique normale, pouvoir calorifique, masse molaire, pression et température pseudo-critiques et coefficients de chaleur massique, mais aucune composition. Le suivi de qualité doit pouvoir transporter ces grandeurs.
- Loi de mélange à un nœud : pondération par les débits molaires entrants (`ṅ = ṁ / M`) pour `M`, `p_pc`, `T_pc` (règle de Kay), le pouvoir calorifique molaire, les coefficients de chaleur massique molaire et la masse volumique normale.
- Démarche conseillée : représenter chaque source comme un pseudo-constituant du transport existant, plutôt qu'écrire un second transport.
- Équation d'état : la forme pseudo-critique existante (Papay), alimentée par les grandeurs du mélange local.
- Acceptation : (a) mélange de deux sources de masses molaires différentes, grandeurs du mélange exactes à 1e-12 en relatif ; (b) un soutirage en volume normal est converti avec la masse volumique normale du mélange local ; (c) bilan de masse et d'énergie fermé sur un réseau en Y ; (d) import de GasLib-4197 sans l'erreur « requires a composition » ; (e) tentative de stationnaire de bout en bout sur une nomination publiée, avec une pression de référence déclarée comme hypothèse d'étude. Si (e) ne converge pas, publier le diagnostic, sans rien relâcher.

**1B. Régulateur à perte fixe robuste à débit nul (Opus).**
Deux défauts documentés dans `docs/science/limitations.md` : Newton stagne sur un échelon de débit de 0 à 2 kg/s en transitoire, et le stationnaire ne converge pas quand l'écart de pression est à moins d'environ 100 Pa de la perte totale.
- Pistes admises : largeur de régularisation exprimée en débit, déclarée et documentée ; continuation sur cette largeur ; traitement de la saturation par un mode discret explicite. Pas de lissage entre modes.
- Acceptation : les deux cas ci-dessus convergent ; le test à 1 Pa près de la chute totale reste vert sans modification ; l'erreur introduite par la régularisation est bornée et publiée dans la fiche.

**1C. Initialisation du stationnaire à grande échelle (Sonnet, après 1A et 1B).**
Seulement si 1A (e) échoue pour une raison d'initialisation : continuation en charge (débits nominés de 0 à 100 %) avec reprise du point précédent. Acceptation : GasLib-582 et GasLib-4197 convergent depuis l'initialisation par défaut sur les cas où le problème est bien posé.

### Étape 2 — Transitoire d'exploitation

**2A. Pas fixe et résultats à la demande (Sonnet).**
- Vérifier d'abord ce qui existe : la documentation mentionne déjà un TR-BDF2 non adaptatif.
- Mode d'exploitation : pas imposé, deux étages par pas, réduction du pas uniquement sur échec de Newton puis retour au pas imposé. Le mode adaptatif par doublement reste la référence.
- Résultats et bilans calculés sur la grille de sortie demandée seulement.
- Acceptation : écart au mode adaptatif publié sur les cas de `transient_reference` (pression et débit, norme max) ; résultats identiques aux instants de sortie avec et sans calcul à la demande ; temps du banc D14 mesuré avant et après et rapporté, sans assertion sur le temps.

**2B. Reprise après discontinuité (Sonnet, après 2A).**
Après un événement déclaré, pas d'Euler implicite de taille croissante puis retour à TR-BDF2. Acceptation : sur une fermeture instantanée de vanne, le dépassement du plateau passe sous la tolérance du test de caractérisation existant ; le nombre de pas n'augmente pas de plus de 5 %.

**2C. Journée complète à grande échelle (Sonnet, après 1 et 2A).**
24 h sur GasLib-582 puis GasLib-4197 avec un profil de soutirage déclaré. Acceptation : intégration sans arrêt, bilans de masse fermés à la tolérance existante, temps rapporté.

### Étape 3 — Organes pilotés

Conception en session principale avant tout lot : une fiche `docs/science/model` qui fixe la logique de modes.
- Chaque organe pilotable porte une consigne (pression aval, pression amont ou débit) et des limites (pression amont minimale, pression aval maximale, débit maximal, puissance et vitesse pour une station).
- Le mode actif est celui dont la contrainte est la plus restrictive ; le changement de mode est discret, avec hystérésis, hors de Newton, sur le modèle de la fermeture de station déjà en place (`steady/station_modes.rs`).
- Station : enveloppe (pompage, étouffement, puissance, vitesse), recyclage quasi stationnaire quand le point passe sous la ligne de pompage, marche et arrêt par rampe de durée déclarée, gaz combustible.

Lots Sonnet : 3A modes en stationnaire, 3B modes en transitoire, 3C recyclage, 3D rampes de marche et d'arrêt. Acceptation commune : cas d'école à solution analytique où l'organe passe seul de la consigne de débit à la limite de pression, puis revient.

Fiche de conception : [10-organes-pilotes.md](../science/model/10-organes-pilotes.md) (inventaire §1, règle de sélection §3, transitoire §4, cas d'école C1 à C10 §6). Écart assumé au paragraphe ci-dessus : la sélection consigne/limites reste **dans** Newton (`min`/projection, déjà en place et continue) ; seules la fermeture sur inversion, la marche et l'arrêt sont des décisions discrètes hors Newton (fiche §3.3). L'hystérésis porte sur la détection des changements de mode par le contrôle du pas transitoire (fiche §4.1).

Règles communes aux lots 3x : commandes Docker selon les consignes agents (copie de `gz.sh` par worktree) ; tests ciblés `cargo test -p gazflow-core --test <fichier>` ; montage hydraulique de référence des cas d'école : gaz idéal `IdealGas::with_specific_gas_constant(1750.0, 500.0)`, `T = 300 K`, `PipeFriction::Constant(0.02)`, `EosModel::IdealGas`, comme `tests/steady_station_closure.rs::solve_case` ; la constante `K = χλL/(DA²)` est recalculée dans le test à partir de la formule, jamais recopiée seule. Un lot ne modifie pas `10-organes-pilotes.md` ; si le code contredit la fiche, il s'arrête et rapporte.

**3A. Régulateur : consigne amont et limites actives (Sonnet, 1 j).**
- Fichiers : `back/crates/gazflow-core/src/network/regulation.rs` (`ServiceControl` : `inlet_pressure_setpoint_pa_abs`, `min_inlet_pressure_pa_abs`, `max_outlet_pressure_pa_abs`, `Option<Pressure>`, `serde(skip_serializing_if)`), `src/elements/regulator.rs` (`RegulatorService` mêmes champs en `f64` ; `ServiceMargins` ; `margins` : `b = max` des excès de la fiche §3.1 ; `PressureBranch` : variantes `InletSetpoint`, `InletMinimum`, `OutletMaximum` ; `mode_of_with_open_loss` publie l'argmax), `src/elements/active.rs` (`prepare_active`, conversion `ServiceControl → RegulatorService`), `src/transient/schedule.rs` (bras `RegulationControl::InService` de `blend`, ~l. 372 : interpoler les trois champs avec `optional(…, pressure)`), `src/assembly/system/nlp.rs` (littéraux `ServiceControl` l. 1041 et 1047), littéraux dans `gazflow-io` (`benches/support/full_network.rs:481`, `examples/nominated_study.rs:170`, `examples/diagnose_gaslib582.rs:90`, `tests/l9_nomination.rs:88`), `front/src/services/apiV2.generated.ts` (régénéré par `npm run generate:api-v2`), fiche `docs/science/model/03-elements.md` (§ Régulateur en service et table des commandes).
- Réutiliser : `NcpMethod::box_bound` / `lower_bound` (`complementarity.rs`), `Real::max`, les helpers JSON de `tests/regulation_contract.rs` (`fixed_loss_regulator_with`, `fixed_loss_conditions`, `stamp`).
- Tests : `tests/regulator_limits.rs` : C1 (deux régimes et bascule), C2 et son contrôle de non-régression avec `pressure_setpoint_pa_abs`, C3 (régulé puis fermé). Tolérances : débit `1e-6` relatif (au plafond : `1e-9` kg/s), pression 1 Pa, mode exact. Test unitaire dans `regulator.rs` : sans nouveau champ, `residual_with_open_loss` identique au bit près à l'ancienne formule sur une grille `(p₁, p₂, ṁ)` incluant `p_régulation = p_ouvert`. `regulation_contract.rs` reste vert sans modification.
- Pièges : les limites du réseau (`ActiveLimits`, `ServiceLimits`) ne deviennent **pas** actives (GasLib et NoVa en dépendent). À égalité, le `max` doit dériver l'excès grand ouvert en premier (convention actuelle « le calcul dérive `p_ouvert` »). Compiler aussi avec `--features gazflow-server/nlp-ipopt,gazflow-io/nlp-ipopt` ; NoVa n'utilise pas ces champs. Les nouvelles variantes de `PressureBranch` sont additives dans l'API (snake_case).

**3S. Station : preuves stationnaires des limites (Sonnet, ½ j).**
- Fichier : `back/crates/gazflow-core/tests/steady_station_limits.rs` uniquement.
- Réutiliser : `station()`, `command()`, `solve_case` de `tests/steady_station_closure.rs` (copier, ne pas factoriser), `piston`/`drive` de `tests/station_law.rs` (vérifier l'unité de capacité du moteur dans `drive`).
- Tests : C4, deux régimes : mode, `active_equation` (`Setpoint` puis `MaximumOutletPressure`), `ṁ` `1e-6` relatif, `p_b` 1 Pa, vitesse et puissance `1e-6` relatif.
- Piège : aucun code de production attendu ; si C4 échoue, arrêter et rapporter avec le diagnostic.

**3B0. Station en service en transitoire : sonde, maintien, combustible (Sonnet, 1 j).**
- Fichier : `back/crates/gazflow-core/tests/transient_station.rs` uniquement.
- Réutiliser : `config`, `stamp`, `initial_state`, `simulate`, `BoundarySchedule` comme dans `tests/transient_network.rs::an_automatic_check_valve_mode_change_restarts_even_on_the_first_step`.
- Tests : (1) C4 à 40 bar maintenu 3 600 s depuis le stationnaire : pressions à 1 Pa et débit à `1e-6` relatif de l'état initial à chaque échantillon, aucun rejet `ModeChange` ; (2) C9 (combustible) ; (3) C4 sur le profil de C5 (40 → 43,5 → 40 bar en `c`) : valeurs à 7 200 s et 14 400 s, deux changements de `active_equation`.
- Piège : aucun test n'a encore fait tourner une station en service en transitoire (vitesses, partages et recyclage ne sont pas dans `TransientState`). Si (1) échoue, arrêter et rapporter : c'est un prérequis de 3B2, 3B3, 3C et 3D.

**3B1. Hystérésis de détection des changements de mode (Sonnet, 1 j).**
- Fichiers : nouveau `back/crates/gazflow-core/src/transient/mode_change.rs` (ensemble actif `S` par organe, table de la fiche §4.1 ; `fn counted_change(before: &ModeSnapshot, after: &ModeSnapshot) -> bool`), `src/transient/mod.rs` (déclaration), `src/transient/study.rs` (`ModeSnapshot` : champ `station_limits: BTreeMap<String, Vec<StationEquation>>`, `serde(default)`, rempli dans `from_hydraulics` depuis `active_limits` ; `modes_changed` appelle `counted_change`), `src/transient/step_control.rs` (comparaison `full.state.modes != second.state.modes` dans `trial`, ~l. 588), fiche `docs/science/model/07-numerics.md` (§ Calendrier et contrôle du pas, phrase « Un changement de mode détecté… »).
- Tests : `tests/transient_mode_hysteresis.rs` sur le montage C2 **avec la consigne de pression existante** (`pressure_setpoint_pa_abs = 45 bar`, `flow_setpoint_kg_s = 50`, donc indépendant de 3A) : (a) profil C5 sur `p_c` entre 40 et 43 bar : deux changements comptés, valeurs de C2 à 7 200 s et 14 400 s ; (b) C6 transposé (maintien à `p_c* = 4 044 659,015 Pa`) : au plus 1 rejet `ModeChange`, pas acceptés ≤ 1,1 × ceux du maintien à 40 bar. Tests unitaires de `counted_change` sur la table §4.1 (glissement par la frontière non compté, saut compté, changement de classe de station compté). Restent verts sans modification : `transient_network.rs`, `transient_restart.rs`, `transient_reference.rs` (au bit près).
- Pièges : `StationEquation` n'implémente pas `Ord` : utiliser un `Vec` dédoublonné, ne pas toucher `station/law.rs`. Ne pas changer la branche `restart` (le pas d'Euler de reprise est accepté sans test de mode). Un fichier de reprise sans `station_limits` doit se désérialiser.

**3B2. Fermeture hors Newton d'une station en transitoire (Sonnet, 1 j ; après 3B0 et 3B1).**
- Fichiers : `src/steady/station_modes.rs` (extraire en `pub(crate)` la sélection des candidates et les critères `reversed`/`reopened`, sans changer le comportement), `src/transient/study.rs` (`TransientState::logic_stopped_stations: BTreeSet<String>`, `serde(default)`, initialisé dans `initial_state` depuis `active_equation == BelowSuction`), `src/transient/step_control.rs` (après un essai convergé, fiche §4.3 : forcer `StationControl::Stopped` dans les conditions échantillonnées par `advance`, `interval_end` l. 712 et `sample` l. 752 ; deux refaçons au plus par pas, puis `SolveError::IllPosed`), fiche `04-station-control.md` (§ Fermeture stationnaire sur inversion, étendue au transitoire), `docs/science/limitations.md` (ligne des machines).
- Tests : `tests/transient_station_closure.rs` : C10. `steady_station_closure.rs` reste vert sans modification.
- Pièges : une fermeture est un saut de débit : armer la reprise après discontinuité (`smoothing`, comme après `jumps_at` dans `simulate_observed`). Le résultat publié garde la consigne d'origine, comme en stationnaire. Si la réouverture oscille malgré la marge de 1e-6, arrêter et rapporter.

**3B3. Acceptation transitoire commune (Sonnet, ½ j ; après 3A, 3B0, 3B1).**
- Fichier : `tests/transient_controlled_devices.rs` uniquement.
- Tests : C5 pour le régulateur (C1 : `p_s` 60 → 52 → 60 bar) et C6 (maintien à `p_s*`). Valeurs et tolérances de la fiche §6.

**3C. Recyclage au niveau réseau et en transitoire (Sonnet, 1 j ; partie transitoire après 3B0).**
- Fichiers : `tests/station_recycle.rs` ; `src/elements/station/law.rs` seulement pour un défaut local avéré (sinon arrêter et rapporter).
- Réutiliser : `single(…, recycle = true)` de `tests/station_law.rs` et les valeurs de `declared_recycle_adds_internal_flow_without_changing_the_ports` (1 kg/s net).
- Tests : C7 stationnaire (deux régimes : mode, `recycle_kg_s`, débit machine, puissance à `1e-6` relatif) et transitoire (rampe de `q`, identité `q_r = max(0, 2 − m_net)` à chaque échantillon à `1e-6` kg/s).
- Piège : le débit machine est `m_net + q_r`, pas `m_in` ; en gaz idéal isotherme la température de mélange d'aspiration doit rester 300 K (vérifier, sinon expliquer).

**3D. Marche et arrêt par rampe (Sonnet, 1 j ; après 3A et 3C).**
- Fichiers : `src/network/station.rs` (`StationService::ramp_fraction`, validation : `0 ≤ w ≤ 1`, refus avec `SpeedPerS`), `src/elements/station/law.rs` (`setpoint_margin`, table de la fiche §5.3), `src/transient/schedule.rs` (bras `stations` de `blend` : interpoler `ramp_fraction`, absent ≡ 1, avant la comparaison `intermediate != *b`), littéraux `StationService` de `gazflow-io` (`examples/diagnose_gaslib582.rs`, `benches/support/full_network.rs`), types OpenAPI régénérés, fiches `station-local-law.md` et `04-station-control.md`.
- Tests : `tests/station_ramp.rs` : unitaire, `w = 1` identique au bit près à l'absence du champ pour les quatre consignes ; `w = 0,5` donne les marges de la table §5.3 ; C8 en transitoire (ouverture à 900 s à un pas près, valeurs à 7 200 s, arrêt sans rejet).
- Pièges : la marche est un nœud `Hold` de `Stopped` vers `InService` à `w = 0` (saut déjà traité par le calendrier ; ne pas autoriser de `Linear` entre `Stopped` et `InService`). À `w = 0` la fermeture par complémentarité doit être nette (marge `p₁ − p₂ < 0`) ; si `p₂ = p₁` exactement, le point est une frontière : le documenter.

**3E. Clôture de l'étape (Opus, relecture).** Mettre à jour `limitations.md` (recyclage quasi stationnaire, bascule non localisée dans le pas, unicité non démontrée en maillage), l'état dans `10-organes-pilotes.md` et dans ce plan ; suite complète et matrice de validation une fois ; fusion.

Ordre et parallélisme : vague 1, en parallèle sur des fichiers disjoints : 3A, 3S, 3B0, 3B1. Vague 2 : 3B2 (après 3B0 et 3B1), 3B3 (après 3A, 3B0, 3B1), 3C (après 3B0) ; ces trois lots sont disjoints. Vague 3 : 3D (après 3A pour `schedule.rs`, après 3C pour `station/law.rs`). Puis 3E.

### Étape 4 — Scénarios

- 4A. Profils temporels sur toute grandeur imposée (existant à inventorier d'abord).
- 4B. Événements conditionnels : condition sur une grandeur calculée, action sur un organe, délai, hystérésis ; détection à l'intérieur du pas par réduction du pas.
- Acceptation : une journée type avec trois manœuvres dont une conditionnelle, rejouée de bout en bout ; l'instant de déclenchement est reproductible à la tolérance du pas.

### Étape 5 — Données et preuve

- 5A. Format d'import neutre (tables de nœuds, conduites, organes, consignes), documenté, avec un exemple. Fait : [fiche](../architecture/import-tables.md).
- 5B. [Protocole de validation publique](plan-implementation-simone.md) avec recherche de mesures ou calcul indépendant des attendus. La documentation SIMONE détermine les usages. Aucun résultat propriétaire requis.

### Étape 6 — Avance : choix automatique des configurations

Décision d'architecture préalable sur le premier étage en optimisation mixte (voir plan de décembre, A6). Acceptation : un point vérifié par le rejeu sur une nomination publiée de GasLib-582.

## 4. Ordre et parallélisme

1. En parallèle : 1A, 1B, 2A (fichiers disjoints).
2. Puis 1C si nécessaire, 2B, 2C.
3. Relecture Opus de l'étape, suite complète, fusion.
4. Étape 3 après sa fiche de conception ; étape 4 ensuite ; 5A peut avancer dès l'étape 3 ; l'étape 6 est indépendante.

## 5. État

État à `6c83bcc`, d'après `git log --oneline --first-parent e9ea1b2..HEAD`. Les étapes 1 à 5A sont faites, avec les réserves ci-dessous ; la vérification d'ensemble de l'étape 3 (3E) est verte : 460 tests sans IPOPT et 499 avec, 3 ignorés.

| Lot | État |
|---|---|
| 1A (gaz par grandeurs globales), 1B (pertes fixes exactes du régulateur), 1C (premier stationnaire GasLib-4197 complet) | fusionnés. Réserve : le stationnaire 4197 repose sur des commandes « tout ouvert » et une pression de référence qui sont des hypothèses d'étude, non des données publiées ; 698 pressions sur 4 197 dépassent leur borne publiée |
| 2A (pas imposé et résultats à la demande), 2B (reprise après discontinuité) | fusionnés, avec le correctif du contrôle du pas après rejet. Complément du 15 décembre 2026, [sorties à la demande disponibles dans l’API v2](../architecture/api-v2.md#transitoire-http-et-websocket) et l’interface. La reprise après discontinuité n'est démontrée en adaptatif qu'avec une tolérance très lâche |
| 2C (journée complète) | fusionné pour GasLib-582 seulement, sur un scénario synthétique à faible débit |
| 2D (gaz global en transitoire) | fusionné, validé sur un Y à deux sources ; couplage thermique et tables refusés |
| Étape 3 : 3S, 3A, 3B0, 3B1, 3B2, 3B3, 3C, 3D | fusionnés (limites de station, consigne amont et limites du régulateur, station en service, hystérésis de mode, fermeture sur inversion, acceptation du régulateur piloté, recyclage, marche et arrêt par rampe). Réserves : recyclage quasi stationnaire, bascule de mode localisée à la taille du pas, unicité non démontrée dans un maillage à plusieurs organes pilotés |
| 3E (clôture de l'étape 3) | fait : vérification d'ensemble verte (460 tests sans IPOPT, 499 avec, 3 ignorés) |
| Étape 4A (inventaire des profils temporels) | fait : profils sur pressions et débits aux nœuds, consignes de régulateur et de station (rampe ou maintien), ouverture et fermeture d'organe (maintien), marche et arrêt de station, recettes et températures d'injection (maintien) ; aucun manque simple trouvé. Hors profil : ouverture fractionnaire d'une vanne ordinaire (binaire ; `EffectiveCv` pour une vanne à Cv), qualité imposée en rampe |
| Étape 4B (événements conditionnels) | fait, `transient_events.rs` ; pas imposé qualifié, adaptatif limité comme pour les manœuvres programmées ([fiche](../science/model/07-numerics.md#événements-conditionnels-étape-4b)) |
| Étape 5A (format d'import neutre) | fait : tables CSV (`gazflow-tables/1`), importeur `gazflow_io::v2::tables`, exportateur GasLib vers tables, exemples `docs/testing/corpus/synthetic/tables-{three-nodes,gaslib-11}`, test `tables_import.rs` ; limites dans la [fiche](../architecture/import-tables.md) et [limitations.md](../science/limitations.md) |
| Journée GasLib-4197 | ouvert. Le groupe mort, le plancher d'inverse CFL et le battement de classe de `compressorStation_6/7` sont levés. L'obstacle actuel est la croissance du nombre de parcelles de qualité (environ 5 000 par heure) : les parcelles voisines diffèrent de 10⁻⁶ à 10⁻³ en fraction molaire, aucune n'est identique, et seule une fusion avec diffusion numérique, non retenue sans décision, les bornerait. La série ne garde plus l'état de chaque pas (`retain_outputs_only`) ; le dernier lancement de 24 h a disparu sans résultat |
| Limite du pas adaptatif après manœuvre | ouvert : en adaptatif, une manœuvre (régulateur C1 en rampe, action d'un événement) peut exiger un pas sous le plancher de monotonie ; le pas imposé est le mode qualifié |
| Étape 5B (validation publique) | reprise dans les lots A02, A05 et B05 puis dans les recettes F1 à F4. La parité numérique directe avec SIMONE reste hors du protocole. |
| Étape 6 (choix automatique des configurations) | en attente d'une décision d'architecture |
