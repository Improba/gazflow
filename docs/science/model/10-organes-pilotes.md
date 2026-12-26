# Organes pilotés : consigne, limites et sélection du mode

Fiche de conception de l'étape 3 du [plan de parité SIMONE](../../plans/plan-parite-simone.md). Elle fixe la logique de modes des régulateurs et des stations, en stationnaire et en transitoire, et les cas d'école qui servent de tests d'acceptation. Les lois locales existantes restent celles des fiches [éléments](03-elements.md), [station pilotée](station-local-law.md) et [commandes de station](04-station-control.md). La dynamique mécanique des machines et celle des contrôleurs (temps de réponse, anti-pompage dynamique) sont hors périmètre.

**État.** Les lots 3A à 3D de l'étape 3 sont réalisés : consigne amont et limites actives du régulateur, limites de station, station en service en transitoire, hystérésis de détection des changements de mode, fermeture sur inversion en transitoire, recyclage au niveau réseau, marche et arrêt par rampe. Les sections 1, 3 et 6 sont conservées dans leur rédaction de conception : l'inventaire de la section 1 décrit l'état du 6 décembre 2026, avant ces lots, et les mentions « nouveau » ou « à prouver » y désignent ce qui a été réalisé depuis. Les champs et les tests actuels sont dans [03-elements.md](03-elements.md), [04-station-control.md](04-station-control.md) et [station-local-law.md](station-local-law.md).

## 1. Ce qui existait (inventaire du 6 décembre 2026, avant les lots 3A à 3D)

| Comportement | Régulateur | Station |
|---|---|---|
| Consigne de pression aval | `RegulatorService::pressure_setpoint_pa_abs`, statisme `droop_pa_per_kg_s` | `StationSetpoint::OutletPressurePaAbs`, aussi `PressureRatio` |
| Consigne de pression amont | **absente** | `StationSetpoint::InletPressurePaAbs` |
| Consigne de débit | `flow_setpoint_kg_s`, plafond `max_flow_kg_s` | `StationSetpoint::InletMassFlowKgS`, `SpeedPerS` |
| Pression amont minimale, aval maximale | `ServiceLimits` : **contrôle a posteriori seulement** (mode `OutsideTechnicalLimits`), pas une limite active | `ActiveLimits::inlet_min_pressure_pa_abs`, `outlet_max_pressure_pa_abs` : **limites actives** |
| Débit maximal | plafond `min(max_flow, flow_setpoint)` dans la complémentarité à borne (`box_bound`) | `link.mass_flow_bounds_kg_s.max` (marge `MaximumInletFlow`) |
| Puissance, vitesse, étouffement, pompage | sans objet | marges `MaximumPower`, `MaximumSpeed`, `Choke`, `MinimumSpeed`, `Surge` (`station/law.rs`) |
| Sélection du mode | dans Newton : `a − Proj[0,u](a − b)` avec `b = (p₂ − min(p_ouvert, p_régulation))/p_échelle` (`regulator.rs::margins`, `residual_with_open_loss`) | dans Newton : `0 ≤ m ⟂ −c ≥ 0`, `c = min` des marges normalisées (`station/law.rs`, ligne de commande) |
| Fermeture sur inversion de pression | complémentarité (mode `AutomaticClosed`) | consigne de pression : complémentarité ; consignes d'aspiration, débit, vitesse : **boucle hors Newton, stationnaire seulement** (`steady/station_modes.rs`, marge de réouverture 1e-6, 32 bascules au plus, cycle détecté) |
| Recyclage | sans objet | dans Newton : débit de recyclage complémentaire à la plus petite marge basse (`compression_domain`, rôle `MachineLower`) ; testé **localement seulement** (`station_law.rs::declared_recycle_adds_internal_flow_without_changing_the_ports`) |
| Gaz combustible | sans objet | prélèvement à l'aspiration ou sur un nœud déclaré, PCI déclaré ou calculé (`steady_l5c.rs::station_fuel_uses_the_local_suction_or_external_recipe_without_an_override`) ; suivi en qualité transitoire (`transient/quality.rs`) |
| Marche et arrêt | commandes `ForcedClosed`, `ForcedBypass` ; rampes de consignes `InService → InService` par le calendrier | commandes `Stopped`, `ForcedBypass` ; le calendrier **refuse** une rampe entre `Stopped` et `InService` (`schedule.rs::blend`, erreur « incompatible ») |
| Partage en parallèle | statisme | `assembly/system/sharing.rs` : meneur et poids, recalculés à chaque itéré |
| Transitoire | même loi locale à chaque étage implicite ; changement de mode détecté par comparaison exacte des `ModeSnapshot` (`study.rs::modes_changed`), essai rejeté (`Trial::ModeChange`), reprise par Euler implicite sur un pas divisé par le rapport maximal (`step_control.rs`) | idem ; **aucun test transitoire avec une station en service** (seul `transient_network.rs::forced_open_station_bypasses_preserve_balance_when_contracted`, by-pass forcé) |

Ce qui manquait alors (réalisé depuis, voir l’état ci-dessus) :

1. Régulateur : consigne de pression amont, et pression amont minimale ou aval maximale comme **limites actives** de commande.
2. Station : la fermeture sur inversion hors Newton n'existe pas en transitoire.
3. Transitoire : la détection de changement de mode compare des énumérations exactes ; une lecture de frontière (`FlowPressureBoundary`, `Coincident`, limites simultanées) qui oscille avec le bruit du solveur rejette un pas à chaque oscillation. Aucune hystérésis.
4. Station : marche et arrêt par rampe de durée déclarée.
5. Preuves manquantes : station en service en transitoire, recyclage au niveau réseau et en transitoire, bilan de masse transitoire avec combustible.

## 2. Modèle de données

Principe : **les limites sont dures, la consigne est molle.** L'organe tient sa consigne tant qu'aucune limite n'est atteinte ; une limite atteinte remplace la consigne ; si aucun point à débit positif ne respecte toutes les limites, l'organe se ferme et nomme la limite en cause. Aucune priorité déclarée n'est nécessaire entre limites : à la solution, toutes sont respectées simultanément, et les limites atteintes ensemble sont toutes publiées. Un champ de priorité serait contradictoire avec des limites dures ; il n'est pas introduit. Pour les égalités, l'ordre de publication est celui de l'énumération (`StationEquation`, `PressureBranch`).

### Régulateur (ajouts, tous optionnels, absents par défaut)

Dans `network::regulation::ServiceControl` (commande de scénario, sérialisée) et `elements::regulator::RegulatorService` :

| Champ | Rôle | Excès normalisé `e_k` (positif = violation) |
|---|---|---|
| `pressure_setpoint_pa_abs` (existant) | consigne aval | `(p₂ − p_régulation)/p_s` |
| (existant) pression grande ouverte | physique | `(p₂ − p_ouvert)/p_s` |
| `max_outlet_pressure_pa_abs` (nouveau) | limite aval | `(p₂ − p₂_max)/p_s` |
| `inlet_pressure_setpoint_pa_abs` (nouveau) | consigne amont (détendeur « amont ») | `(p₁_cons − p₁)/p_s` |
| `min_inlet_pressure_pa_abs` (nouveau) | limite amont | `(p₁_min − p₁)/p_s` |
| `flow_setpoint_kg_s`, `max_flow_kg_s` (existants) | plafond `u = min(...)` | borne de la boîte |

Les limites techniques du réseau (`ActiveLimits::inlet_min_pressure_pa_abs`, `outlet_max_pressure_pa_abs`, `ServiceLimits`) **gardent leur sens actuel** de contrôle a posteriori : les importer comme limites actives changerait les résultats GasLib et NoVa. Seuls les nouveaux champs de commande sont actifs. Une consigne amont et une consigne aval peuvent coexister ; la plus restrictive gouverne (sélecteur min/max classique des postes de détente).

### Station (ajout)

Dans `network::station::StationService` : `ramp_fraction: Option<f64>`, dans `[0, 1]`, absent ≡ 1. Il module la consigne (section 5.3). Les limites de station existantes ne changent pas.

Compatibilité : champs `#[serde(default, skip_serializing_if = "Option::is_none")]` ; les littéraux de structure existants doivent recevoir les nouveaux champs ou `..Default::default()` (voir le plan, pièges). Les types OpenAPI du front sont régénérés (`npm run generate:api-v2`, contrôlé par `scripts/ci.sh` étape 5b).

## 3. Règle de sélection du mode

### 3.1 Formulation

Régulateur en service, `a = ṁ/ṁ_s`, `u = min(flow_setpoint, max_flow)/ṁ_s` (ou `+∞`) :

```text
b = max_k e_k      (sur les excès déclarés, dont toujours p₂ − p_ouvert)
r = a − Proj_[0,u](a − b) = 0     (ou r = min(a, b) sans plafond)
```

Lecture : `a = 0, b > 0` fermé ; `0 < a < u, b = 0` le mode est `argmax_k e_k` ; `a = u, b < 0` débit au plafond ; `b = 0` avec deux `e_k` nuls, frontière publiée avec les deux. Pour les seuls excès existants, `b` coïncide avec l'actuel `p₂ − min(p_ouvert, p_régulation)` : la loi actuelle est le cas particulier, au bit près.

Station en service (existant, inchangé) : `0 ≤ m ⟂ −c ≥ 0`, `c = min_k r_k`, `r_k` marges normalisées (positives = admissibles). C'est la même règle avec `c = −b`.

### 3.2 Bien-posé (argument, pas une preuve générale)

Pour un organe seul entre deux réseaux passifs, augmenter `ṁ` abaisse `p₁` et élève `p₂` : chaque `e_k` est croissant en `ṁ`, donc `b(ṁ)` l'est aussi (maximum de fonctions croissantes), et la complémentarité scalaire à borne a une solution unique. Même argument pour la station avec `c` décroissant en `m`, sauf les marges de machine dont la monotonie n'est garantie que dans le domaine usuel des cartes. Pour plusieurs organes pilotés en maillage, l'unicité n'est pas démontrée (deux régulateurs en parallèle sans statisme sont indéterminés : c'est la raison du statisme et du partage de charge existants). **Une preuve générale d'unicité pour un réseau maillé avec plusieurs organes pilotés relève de la recherche** ; le code doit signaler l'indétermination (jacobienne singulière nommée) plutôt que choisir.

### 3.3 Dans Newton ou hors de Newton

Le plan demandait un changement de mode hors de Newton sur le modèle de `station_modes.rs`. L'inventaire montre que la sélection consigne/limites est déjà résolue **dans** Newton par `min`/projection, semi-lisse, testée, et que la fonction de sélection est **continue** en l'état : il n'y a pas de saut de loi à la bascule, donc rien à hystérer dans la résolution. La sortir de Newton (ensemble actif itéré) serait une régression : plus de résolutions, cycles possibles. Décision :

| Décision | Lieu | Raison |
|---|---|---|
| Consigne ou limite active, frontière, plafond de débit, fermeture par complémentarité, recyclage | dans Newton | sélection continue (`min`, `max`, projection) ; méthode `Min` ou `FischerBurmeister` (`NcpMethod`) |
| Fermeture d'une station sur inversion de pression (consignes d'aspiration, de débit, de vitesse) | hors Newton | le signe de la hauteur n'est pas une propriété locale ; loi discontinue |
| Marche, arrêt, fin de rampe (`Stopped` ↔ `InService`) | calendrier | décision datée, pas une fonction de l'état |
| Détection d'un changement de mode pour le contrôle du pas transitoire | hors Newton, entre essais | hystérésis de lecture, section 4 |

### 3.4 Hystérésis des décisions discrètes

Fermeture sur inversion (existant en stationnaire ; portée au transitoire par le lot 3B2, fusionné ; état du plan dans `plan-parite-simone.md` §5) : fermer si `p₁ − p₂ > ε_N·max(p₁, p₂)` ; rouvrir si `p₂ − p₁ > max(ε_N·max(p₁,p₂), 10⁻⁶·p₁)`, où `ε_N` est la tolérance relative du solveur. Non-oscillation : entre une fermeture et une réouverture, `p₂ − p₁` doit traverser une bande de largeur au moins `10⁻⁶·p₁ > 0` ; une suite de décisions qui se répète est détectée (ensemble déjà vu) et signalée comme mal posée ; 32 bascules au plus en stationnaire, 2 par pas en transitoire.

## 4. Transitoire

### 4.1 Détection du changement de mode dans le pas

À chaque organe on associe l'**ensemble des contraintes actives** `S(x)` lu sur l'état résolu, à la tolérance de lecture existante :

| Mode lu | `S` |
|---|---|
| Régulateur `Pressure(branche)` | `{branche}` |
| `FlowAtLimit(source)` | `{plafond}` |
| `FlowPressureBoundary(source, branche)` | `{plafond, branche}` |
| `ClosingBoundary(branche)` | `{fermé, branche}` |
| `AutomaticClosed` | `{fermé}` |
| `Pressure(Coincident)` | `{régulation, grand ouvert}` |
| Clapet passant, bloqué, frontière | `{égalité}`, `{débit nul}`, `{égalité, débit nul}` |
| Station | `{active_equation} ∪ {équations de active_limits}` et le mode (`Compression`, `Recycling`, `Stopped`, ...) |

Règle : entre deux états `x_n` et `x_{n+1}`, il y a changement de mode si et seulement si **aucun des deux ensembles ne contient l'autre** (`S_n ⊄ S_{n+1}` et `S_{n+1} ⊄ S_n`), ou si le mode de station change de classe (marche, recyclage, arrêt, by-pass). Passer de `{régulation}` à `{plafond, régulation}` puis à `{plafond}` est un glissement par la frontière, sans rejet ; passer directement de `{régulation}` à `{plafond}` dans un pas est un changement. La frontière joue le rôle de bande d'hystérésis de largeur la tolérance de lecture `δ`.

Classe d'une station hors enveloppe. Une station `OutsideEnvelope` dont l'équation retenue est celle du by-pass (`BypassPressure` ou `BypassClosed`) reste dans la classe by-pass ; une station en marche hors enveloppe garde sa classe à part, et y entrer ou en sortir compte toujours. Justification : les seules marges d'un by-pass sont les bornes de débit du lien (et du sens choisi), qui sont des vérifications et n'entrent dans aucun résidu. De part et d'autre de la borne, la ligne de la station (`p_out − p_in` pour la vanne ouverte GasLib, `min(m, p_out − p_in)` pour le clapet natif) et ses dérivées par rapport aux deux pressions et au débit sont identiques au bit près (`station_law.rs`, `a_gaslib_bypass_has_the_same_residual_and_jacobian_on_both_sides_of_its_flow_bound`). Le verdict `OutsideEnvelope` reste publié dans le résultat. Le compter refuserait des pas sur le signe d'un débit, et un pas plus court ne peut pas trancher ce signe. Cas réel : sur GasLib-4197 « tout ouvert », `compressorStation_6` et `compressorStation_7` sont en by-pass, en série avec deux conduites, et en parallèle avec un chemin sans perte (vanne ouverte et régulateur en by-pass). Leur débit est nul au stationnaire (borne basse publiée : 0). En transitoire, il ne vaut que quelques 10⁻⁶ kg/s (de −2·10⁻⁵ à +7·10⁻⁶ kg/s vers 6 h, pour une échelle de 98,7 kg/s), de part et d'autre du seuil `−δ·échelle = −9,9·10⁻⁷ kg/s`. Avant cette règle, la classe changeait d'un état résolu à l'autre et chaque pas était refusé. Test : `transient_mode_hysteresis.rs`, `a_bypass_flow_changing_sign_at_its_link_bound_rejects_no_step` (débit de ±1 kg/s alterné toutes les 600 s : 19 rejets avant la règle, 0 après).

Non-oscillation : la loi de sélection étant continue (section 3.3), l'état est continu en temps hors des discontinuités déclarées, et chaque marge `r_k(t)` est lipschitzienne de constante `L` le long de la solution. Un changement compté exige qu'une contrainte passe de « active » (`|r_k| ≤ δ`) à « relâchée » (`r_k > δ`) ou l'inverse en sautant la frontière ; deux changements comptés successifs de sens opposés sur la même contrainte sont séparés d'au moins `δ/L`. Sur `[0, T]`, avec `K` contraintes, le nombre de changements comptés est au plus `K·(1 + L·T/δ)`, fini : pas de rafale de rejets ni d'effondrement du pas. Chaque changement compté coûte un rejet au plus, car le pas d'Euler de reprise est accepté sans nouveau test de mode (`step_control.rs`, branche `restart`).

### 4.2 Reprise après un changement de mode

Un changement compté suit le chemin `Trial::ModeChange`. Le moteur rejette l’essai, réinitialise les facteurs et propose un pas divisé par `max_step_ratio`, puis applique Euler implicite dans les limites de pas admissibles. Ce changement seul n’arme pas la suite de pas d’Euler de la [reprise après discontinuité](07-numerics.md#reprise-après-discontinuité). Cette suite peut démarrer sur un saut du calendrier, une incompatibilité de débit [au départ ou à la reprise](ruptures57.md#convention-de-calendrier-et-de-reprise) ou une bascule de station hors Newton.

Une transition observée entre deux états acceptés reste datée à la résolution de cet intervalle. Le [témoin du régulateur](ruptures57.md#pression-conservée-au-seuil-de-fermeture-dun-régulateur) montre comment un écart de pression à l’isolement peut persister après fermeture. Les événements conditionnels déclarés ont une procédure de localisation distincte.

### 4.3 Fermeture hors Newton d'une station en transitoire

Les consignes d’aspiration, de débit d’entrée et de vitesse relèvent de la [règle d’inversion de pression](04-station-control.md#fermeture-sur-inversion-en-transitoire). Un essai convergé qui change l’ensemble des stations arrêtées engage la recherche d’un intervalle plus court sous la loi précédente. La bascule entraîne une reprise Euler. Le noyau conserve les deux dates acceptées et l’état de la fermeture logique dans `station_switch_intervals`. La largeur de cet intervalle dépend du calendrier, de la méthode et du plancher admissible. [Protocole et vérification](ruptures57.md#fermeture-de-station)

## 5. Station

### 5.1 Enveloppe

Inchangée : vitesse haute, étouffement, puissance disponible, couple et taux du piston sont des marges du minimum de commande ; la vitesse basse et le pompage sont des marges basses qui pilotent le recyclage s'il est installé, sinon donnent `OutsideEnvelope` avec la marge nommée.

### 5.2 Recyclage quasi stationnaire

Inchangé dans la loi : `0 ≤ q_r ⟂ min(marges basses) ≥ 0`, débit machine `m + q_r`, mélange enthalpique à l'aspiration après détente isenthalpique. En transitoire, le recyclage reste algébrique à chaque étage : il est quasi stationnaire par construction (aucun volume ni retard dans la boucle). C'est une hypothèse publiée, pas une limite cachée : un anti-pompage réel a une dynamique de vanne et un volume de boucle que ce modèle ignore.

### 5.3 Marche et arrêt par rampe

`ramp_fraction = w ∈ [0, 1]` module la marge de consigne (`station/law.rs::setpoint_margin`) avec une cible neutre de hauteur nulle :

| Consigne | Marge à `w` |
|---|---|
| `OutletPressurePaAbs p*` | `p₁ + w(p* − p₁) − p₂` |
| `PressureRatio ρ*` | `(1 + w(ρ* − 1))·p₁ − p₂` |
| `InletPressurePaAbs p*` | `p₁ − (p₂ + w(p* − p₂))` |
| `InletMassFlowKgS q*` | `w·q* − m` |
| `SpeedPerS` | refusé si `w` est déclaré (erreur nommée : pas de carte à vitesse nulle) |

À `w = 1` les marges actuelles sont retrouvées au bit près. À `w = 0` la cible est sans hauteur : avec `p₂ ≥ p₁`, la marge est négative et la complémentarité ferme la station à débit nul, sans singularité. Une **marche** de durée `T` à `t₀` s'écrit : nœud `Hold` à `t₀` de `Stopped` vers `InService` avec `w = 0` (saut sans effet hydraulique, débit nul des deux côtés), puis nœud `Linear` à `t₀ + T` avec `w = 1`. La station s'ouvre seule quand la cible dépasse la pression aval. Un **arrêt** est la rampe inverse, puis un nœud `Hold` vers `Stopped` à `t₀ + T` ; si la station est déjà fermée par la loi, ce saut est sans effet. Le calendrier interpole `w` (`schedule.rs::blend`, valeur absente ≡ 1). Ce modèle ne représente pas la montée en vitesse ni le temps de démarrage d'une turbine.

### 5.4 Gaz combustible

Le [témoin C9](../../../back/crates/gazflow-core/tests/transient_station.rs) contrôle le prélèvement à l’aspiration, la différence de débit entre les deux ports et le bilan cumulé à chaque pas d’un maintien de 3 600 s. Les variations simultanées de la charge, du combustible et des modes demandent une vérification complémentaire.

## 6. Cas d'école et valeurs attendues

Hypothèses communes : gaz idéal `R_s = 500 J/(kg·K)`, `c_p = 1750 J/(kg·K)` (`IdealGas::with_specific_gas_constant(1750.0, 500.0)`), donc `κ = 1,4` et `e = (κ−1)/κ = 2/7` ; `T = 300 K`, `χ = R_s T = 1,5·10⁵ m²/s²` ; frottement constant `λ = 0,02` (`PipeFriction::Constant(0.02)`) ; conduites horizontales ; `convective_term = false`. Conduite `L = 10 km`, `D = 0,5 m` : à frottement et `χ` constants, la loi des mailles se compose exactement ([conduites](02-pipe.md)), et

```text
p_amont² − p_aval² = K ṁ²,   K = χ λ L / (D A²) = 1,556 293 381·10⁹ Pa²/(kg/s)²
```

Les valeurs ci-dessous sont calculées avec cette formule (calcul indépendant à refaire dans le test, pas de constante recopiée sans la formule).

### C1. Régulateur : consigne de débit puis limite amont minimale (nouveau)

Nœud `s` à pression imposée `p_s`, conduite `s → a`, régulateur `a → b` avec `flow_setpoint_kg_s = 50` et `min_inlet_pressure_pa_abs = 50 bar`, `b` imposé à 30 bar, pas de perte terminale.

| `p_s` | Mode | `ṁ` (kg/s) | `p_a` (Pa) |
|---|---|---|---|
| 60 bar | plafond de débit (`FlowAtLimit(Setpoint)`) | 50 | √(p_s² − K·50²) = 5 666 503,909 |
| 52 bar | limite amont (`Pressure(InletMinimum)`) | √((p_s² − p_min²)/K) = 36,205 066 | 5 000 000 |
| bascule | frontière | 50 | 5 000 000 à `p_s* = √(p_min² + K·50²) = 5 375 010,089 Pa` |

Tolérance des cas C1 à C3 en stationnaire (`regulator_limits.rs`) : débit à `10⁻⁹` kg/s au plafond, `10⁻⁸` en relatif lorsqu'une condition de pression intervient (branche de pression, point de bascule) ; pression à 1 Pa. Écart mesuré sur le débit : 3,4·10⁻⁹ kg/s sur 50 kg/s (7·10⁻¹¹ en relatif). Les points maintenus du transitoire (C5 à 7 200 s : 2·10⁻¹² en relatif ; C6 : 8·10⁻¹⁰) suivent la même tolérance de `10⁻⁸`.

### C2. Régulateur : consigne de débit puis limite aval maximale (nouveau champ ; comportement déjà atteignable aujourd'hui avec une consigne de pression)

`a` imposé à 60 bar, régulateur `a → b` avec `flow_setpoint_kg_s = 50` et `max_outlet_pressure_pa_abs = 45 bar`, conduite `b → c`, `c` imposé.

| `p_c` | Mode | `ṁ` | `p_b` |
|---|---|---|---|
| 40 bar | plafond de débit | 50 | √(p_c² + K·50²) = 4 459 902,852 |
| 43 bar | limite aval (`Pressure(OutletMaximum)`) | √((p_max² − p_c²)/K) = 33,628 740 | 4 500 000 |
| bascule | frontière | 50 | à `p_c* = 4 044 659,015 Pa` |

Contrôle de non-régression : C2 avec `pressure_setpoint_pa_abs = 45 bar` à la place de la limite donne les mêmes `ṁ` et `p_b` (mode `Pressure(Regulating)`).

### C3. Régulateur : consigne amont seule (nouveau)

Montage C1 sans plafond de débit, `inlet_pressure_setpoint_pa_abs = 55 bar`, `p_s = 60 bar` : `p_a = 55 bar`, `ṁ = √((60² − 55²)·10¹⁰/K) = 60,783 848` kg/s. Avec `p_s = 54 bar` : `p_a ≥ p_s > p_cons` impossible à débit positif, fermé (`AutomaticClosed`), `ṁ = 0`, `p_a = 54 bar`.

### C4. Station : consigne de débit puis refoulement maximal (existant en stationnaire, à prouver)

`a` imposé à 30 bar, station `a → b`, piston `operating_volume_m3 = 0,5`, vitesses `[0,5 ; 8]` tr/s, `adiabatic_efficiency = 0,8`, moteur électrique de capacité ≥ 5 MW, `electric_efficiency = 1`, `outlet_max_pressure_pa_abs = 45 bar`, consigne `InletMassFlowKgS 40`, conduite `b → c`, `c` imposé. À l'aspiration `ρ₁ = 20 kg/m³`, `ṁ = 20·0,5·n`.

| `p_c` | Mode, équation | `ṁ` | `p_b` | vitesse | puissance |
|---|---|---|---|---|---|
| 40 bar | `Compression`, `Setpoint` | 40 | 4 300 008,071 | 4,0 tr/s | `ṁH/η` = 2 843 781 W |
| 43,5 bar | `Compression`, `MaximumOutletPressure` | 29,205 963 | 4 500 000 | 2,920 6 tr/s | 2 354 101 W |
| bascule | frontière | 40 | 4 500 000 à `p_c* = 4 214 253,266 Pa` | | |

avec `H = χ (r^e − 1)/e`, `r = p_b/p_a`.

### C5. Transitoire : aller et retour sans oscillation (acceptation commune de l'étape)

**Lecture des essais actuels.** Le [régulateur C5](../../../back/crates/gazflow-core/tests/transient_mode_hysteresis.rs) rejoue le montage C2, avec consigne aval de 45 bar et plafond de 50 kg/s. Le [montage C1 à limite amont](../validation/transient/b14/regularite.md) possède son propre domaine adaptatif. La [station C4](../../../back/crates/gazflow-core/tests/transient_station.rs) garde le plafond historique de quatre rejets en stockage isotherme. Le test séparé avec relaxation thermique en observe huit. Les valeurs de conception ci-dessous se lisent avec ces distinctions.

C1 et C4 rejoués en transitoire, la pression imposée variable suivant : maintien jusqu'à 0, rampe linéaire jusqu'à la valeur du second régime à 3 600 s, maintien jusqu'à 7 200 s, rampe de retour jusqu'à 10 800 s, maintien jusqu'à 14 400 s. Le temps acoustique de la conduite est `L/√χ ≈ 26 s` et le temps de relaxation par frottement de l'ordre de 10² s : après 3 000 s de maintien, l'état est le stationnaire.

- À 7 200 s et 14 400 s : valeurs des tableaux C1 et C4, débit à `10⁻⁴` en relatif, pressions à 50 Pa.
- Suite des modes lue sur les échantillons acceptés : exactement deux changements comptés (aller, retour), dans cet ordre.
- Rejets en adaptatif : quatre pour le régulateur à 500 m et quatre pour la station à 250 m, avec les deux changements de mode et les valeurs de palier aux tolérances des fiches. Le pas imposé de 60 s garde quatre rejets et zéro réduction de pas pour chaque cas. [Diagnostic du régulateur C5](../validation/transient/b02-c5-pressure-slope.md) · [Diagnostic de la station C4](../validation/transient/b03-c4-station-restart.md)
- Bilan de masse cumulé : critère des tests transitoires existants (`cumulative_balance_error_kg`, `linepack_relative_imbalance`, voir `transient_network.rs`), repris sans relâchement.

La date de bascule n'est pas testée contre la valeur quasi stationnaire (le stock de la conduite la décale de plusieurs centaines de secondes) : elle doit seulement tomber dans la rampe correspondante.

### C6. Transitoire : maintien sur la frontière

C1 avec `p_s` maintenue à `p_s* = 5 375 010,089 Pa` pendant 7 200 s, depuis le stationnaire à cette pression. Attendu : au plus 1 rejet `ModeChange`, nombre de pas acceptés au plus 1,1 fois celui du même montage à `p_s = 60 bar` (régulateur franchement au plafond), débit à 50 kg/s à `10⁻⁶` en relatif. Sans la règle de la section 4.1, ce cas peut rejeter des pas à répétition : il sert de test de régression de l'hystérésis.

### C7. Recyclage au niveau réseau

`a` imposé à 30 bar, station `a → b` piston `operating_volume_m3 = 0,1`, vitesses `[1 ; 8]` tr/s, `recycle_installed = true`, consigne `OutletPressurePaAbs p* = 30·1,1^3,5 bar = 4 187 893,731 Pa`, conduite courte `b → c` (1 km, `D = 0,5 m`), soutirage `q` en `c`. `ρ₁ = 20 kg/m³`, débit machine minimal `20·0,1·1 = 2 kg/s`, `H = χ·0,1/e = 52 500 J/kg`.

| `q` | Mode | net | recyclage | débit machine | puissance |
|---|---|---|---|---|---|
| 3 kg/s | `Compression` | 3 | 0 | 3 | 196 875 W |
| 1 kg/s | `Recycling` | 1 | 1 | 2 | 131 250 W |

En transitoire, rampe de `q` de 3 à 1 puis 1 à 3 kg/s : à chaque échantillon, identité algébrique `q_r = max(0, 2 − m_net)` à `10⁻⁶` kg/s et puissance `(m_net + q_r)·H/0,8` à `10⁻⁶` en relatif.

### C8. Marche par rampe

`a` imposé à 30 bar, station `a → b` (piston `0,5 m³`, vitesses `[0,5 ; 8]`, recyclage installé), consigne `OutletPressurePaAbs 40 bar`, conduite `b → c` de C1, `c` imposé à 35 bar. État initial : `Stopped`, `p_b = 35 bar`, débit nul. Marche à `t₀ = 600 s`, `T = 600 s`. Tant que la station est fermée, `p_b = 35 bar` exactement (aucun débit dans `b → c`), donc l'ouverture a lieu à `w* = (35 − 30)/(40 − 30) = 0,5`, soit `t* = 900 s`.

- Avant `t*` moins un pas : débit station nul, mode `Stopped`.
- Après `t*` plus un pas : débit positif.
- À 7 200 s : `p_b = 40 bar` à 50 Pa, `ṁ = √((40² − 35²)·10¹⁰/K) = 49,087 385` kg/s à `10⁻⁴` en relatif.
- Arrêt symétrique de 7 200 à 7 800 s : fermeture par la loi à `w = 0,5` à pression aval tenue, débit nul à 7 800 s, saut vers `Stopped` sans rejet.
- Rejets en pas imposé de 60 s, maille de 250 m (mesurés, `c8_the_station_starts_by_ramp_at_900_s_and_closes_at_7500_s`) : 11 pas rejetés au total, dont 3 réductions de pas de Newton (7 440 s, puis deux fois 7 470 s) : la fermeture provoque des réductions de pas de Newton au coude de fermeture, où le débit délivré atteint zéro. Les 8 autres rejets sont des changements de mode : 1 à la mise en marche (entre 600 s et 1 200 s), aucun de 1 200 s à 7 200 s, 7 dans la fenêtre de fermeture. L'absence de rejet ne vaut donc que de 1 200 s à 7 200 s et pour le saut final vers `Stopped`. Bornes du test : au plus 3 réductions de pas et 8 rejets de mode.

### C9. Combustible en transitoire

C4 à 40 bar avec une turbine à gaz (mesures de consommation de `steady_l5c.rs::station_fuel_uses_the_local_suction_or_external_recipe_without_an_override`), prélèvement à l'aspiration. Maintien 3 600 s depuis le stationnaire : à chaque échantillon `m_in − m_out = fuel_kg_s` à `10⁻⁹` kg/s, `fuel_kg_s` égal à la valeur stationnaire à `10⁻⁶` en relatif, bilan cumulé dans la tolérance existante.

### C10. Fermeture hors Newton en transitoire

Le [témoin transitoire](../../../back/crates/gazflow-core/tests/transient_station_closure.rs) impose 30 bar en `a` et une consigne de débit à l’aspiration de 40 kg/s pour la station `a → b`. Une conduite de 10 km relie `b` à `c`. La pression imposée en `c` descend de 35 à 20 bar en 3 600 s puis revient à 35 bar en 3 600 s. La station passe en `Stopped` avec `active_equation = BelowSuction`, puis rouvre. Deux bascules sont attendues et aucun pas accepté en service ne doit présenter une inversion au-delà de la tolérance de Newton. Le [contrôle de résolution](ruptures57.md#fermeture-de-station) garde le même plafond de 60 s pour deux minima de pas.

## 7. Ce que le modèle ne fait pas

- Dynamique des contrôleurs : la bascule est instantanée ; pas de constante de temps PI, pas de dépassement de régulation.
- Anti-pompage dynamique, inertie des machines, temps de démarrage : hors périmètre ; le recyclage est quasi stationnaire.
- Les bascules de mode sont observées à la résolution des pas acceptés. Une inversion de pression peut entraîner un raccourcissement du pas. Les [événements conditionnels](07-numerics.md#événements-conditionnels-étape-4b) ont leur propre critère de tolérance temporelle.
- Unicité garantie dans un maillage avec plusieurs organes pilotés : non démontrée (section 3.2).
