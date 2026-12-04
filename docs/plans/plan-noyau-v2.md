# Plan noyau v2 — ce qu'on construit et pourquoi

Ce document fixe **la cible scientifique et architecturale** de GazFlow. Les lots de travail
détaillés sont dans [`plan-noyau-v2-lots.md`](plan-noyau-v2-lots.md). Les constats qui motivent le
plan sont dans [`docs/science/audit-2026-12.md`](../science/audit-2026-12.md) (identifiants `A-…`).

Ce plan **remplace** `implementation-plan.md`, `completion-plan.md`, `production-sprint-plan.md`
et `operational-roadmap.md` pour tout ce qui touche au moteur de calcul. Ces fichiers reçoivent un
bandeau « remplacé par » au lot L0.

## 1. En une page

**Problème.** GazFlow 0.2.0 a une loi de conduite juste depuis novembre 2026, mais le reste du
moteur ne tient pas : régulateurs et compresseurs faux, transitoire sans ondes, résultats non
convergés présentés comme valides, physique pilotée par 87 variables d'environnement, aucune
validation externe (audit, §1 et §2).

**Décision.** On écrit un **nouveau noyau de calcul** dans une bibliothèque séparée, et on y
branche l'API, l'UI, l'import et les parseurs existants. L'ancien solveur reste en place jusqu'à
parité, puis il est supprimé.

**Idée directrice.** Un seul système d'équations, écrit une fois :

- les inconnues sont les **pressions aux nœuds** et les **débits massiques dans les éléments** ;
- chaque élément (conduite, vanne, régulateur, station) fournit **ses équations** et leurs dérivées ;
- le **stationnaire** est ce système sans les termes en ∂/∂t ; le **transitoire** est le même
  système avec ces termes. L'état initial d'un transitoire est donc, par construction, un
  équilibre exact du schéma ;
- la **simulation** résout ce système à commandes données ; la **validation de nomination**
  (NoVa) optimise sur ce même système en libérant les commandes.

**Ce qui est dans le plan détaillé** (arbitrages du 4 décembre 2026) : transitoire d'Euler
isotherme, stations de compression complètes, thermique, qualité de gaz et énergie.
**Validation** : solutions analytiques et outils open source en intégration continue.
**Compatibilité** : rupture assumée, API et exports v2.

**Ce qui n'est pas dans le plan** : estimation d'état en ligne, détection de fuite, optimisation
dynamique, preuve d'infaisabilité par solveur global, comparaison directe à SIMONE (aucun cas de
référence disponible). Voir §9.

## 2. Décisions

| Id | Décision | Raison |
|---|---|---|
| D1 | Nouveau noyau dans une bibliothèque `gazflow-core` sans dépendance web ni fichier. | Tester la physique seule ; rendre impossible l'accès aux variables d'environnement depuis le calcul. |
| D2 | Inconnues : pression par nœud, débit massique par élément (formulation nœuds-arcs). En stationnaire une conduite porte **un** débit (la continuité l'impose) ; en transitoire elle porte un débit par point de maillage. | Bilan de masse linéaire ; plus de racine carrée singulière à débit nul (A-C2) ; chaque organe devient une équation locale. |
| D3 | État interne en SI strict : Pa absolus, kg/s, K, fractions molaires. Débit volumique normal uniquement aux entrées et sorties, avec conditions de référence explicites. | Supprime l'ambiguïté 0 °C / 15 °C (A-M10) et l'erreur d'origine sur le débit normal. |
| D4 | Stationnaire et transitoire partagent l'assemblage du résidu. | État initial à l'équilibre (A-C6) ; mêmes organes dans les deux régimes (A-M21). |
| D5 | Dérivées exactes par différentiation automatique sur les équations d'élément : nombres duaux pour la jacobienne, duaux vectoriels d'ordre 2 pour le hessien du NLP (une passe sur le lagrangien de l'élément). Chaque élément n'a que quelques variables locales, le coût est donc faible. | Jacobienne toujours cohérente avec le résidu (A-M13) ; hessien exact pour IPOPT (bien plus robuste qu'une approximation quasi-Newton). |
| D6 | GERG-2008 comme équation d'état par défaut, sur toute la plage. Une EOS pseudo-critique simple reste disponible pour se comparer aux outils qui l'utilisent. PR-78 et la bande de mélange Papay↔PR-78 sont supprimés. | A-C8, A-M9 ; une seule référence, déjà liée. |
| D7 | Organes à états (régulateur, station, clapet) écrits comme **conditions de complémentarité** : une seule équation non lisse par organe, qui contient tous ses modes. Résolution par **Newton semi-lisse** (le mode est relu à chaque itération de Newton, pas dans une boucle externe). La même écriture sert au NLP (programme à contraintes de complémentarité). | A-C1, A-M4, A-M13 ; pas d'heuristique de commutation ni d'hystérésis ; convergence locale superlinéaire démontrée pour cette classe de méthodes. |
| D13 | Les éléments sans perte (`p₁ = p₂`) sont **contractés** avant résolution : leurs nœuds fusionnent. Une analyse structurelle précède tout calcul et nomme les causes d'un problème mal posé. | Une boucle d'éléments sans perte rend le système singulier (circulation indéterminée) ; système plus petit ; diagnostics lisibles. |
| D14 | La performance est une exigence testée : budget chiffré (§5.3), bancs en intégration continue, régression de plus de 20 % bloquante. | Demande explicite ; évite de découvrir le coût de GERG ou du maillage en fin de chantier. |
| D8 | Toute option de modèle ou de solveur est un champ d'une structure `ModelOptions` / `SolverOptions`, transmise dans la requête et recopiée dans le résultat. Aucune variable d'environnement dans le calcul. | A-M31 ; reproductibilité. |
| D9 | Tout résultat porte un `status`. Un état non convergé n'est jamais renvoyé comme résultat exploitable ; aucun consommateur ne peut l'ignorer (type Rust distinct). | A-C3. |
| D10 | Une simulation exige une condition de pression déclarée. Sans elle : erreur « problème sous-déterminé ». Plus d'ancre automatique. Le niveau de pression n'est libre qu'en mode NoVa. | A-M12. |
| D11 | Aucune référence produite par GazFlow ne sert d'oracle. Les valeurs de non-régression sont admises seulement après recoupement externe et portent l'empreinte du modèle. | Audit, méthode. |
| D12 | Rupture de compatibilité : API `/api/v2`, exports `gazflow-export/v2`. Les résultats v1 sont marqués non comparables. | Arbitrage. |

## 3. Conventions

### 3.1 Grandeurs et unités internes

| Grandeur | Symbole | Unité interne | Remarque |
|---|---|---|---|
| Pression | p | Pa absolus | bar et barg uniquement aux frontières d'entrée-sortie |
| Débit massique | ṁ | kg/s | positif de `from` vers `to` de l'élément |
| Température | T | K | |
| Composition | x | fractions molaires, Σ = 1 | 21 constituants GERG-2008 |
| Longueur, diamètre, rugosité, altitude | L, D, k, h | m | |
| Injection nodale | s | kg/s | positive si le gaz entre dans le réseau |

### 3.2 Débit volumique normal

Le débit normal n'existe qu'en entrée-sortie : `Q_n = ṁ / ρ_n`, avec `ρ_n` la masse volumique aux
conditions de référence. Une structure `ReferenceConditions { temperature_k, pressure_pa }`
accompagne toute valeur en volume normal ou en énergie par volume. Deux cas :

- **GasLib** : la conversion utilise `normDensity` du fichier (`ṁ = Q_n · normDensity`). Elle ne
  dépend donc pas de la température de référence (voir A-H2, à documenter au lot L3).
- **Autres sources** : `ρ_n` vient de l'EOS aux conditions déclarées par la source ; valeur par
  défaut 0 °C, 101 325 Pa (« normal »), annoncée dans la réponse.

Le mot « Nm³ » est réservé à 0 °C. À 15 °C on écrit « Sm³ ».

### 3.3 Pouvoir calorifique

PCS et indice de Wobbe selon l'ISO 6976, avec température de combustion et température de
comptage **déclarées**. La valeur par défaut est fixée au lot L2 d'après les prescriptions du transporteur français, source citée ; elle n'est pas codée de mémoire. L'énergie vaut
`E = Q_n · PCS` seulement si les deux utilisent la même référence de volume ; le type Rust
l'impose.

## 4. Modèle physique cible

Chaque équation ci-dessous doit se retrouver dans `docs/science/model/` avec la même notation
(voir §7). Quand une formule de détail dépend d'une source (coefficients de cartes GasLib, norme),
l'agent la **recopie de la source citée** et note la référence ; il ne la reconstitue pas de
mémoire.

### 4.1 Gaz

- Masse volumique `ρ = p / (Z·R_s·T)`, `R_s = R/M(x)`.
- Interface d'EOS : `Z`, `ρ`, `∂ρ/∂p|_T`, `∂ρ/∂T|_p`, `c_p`, `c_v`, `κ`, coefficient de
  Joule-Thomson `μ_JT`, vitesse du son, enthalpie massique `h(p, T, x)`.
- Implémentations : `Gerg2008` (défaut) ; `PseudoCritical` (Papay ou forme AGA linéaire
  `Z = 1 + 0,257·p_r − 0,533·p_r/T_r`, à partir de `p_c`, `T_c`, `M` fournis par le jeu de
  données), pour reproduire les modèles de la littérature GasLib ; `IdealGas` pour les tests et
  certains benchmarks.
- Viscosité dynamique : Lee-Gonzalez-Eakin pour gaz naturel ; méthode valable pour mélanges
  riches en H₂ au-delà d'un seuil documenté (choix et validation contre CoolProp au lot L2).
- Pouvoir calorifique : ISO 6976 sur 21 constituants.

### 4.2 Conduite, régime permanent

Bilan de quantité de mouvement, terme cinétique négligé (option pour l'inclure) :

```
dp/dx = − λ·ṁ·|ṁ| / (2·D·A²·ρ) − ρ·g·sin α
```

Sur un tronçon à `Z_m`, `T_m` constants, de dénivelée `Δh = h₂ − h₁` :

```
p₁² − e^s · p₂² = λ·L_e·Z_m·R_s·T_m / (D·A²) · ṁ·|ṁ|
s   = 2·g·Δh / (Z_m·R_s·T_m)
L_e = L·(e^s − 1)/s          (L_e = L si Δh = 0)
p_m = ⅔·(p₁ + p₂ − p₁·p₂/(p₁ + p₂))        (forme sans 0/0 quand p₁ = p₂)
Z_m = Z(p_m, T_m, x)
```

Cette équation est écrite **par maille** ; une conduite d'une seule maille en est le cas
particulier. C'est la même équation de maille qui sert en transitoire (§4.3) : il n'y a qu'une
loi de conduite dans le noyau.

Coefficient de frottement `λ(Re, k/D)` avec `Re = 4·|ṁ| / (π·D·μ)` **réel** :

- laminaire `λ = 64/Re` ;
- turbulent : Colebrook-White ou Hofer (explicite), au choix dans `ModelOptions` ; Nikuradse
  (pleinement rugueux) disponible pour comparaison. Colebrook-White est résolu à la précision
  machine par un nombre **fixe** d'itérations (algorithme de Clamond, 2009, ou équivalent), pour
  rester dérivable automatiquement et sans test d'arrêt ;
- raccord C¹ entre Re = 2000 et 4000 ;
- rendement de conduite `η` : `λ_eff = λ/η²`.

Conséquence utile : en laminaire `λ·ṁ·|ṁ|` est **linéaire en ṁ**. L'équation de conduite est donc
régulière à débit nul sans terme de régularisation artificiel.

Mise en œuvre imposée : la routine de frottement ne renvoie pas `λ` (infini à débit nul) mais
`g(ṁ) = λ·|ṁ|`, qui vaut `16·π·D·μ` en laminaire ; le raccord laminaire-turbulent se fait sur
`g`, avec une régularité **C²** (nécessaire au hessien exact du NLP). Le terme de frottement
s'écrit partout `g(ṁ)·ṁ`.

### 4.3 Conduite, régime transitoire (Euler isotherme)

```
∂ρ/∂t + (1/A)·∂ṁ/∂x = 0
(1/A)·∂ṁ/∂t + ∂p/∂x + (1/A²)·∂(ṁ²/ρ)/∂x = − λ·ṁ·|ṁ| / (2·D·A²·ρ) − ρ·g·sin α
```

Le terme convectif `∂(ṁ²/ρ)/∂x` est optionnel et désactivé par défaut (négligeable quand la
vitesse du gaz est très inférieure à celle du son). L'inertie `∂ṁ/∂t` est **toujours** présente :
c'est elle qui manque aujourd'hui (A-C4).

**Discrétisation.** Schéma boîte implicite (Kolb, Lang, Bales, 2010) : inconnues `(p_i, ṁ_i)`
aux points de maillage de chaque conduite, équations écrites au centre de chaque maille.

```
continuité :  [ρ_i + ρ_{i+1}]^{n+1} − [ρ_i + ρ_{i+1}]^n      ṁ_{i+1}^{n+1} − ṁ_i^{n+1}
              ─────────────────────────────────────────── + ───────────────────────── = 0
                               2·Δt                                  A·Δx
```

La quantité de mouvement est écrite sous **forme p² à ajustement exponentiel** : l'équation est
multipliée par p, et la gravité est intégrée exactement sur la maille au lieu d'être moyennée.
La limite stationnaire reproduit alors exactement la formule du §4.2, pente comprise, quel que
soit `Δx`, et les mailles se composent exactement.

```
s_c  = 2·g·(h_{i+1} − h_i) / (Z_c·R_s·T_c)          Z_c = Z(p_m de la maille, T_c, x)
Δx_e = Δx·(e^{s_c} − 1)/s_c                          (développement en série si |s_c| < 1e-6)

p̄·[ṁ_i + ṁ_{i+1}]^{n+1} − p̄·[ṁ_i + ṁ_{i+1}]^n     e^{s_c}·(p_{i+1}²)^{n+1} − (p_i²)^{n+1}
────────────────────────────────────────────── + ───────────────────────────────────────── = − ½·[Φf_i + Φf_{i+1}]^{n+1}
                   2·A·Δt                                         2·Δx_e

Φf = Z_c·R_s·T_c · g(ṁ)·ṁ / (2·D·A²)                 p̄ = ½·(p_i + p_{i+1})^{n+1}
```

Vérification : sans terme temporel et à débit uniforme,
`p_i² − e^{s_c}·p_{i+1}² = Z_c·R_s·T_c·g(ṁ)·ṁ·Δx_e/(D·A²)`, soit l'équation du §4.2.

Une forme où la gravité serait moyennée aux deux bouts de la maille donnerait seulement une
approximation de Padé de `e^s` (erreur en s³/12) : elle est **exclue**, car elle ferait
diverger le stationnaire et la limite du transitoire sur les conduites en pente.

Le terme convectif, quand il est activé, reçoit sa propre discrétisation, spécifiée et testée au
lot L6 (hors chemin par défaut).

Ce choix de forme est vérifié par les tests du lot L6 (ordre de convergence, exactitude
stationnaire avec et sans pente).

**Propriétés exigées.**

- Conservation de la masse : avec `M = Σ A·Δx·(ρ_i + ρ_{i+1})/2`, le schéma vérifie une identité
  discrète exacte. Pour Euler implicite : `M^{n+1} − M^n = Δt·(ṁ_entrant − ṁ_sortant)^{n+1}`.
  Pour un intégrateur d'ordre 2, l'identité est celle du schéma (à écrire dans la doc et à
  tester telle quelle). Elle tient à la tolérance de l'équation de continuité, qui a **sa propre
  tolérance**, plus serrée que le reste (1e-12 relatif par défaut). `ρⁿ` est stocké, jamais
  recalculé avec un autre modèle d'état.
- Monotonie : le schéma boîte avec Euler implicite oscille maille à maille si le pas est trop
  **petit** devant `Δx/c` (condition de type CFL inverse, de l'ordre de `Δt ≥ Δx/(2·(c − |v|))` ;
  borne exacte à recopier de Kolb, Lang, Bales). Le contrôleur de pas respecte ce plancher, le
  maillage des conduites longues est choisi en conséquence, et les conduites très courtes sont
  traitées comme une seule maille algébrique.
- Limite stationnaire : en supprimant les termes en `1/Δt`, on obtient le système stationnaire.
  Le solveur stationnaire **est** cet assemblage sans terme temporel.
- Intégration en temps : Euler implicite d'abord ; puis ordre 2 (BDF2 à pas variable ou
  TR-BDF2) avec **contrôle du pas par estimation de l'erreur locale** sur p et ṁ.

**Nœuds.** Pression continue entre toutes les extrémités d'éléments reliées au nœud ; bilan
`Σ ṁ_entrants − Σ ṁ_sortants + s = V_nœud·dρ/dt` (`V_nœud = 0` par défaut).

### 4.4 Organes

Chaque organe relie deux nœuds, porte un débit `ṁ` et fournit une équation par mode.

| Organe | Modes et équations |
|---|---|
| ShortPipe | `p₁ = p₂` |
| Vanne | ouverte : `p₁ = p₂` ; fermée : `ṁ = 0` |
| Clapet anti-retour | passant : `p₁ = p₂`, exige `ṁ ≥ 0` ; bloqué : `ṁ = 0`, exige `p₁ ≤ p₂` |
| Résistance | `p₁ − p₂ = ζ·ṁ·|ṁ| / (2·ρ_amont·A²)` (ou perte fixe pour le type linéaire GasLib) |
| Régulateur / vanne de régulation GasLib | **En service** (automatique) : régule `p₂ = p_consigne` ; grand ouvert `p₂ = p₁ − Δp_ouvert(ṁ)` si l'amont ne suffit pas ; se ferme (`ṁ = 0`) si l'aval est plus haut. **By-pass forcé** (commande) : `p₁ = p₂`, débit dans les deux sens. **Fermé forcé** (commande) : `ṁ = 0`. Consigne de débit : voir forme projetée. |
| Vanne à Cv | CEI 60534, écoulement compressible avec facteur de détente `Y` et écoulement critique |
| Station de compression | **Arrêt** (commande) : `ṁ = 0`. **By-pass** (commande) : `p₁ = p₂`, `ṁ ≥ 0`. **En service** : consigne et limites (§4.5) ; si la consigne est inférieure à l'aspiration et qu'un by-pass existe, la station se comporte en by-pass. |

**Commande ou calcul ?** Les états *forcés* (vanne ouverte ou fermée, by-pass forcé, arrêt) sont
des **données** de la simulation : scénario, événement, décision `.cdf`. Ce que le noyau calcule,
c'est le comportement automatique d'un organe en service. En mode NoVa, les états forcés sont
fixés par scénario ou énumérés (§4.8).

**Écriture par complémentarité (D7).** Le tableau ci-dessus décrit les modes ; le code n'écrit
pas une équation par mode mais **une équation non lisse par organe**, dont les modes sont les
branches. Notation : `a ⟂ b` signifie `a ≥ 0`, `b ≥ 0`, `a·b = 0`.

- Clapet : `0 ≤ ṁ ⟂ (p₂ − p₁) ≥ 0`. Passant si `ṁ > 0` (alors `p₂ = p₁`), bloqué si `p₂ > p₁`.
- Régulateur en service, avec `p_cible = min(p₁ − Δp_ouvert(ṁ), p_consigne)` :
  `0 ≤ ṁ ⟂ (p₂ − p_cible) ≥ 0`. On retrouve : régulation (`ṁ > 0`, `p₂ = p_consigne`), grand
  ouvert (`ṁ > 0`, `p₂ = p₁ − Δp_ouvert`), fermé (`ṁ = 0`, `p₂ ≥ p_cible`).
  **`Δp_ouvert(ṁ)` doit s'annuler à débit nul** (loi quadratique en ṁ) : avec une perte
  constante, il existerait une plage de `p₂` où l'organe resterait fermé à tort. Les pertes
  constantes des fichiers GasLib sont converties selon une règle écrite en ADR au lot L5a.
- Débit maximal `ṁ_max`, ou consigne de débit (`ṁ_max = ṁ_consigne`) : forme projetée
  `ṁ − Proj_[0, ṁ_max]( ṁ − c·(p₂ − p_cible) ) = 0`, `c > 0` étant un facteur d'échelle.
- Forme générale à plusieurs limites (stations, §4.5). Chaque limite s'écrit comme une
  **marge** `r_k ≥ 0` : `r_0 = p_consigne − p₂`, `r_1 = p₁ − p₁,min`, `r_2 = n_max − n`,
  `r_3 = P_max − P`, etc. L'organe en service vérifie `min(r_0, r_1, …, r_k) = 0` (la marge la
  plus contraignante est nulle, les autres sont positives) ; avec la possibilité de se fermer :
  `0 ≤ ṁ ⟂ min(r_0, …, r_k) ≤ 0` au sens « débit nul, ou bien marge minimale nulle ». Le lot L5
  écrit l'équation exacte et sa table de vérité, et vérifie que le signe de chaque marge est
  cohérent avec le sens dans lequel la machine agit sur la grandeur (augmenter la vitesse
  augmente `p₂`, diminue `p₁`).

Unicité. Deux organes identiques en parallèle, ou deux régulateurs de même consigne, donnent un
système singulier (la répartition du débit est indéterminée). Parades, toutes déclarées et
visibles dans le résultat : statisme sur les régulateurs (`p₂ = p_consigne − ε·ṁ`, ε donné en
option, petit) ; résistance linéaire minimale d'un organe passant ; un organe dont les deux
extrémités tombent dans le même groupe contracté porte un débit nul et est signalé.

Chaque condition devient une équation du système. Résolution :

- près de la solution, fonction `min` (ou projection) et **Newton semi-lisse** : la branche
  active est relue à chaque itération et dérivée automatiquement. C'est équivalent à une
  stratégie d'ensemble actif primale-duale ; il n'y a ni boucle externe, ni hystérésis ;
- loin de la solution, la fonction de **Fischer-Burmeister** `φ(a, b) = a + b − √(a² + b²)`
  remplace `min` : `½‖F‖²` est alors dérivable et la recherche linéaire a une direction de
  descente garantie. Le passage de l'une à l'autre se fait sur un critère de résidu, écrit dans
  `SolverOptions` ;
- règle déterministe quand `a = b` ; nouvelle tentative sur l'autre branche si la jacobienne est
  singulière ; refactorisation dès que l'ensemble actif change ; détection de cycle, puis
  continuation pseudo-transitoire (§5.1).

Chaque organe expose **deux formes** de la même loi, côte à côte dans le même module et testées
l'une contre l'autre : la forme équation (simulation) et la forme contraintes (paires `(a, b)`
et inégalités, pour le NLP, §4.8).

Pour chaque organe, le lot L5 écrit la **table de vérité** (régions de l'espace `(p₁, p₂, ṁ)` →
mode) et teste chaque région et chaque frontière. Le mode de chaque organe est une **sortie**
du calcul, relue sur la solution.

En transitoire, les organes restent algébriques : la même équation est résolue à chaque pas.

Détente isenthalpique dans tous les organes de laminage : `h(p₂, T₂, x) = h(p₁, T₁, x)`
(actif quand la thermique est activée).

### 4.5 Station de compression

Grandeurs, par machine :

```
H_ad  = κ/(κ−1) · Z₁·R_s·T₁ · [ (p₂/p₁)^((κ−1)/κ) − 1 ]        hauteur isentropique [J/kg], κ = exposant isentropique
P     = ṁ·H_ad / η_ad                                           puissance à l'arbre [W]
Q₁    = ṁ / ρ(p₁, T₁)                                           débit volumique à l'aspiration
T₂    = T₁ · [ 1 + ( (p₂/p₁)^((κ−1)/κ) − 1 ) / η_ad ]           température de refoulement
```

`κ` est l'exposant isentropique du gaz réel à l'aspiration, pas `c_p/c_v`. Avec GERG-2008, une
variante exacte est proposée en option : `H = h(p₂, s₁) − h₁`, puis `T₂` par
`h(p₂, T₂) = h₁ + H/η_ad`. Les cartes GasLib étant définies avec la formule ci-dessus, c'est elle
qui sert par défaut avec ces données.

- **Turbocompresseur** : la vitesse `n` est une **inconnue** par machine, avec l'équation
  `H_carte(Q₁, n) = H_ad(p₁, p₂)`. `H_ad(Q₁, n)` et `η_ad(Q₁, n)` biquadratiques, lignes de pompage et
  d'étouffement, plage de vitesse `[n_min, n_max]` (fichiers `.cs` GasLib).
- **Compresseur à piston** : débit `Q₁ = V_op·n`, limites de taux et de couple (formules du
  format GasLib, à recopier de la source).
- **Entraînement** : puissance maximale fonction de la vitesse et de la température ambiante ;
  consommation spécifique fonction de la puissance ; **gaz carburant** prélevé à l'aspiration
  quand l'entraînement est une turbine à gaz : l'inconnue de l'élément est le débit d'entrée
  `ṁ_e`, et le débit de sortie vaut `ṁ_s = ṁ_e − ṁ_carburant(P)`. Les bilans des deux nœuds
  utilisent chacun le leur.
- **Configuration** : étages en série d'unités en parallèle ; le débit se répartit également
  entre unités identiques ; la configuration est donnée (requête ou `.cdf`) ou choisie par
  énumération (faisable, puissance minimale).
- **Station** : pertes de charge d'entrée et de sortie, refroidisseur (`T₂` plafonnée à la
  consigne de l'aéroréfrigérant), by-pass interne.

**Commande.** Une consigne (pression de refoulement, pression d'aspiration, débit, taux ou
vitesse) et une liste de **limites**. On les écrit toutes comme des marges positives et on
impose que la plus contraignante soit nulle (forme générale du §4.4) :

- limites « hautes », qui remplacent la consigne quand elles sont atteintes : pression de
  refoulement maximale, pression d'aspiration minimale, vitesse maximale, puissance maximale,
  étouffement ;
- limites « basses », que la machine ne peut pas satisfaire seule : pompage et vitesse
  minimale. Deux traitements possibles, au choix dans les données de la station : **recyclage**
  (un débit de recyclage devient une inconnue, la machine reste sur sa ligne de pompage), ou
  statut explicite **« hors enveloppe »** avec la limite en cause. Jamais de point silencieux
  sous la ligne de pompage ;
- consigne inférieure à l'aspiration : by-pass si la station en a un
  (`p_cible = max(p₁ − Δp_bp, …)`), sinon arrêt de la compression signalé. Une station ne
  lamine jamais avec une hauteur négative.

Le résultat indique quelle équation est active et les marges aux autres limites. **Aucun point de
fonctionnement hors enveloppe n'est renvoyé sans le dire.**

### 4.6 Thermique

Conduite, régime permanent, par maille :

```
ṁ·c_p·dT/dx = − π·D·U·(T − T_sol) + ṁ·c_p·μ_JT·dp/dx − ṁ·g·sin α
```

Forme sans division par `ṁ` (valable dans les deux sens d'écoulement) ; à débit nul elle donne
`T = T_sol`.

`U` : coefficient d'échange global (donnée GasLib `heatTransferCoefficient`, ou valeur déclarée).
Nœud : mélange enthalpique, `Σ_entrants ṁ·h + ṁ_injecté·h_injecté = (Σ_sortants ṁ)·h(T_nœud)`,
avec une référence d'enthalpie **commune à toutes les compositions**. Organes : §4.4 et §4.5.

Résolution : à débits fixés, les températures aux nœuds et le long des conduites forment un
système linéaire amont (décentré selon le sens du débit). On itère hydraulique ↔ thermique
jusqu'au point fixe (critère sur T et sur p). Un arc à débit presque nul peut changer de sens
d'une itération à l'autre : le couplage est amorti, les contributions sont pondérées
continûment par le débit, et la non-convergence du point fixe est un statut explicite. Transitoire : la température est transportée avec
le gaz et relaxe vers le sol (lot L7b).

### 4.7 Qualité de gaz et énergie

- Chaque entrée a une composition. Régime permanent : à débits fixés, la composition aux nœuds
  est la solution d'un système linéaire amont en débits molaires (même structure que la
  thermique), itéré avec l'hydraulique puisque `ρ` et `Z` dépendent de `x`.
- Transitoire : **suivi par lots** dans chaque conduite (file de tranches de gaz avec masse et
  composition), sans diffusion numérique ; mélange parfait aux nœuds. Les lots sont repérés en
  **coordonnée de masse** et alimentés par les flux d'extrémité du schéma boîte (`ṁ·Δt`) : la
  masse totale des lots d'une conduite égale son linepack, exactement. La composition utilisée
  par l'équation d'état est celle du pas précédent (décalage d'un pas, documenté).
- Grandeurs dérivées par nœud et par livraison : PCS, Wobbe, densité relative, fraction H₂.
- Nominations en énergie : une sortie peut être spécifiée en kWh/h ; le débit massique s'en
  déduit par le PCS local, dans la boucle de point fixe.

### 4.8 Validation de nomination (NoVa)

Problème d'optimisation non linéaire sur **le même système** que la simulation :

- variables : pressions, débits, et **commandes** (consignes de station, de régulateur) ;
- contraintes d'égalité : équations de nœuds et d'éléments ;
- bornes : pressions contractuelles et techniques, enveloppes des machines ;
- phase 1 : minimiser la somme des écarts aux bornes ; phase 2 (si phase 1 nulle) : minimiser la
  puissance de compression ou le gaz carburant ;
- organes : quand les commandes sont libres, la consigne disparaît du problème ; l'organe est
  décrit par son **domaine de fonctionnement** (régulateur en service : `ṁ ≥ 0`,
  `0 ≤ p₁ − p₂ ≤ Δp_max` ; station : enveloppe des machines). Les consignes sont déduites du
  point trouvé. Il ne reste de complémentarité que là où elle est physique (clapets), traitée
  par relaxation régularisée (`a·b ≤ τ`, τ décroissant jusqu'à une valeur finale fixée par
  rapport à la tolérance d'acceptation) ;
- hessien exact (D5) ;
- états réellement discrets (vanne ouverte ou fermée, configuration de station) : fixés par les
  décisions fournies (`.cdf`, requête), ou explorés par énumération bornée ; pas de
  programmation en nombres entiers dans ce plan.

**Sens du verdict.**

- `Feasible` : un point a été trouvé **et** confirmé en deux temps, indépendamment de
  l'optimiseur : (1) une **simulation** est relancée avec les commandes déduites du point
  (consignes, états), en partant de ce point ; (2) toutes les bornes et enveloppes sont
  contrôlées sur le résultat de cette simulation. La simulation exige une condition de pression
  (D10) : elle est posée sur une frontière désignée dans le rapport, dont le débit calculé doit
  retrouver le débit nominé à une tolérance déclarée. Le point est joint au verdict.
- `NotFound` : aucun point trouvé. Ce n'est **pas** une preuve d'infaisabilité.
- `Infeasible` : uniquement quand c'est démontré par un argument simple (bilan de matière
  impossible, sortie non reliée à une entrée).

## 5. Numérique

### 5.1 Système et résolution

- **Préparation structurelle (D13).**
  1. Contraction : les éléments en `p₁ = p₂` (shortPipes, vannes ouvertes) fusionnent leurs
     nœuds (union-find). Leurs débits se reconstituent après coup par bilan sur un arbre couvrant
     de chaque groupe ; s'il reste une boucle d'éléments sans perte, la circulation y est
     indéterminée : elle est fixée à zéro et **signalée**. La contraction est refaite quand une
     vanne change d'état.
  2. Composantes : une composante sans condition de pression est `IllPosed` en stationnaire
     (pression indéterminée) ; en transitoire elle est légitime (gaz piégé, masse conservée).
     Ce contrôle est aussi **dynamique** : un régulateur, un clapet ou une station qui se ferme
     pendant la résolution peut isoler une zone sans demande. À chaque itération, les
     composantes des éléments passants sont recalculées ; la pression d'une zone flottante est
     figée à sa valeur courante et la zone est **signalée** dans le résultat.
  3. Rang structurel : couplage maximal sur le graphe équations-inconnues ; en cas de défaut, la
     décomposition de Dulmage-Mendelsohn désigne les équations en trop et les inconnues libres
     (par exemple deux organes qui imposent la même pression). Le message nomme les objets.
- **Inconnues.** `[p aux nœuds contractés ; ṁ par élément ; points intérieurs des conduites ;
  commandes éventuelles]`. En stationnaire, **une maille par conduite par défaut** (la forme p²
  est exacte à `Z`, `T` constants ; le raffinement est une option, testée). Le maillage fin ne
  sert qu'au transitoire et à la thermique.
- **Mise à l'échelle.** Pression et débit de référence par réseau ; lignes et colonnes
  équilibrées.
- **Algèbre linéaire.** LU creuse avec pivotage (`faer`), derrière un trait pour pouvoir changer
  de bibliothèque. Analyse symbolique faite une fois par topologie et réutilisée (itérations de
  Newton, pas de temps, cas N-1 voisins). Les blocs intérieurs des conduites sont tridiagonaux
  par blocs 2×2 : l'ordonnancement (COLAMD ou équivalent) doit donner un remplissage quasi
  linéaire ; un banc le vérifie.
- **Newton semi-lisse.** Jacobienne exacte (D5) ; traitement des organes décrit au §4.4
  (Fischer-Burmeister loin de la solution, `min` près d'elle). Recherche linéaire sur `½‖F‖²`
  mis à l'échelle. Le pas est limité pour que les pressions restent au-dessus d'un plancher
  positif ; les tables de propriétés ont un prolongement C¹ hors de leur plage.
- **Mondialisation.** En cas d'échec, continuation **pseudo-transitoire à capacité nodale** : on
  ajoute à chaque nœud un terme de stockage fictif et on avance à pas croissant jusqu'au régime
  permanent. Elle est indépendante du transitoire physique (moins coûteuse, et elle régularise
  les zones flottantes) et reste en place après le lot L6. Elle remplace la continuation en
  charge, les rampes de taux compresseur et les préréglages par taille de réseau.
- **Initialisation.** Résolution d'un réseau linéarisé (loi laminaire en p²), puis Newton.
  Démarrage à chaud systématique quand un état voisin existe (séries, N-1, capacité).
- **Convergence.** Critères relatifs : bilan de masse par nœud rapporté au débit qui traverse le
  nœud (plancher documenté), équations d'élément rapportées à leur échelle, norme du pas.
  Tolérance par défaut 1e-8 relative.
- **Statut.** `Converged`, `NotConverged { raison, itérations, pire équation }`,
  `IllPosed { objets, raison }`.
- **Déterminisme.** Mêmes entrées et mêmes options ⇒ même résultat au bit près sur une machine
  donnée. L'assemblage parallèle écrit chaque contribution d'élément dans un emplacement
  préalloué ; aucune somme ne dépend de l'ordre des fils.
- **Vérification des dérivées.** Pour chaque élément, un test compare la jacobienne automatique à
  des différences finies sur des points tirés au hasard, y compris près des raccords.

### 5.2 Intégration en temps

- Le système transitoire est **algébro-différentiel** (les organes et les nœuds sans volume
  donnent des équations algébriques). L'intégrateur doit donc être L-stable et « stiffly
  accurate » : Euler implicite (ordre 1), puis BDF2 à pas variable ou TR-BDF2 (ordre 2).
- Newton modifié : la factorisation est conservée d'une itération et d'un pas à l'autre ; on ne
  refactorise que si la convergence ralentit, si le pas change au-delà d'un rapport fixé ou si
  la topologie change. C'est le principal levier de performance en transitoire.
- Après une discontinuité (événement, saut de condition aux limites, changement d'ensemble
  actif) : un pas d'Euler implicite sans contrôle d'erreur, puis redémarrage à l'ordre 1 et
  remontée. Le pas ne descend pas sous le plancher de monotonie du schéma (§4.3).
- L'indice du système dépend de la topologie (un organe qui impose un débit entre deux conduites
  peut le porter à 2). L'estimation d'erreur ne porte donc que sur les composantes
  différentielles (masse volumique et débit moyens par maille). Rapport de pas successifs borné
  à 2 pour BDF2.
- Condensation : les inconnues intérieures d'une conduite peuvent être éliminées en un bloc à
  deux ports (complément de Schur par conduite, en parallèle). À activer si les bancs le
  justifient.
- Option ultérieure, non retenue par défaut : méthodes linéairement implicites (Rosenbrock), une
  seule factorisation par pas.

### 5.3 Budget de performance (D14)

Cibles sur une machine de bureau à 8 cœurs, à confirmer par la première mesure du lot concerné.
Un écart de plus d'un facteur 3 déclenche une analyse avant de poursuivre.

| Calcul | Cible |
|---|---|
| Stationnaire isotherme, GasLib-135 (démarrage à froid) | < 10 ms |
| Stationnaire isotherme, GasLib-582 | < 50 ms |
| Stationnaire isotherme, GasLib-4197 | < 300 ms |
| Stationnaire avec thermique et qualité, GasLib-582 | < 500 ms |
| Transitoire 24 h, GasLib-135, pas contrôlé | < 2 s |
| Transitoire 24 h, GasLib-582, pas contrôlé | < 10 s |
| Transitoire 24 h, GasLib-4197, pas contrôlé | < 2 min |
| N-1 complet en simulation, GasLib-582 (démarrage à chaud) | < 20 s |
| NoVa, GasLib-135 | < 5 s |
| Évaluation d'état du gaz (Z et dérivées) par table | < 0,2 µs ; mesure directe GERG à faire |

Ordres de grandeur qui fondent ces cibles : après contraction, GasLib-582 en stationnaire fait
de l'ordre de 10³ inconnues, GasLib-4197 de l'ordre de 10⁴ ; un transitoire sur GasLib-582 maillé
à 1–2 km, de l'ordre de 10⁴ inconnues. Ces systèmes se factorisent en bien moins d'une seconde.

Leviers, dans l'ordre : démarrage à chaud ; réutilisation de la factorisation (refactorisation
numérique à pivots figés si la bibliothèque le permet, à vérifier pour `faer`) ; contraction ;
une maille par conduite en stationnaire ; **propriétés du gaz** (voir ci-dessous) ;
condensation des conduites ; assemblage parallèle déterministe.

**Propriétés du gaz.** GERG-2008 est coûteux (résolution itérative de la masse volumique).
Régimes choisis automatiquement et annoncés dans l'estampille :

1. gaz unique, calcul isotherme : table à **une dimension** en p ;
2. gaz unique, thermique active : table bicubique en (p, T) ;
3. plusieurs sources : table sur le **simplexe des mélanges de sources** (la composition en tout
   point est une combinaison des compositions d'entrée ; avec k sources la table a k − 1
   dimensions de plus), tant que k reste petit ; au-delà, évaluation directe en parallèle.

Règles pour que Newton reste exact : le **résidu** utilise toujours la valeur du modèle retenu,
continue (jamais de re-linéarisation en cours de résolution) ; seules les dérivées peuvent être
retardées. Les dérivées renvoyées par une table sont **celles de l'interpolant**, pas des
dérivées tabulées à part. Erreur de table bornée et testée (< 1e-6 relatif sur Z).

L'EOS reste en `f64` : elle renvoie valeurs **et dérivées partielles**, et une fonction
d'adaptation les injecte dans les nombres duaux. On ne différencie pas automatiquement à travers
GERG.

## 6. Architecture

### 6.1 Découpage

`back/` devient un espace de travail Cargo :

```
back/
  Cargo.toml                      (workspace)
  crates/
    gazflow-core/                 bibliothèque de calcul : ni axum, ni tokio, ni fichiers, ni env
      src/
        units.rs                  types de grandeurs, ReferenceConditions
        gas/                      composition, eos/{gerg2008,pseudo_critical,ideal}, transport, calorific
        network/                  modèle typé : Node, Element (enum), contrôles, validation structurelle
        elements/                 une équation par organe et par mode : pipe, valve, resistor,
                                  regulator, check_valve, cv_valve, station/
        assembly/                 structure (contraction, rang), inconnues, résidu, jacobienne (AD), échelle
        linalg.rs                 trait SparseSolver, implémentation faer
        steady/                   Newton semi-lisse, mondialisation, initialisation
        transient/                maillage, schéma boîte, intégrateurs, contrôle du pas, événements
        thermal/                  profils, mélange, couplage
        quality/                  mélange stationnaire, suivi par lots
        nova/                     formulation NLP, vérificateur de point, verdict
        studies/                  N-1, capacité, séries temporelles, calibration
        options.rs                ModelOptions, SolverOptions
        result.rs                 Solution, SolveStatus, ModelStamp
    gazflow-io/                   GasLib (.net .scn .cs .cdf), GeoJSON, CSV, Shapefile, exports v2
    gazflow-server/               axum, WebSocket, stockage, API v2
    gazflow-legacy/               ancien solveur, déplacé tel quel, supprimé au lot L12
  oracles/                        conteneurs et scripts de comparaison (pandapipes, CoolProp, …)
```

### 6.2 Règles

1. `gazflow-core` ne lit ni fichier ni variable d'environnement. Un test de compilation ou un
   lint l'impose (`std::env` et `std::fs` interdits dans la bibliothèque).
2. Le réseau en entrée du noyau est **typé et validé** : un organe est une variante d'`enum`
   avec ses propres champs, pas une « conduite » avec un champ `kind`. Une valeur manquante est
   une erreur d'import, jamais une valeur par défaut silencieuse.
3. Les équations d'élément sont génériques sur le type scalaire (`f64` ou nombre dual). Une
   seule écriture sert au résidu et à la jacobienne. Chaque organe à complémentarité expose en
   plus sa forme contraintes pour le NLP (§4.4), testée contre la forme équation.
4. Le noyau renvoie `Result<Solution, SolveError>` où `Solution` n'existe que convergée. Les
   diagnostics d'un échec sont dans `SolveError`.
5. Toute réponse porte un `ModelStamp` : version, options complètes, empreinte du réseau et des
   conditions aux limites, EOS, loi de frottement, conditions de référence.
6. Aucun identifiant de jeu de données, aucun seuil par nombre de nœuds dans le noyau.

### 6.3 Flux

```
fichiers ──► gazflow-io ──► Network typé ──┐
requête API v2 (options, conditions) ──────┼──► gazflow-core ──► Solution + ModelStamp ──► API v2 / exports v2 ──► UI
                                           │        ▲
                                           └── studies (N-1, capacité, NoVa) réutilisent le même assemblage
```

## 7. Documentation cible

La documentation est un livrable de chaque lot, pas une étape finale. Règle : **un lot n'est
terminé que si sa section de documentation est écrite et relue contre le code**.

### 7.1 Arborescence

```
docs/
  science/
    README.md                 index : quel document répond à quelle question
    audit-2026-12.md          constats (figé ; on y ajoute seulement le statut « corrigé par Lx »)
    model/
      00-conventions.md       unités, signes, conditions de référence, notation
      01-gas.md               EOS, viscosité, pouvoir calorifique
      02-pipe.md              conduite stationnaire et transitoire, frottement
      03-elements.md          organes, conditions de complémentarité, tables de vérité
      04-stations.md          compression : cartes, puissance, commande, limites
      05-thermal.md
      06-quality-energy.md
      07-numerics.md          système, Newton, schéma boîte, contrôle du pas, critères
      08-nova.md              formulation, sens du verdict
    validation/
      README.md               matrice de validation : cas, oracle, seuil, statut, date
      cases/                  une fiche par cas : énoncé, solution de référence, source
    limitations.md            réécrit : uniquement les limites du noyau v2
  architecture/
    overview.md               réécrit : crates, flux, règles du §6.2
    adr/                      une décision par fichier (D1 à D12, puis les suivantes)
    api-v2.md                 contrat de l'API ; OpenAPI dans docs/contracts/
    export-contract.md        v2
  plans/
    plan-noyau-v2.md, plan-noyau-v2-lots.md
```

### 7.2 Règles de rédaction

- Chaque document de `model/` suit le même plan : **ce que le modèle représente**, équations avec
  unités, hypothèses, domaine de validité, **ce qu'il ne représente pas**, où c'est dans le code
  (chemin du module), quel cas de validation le couvre, références bibliographiques.
- Une affirmation de la doc sur le comportement du code cite un test qui la vérifie. Les mots
  « validé », « prouvé », « conservatif » exigent un cas de la matrice de validation au vert.
- La doc décrit l'état présent. L'historique des phases va dans le journal git, pas dans les
  documents de science. `equations.md` et `validation.md` actuels sont archivés dans
  `docs/archive/v1/` avec un bandeau, puis remplacés.
- `README.md` (racine du dépôt) : la section « ce que fait GazFlow » est réécrite à la fin de
  chaque lot majeur pour ne dire que ce qui est validé.
- `AGENTS.md` : la liste des sources de vérité est mise à jour au lot L1.

## 8. Stratégie de validation

Quatre niveaux, tous en intégration continue. Seuils provisoires, à figer au lot LV.

| Niveau | Contenu | Oracle | Seuil |
|---|---|---|---|
| V1 Analytique | Conduite horizontale, inclinée, série, parallèle, boucle, branche à débit nul, laminaire | Formule fermée | 1e-8 relatif |
| V2 Propriétés | Z, ρ, c_p, μ_JT, vitesse du son, viscosité, PCS sur une grille (p, T, x) | Référence première : sorties de l'implémentation NIST d'AGA8/GERG-2008 et tables de l'ISO 20765-2 ; ISO 6976. CoolProp en recoupement seulement | 1e-6 relatif contre la référence NIST ; tolérance par corrélation (viscosité) |
| V3 Vérification numérique | Solutions manufacturées, ordre de convergence en Δx et Δt, conservation de la masse, limite stationnaire, temps d'arrivée d'une onde (L/c), période d'oscillation sans frottement (4L/c pour une extrémité fermée et l'autre à pression imposée ; 2L/c fermée aux deux bouts ; avec l'intégrateur d'ordre 2), coup de bélier (Δp = ρ·c·Δv) ; plancher de monotonie du schéma | Théorie | Ordre observé ≥ 1,8 pour un schéma d'ordre 2 ; masse à 1e-10 relatif |
| V4 Inter-codes | Stationnaire : pandapipes sur GasLib-11, 24, 40, 135 et réseaux synthétiques ; faisabilité : GasModels.jl sur GasLib-40, 135, 582. Transitoire : benchmarks publiés (réseau triangulaire d'Osiadacz ; conduite longue de la littérature ; données TRR154 du corpus ; `morgen` sous Octave) | Outil tiers avec **mêmes lois de fermeture** (EOS, frottement) | 0,1 % sur p et ṁ à lois identiques ; écart expliqué sinon |

Règles :

- **Ce que chaque outil tiers sait faire est à vérifier dans sa documentation avant usage** ; le
  plan ne le garantit pas. Points à contrôler au lot LV : lois de frottement et modèle de
  compressibilité de pandapipes, et ses tolérances par défaut ; modèle de conduite et de
  compresseur de GasModels.jl (lois simplifiées : un accord de faisabilité n'est probant que
  dans un sens) ; existence et adéquation de simulateurs voisins (GasSteadySim.jl,
  GasTransientSim.jl) ; CoolProp n'applique pas exactement GERG-2008 pour les mélanges et ne
  fournit pas forcément la viscosité des mélanges ; source première du réseau triangulaire
  (souvent cité via Ke et Ti, 2000) ; `morgen` est une plateforme de réduction de modèle,
  utilisable seulement en recoupement.
- Avant de comparer, on aligne EOS, loi de frottement, conditions de référence et conditions aux
  limites, et on l'écrit dans la fiche du cas. Un écart résiduel a une cause identifiée ou le
  cas est rouge.
- Les oracles tournent dans des conteneurs dédiés (`back/oracles/`), produisent des fichiers de
  référence versionnés avec l'empreinte de l'outil, et ne sont relancés que sur demande ;
  l'intégration continue compare GazFlow à ces fichiers.
- Tests de propriété (génération aléatoire de petits réseaux) : conservation de la masse,
  invariance par renversement d'orientation d'un arc, invariance par renumérotation, symétrie.
- `docs/science/validation/README.md` est généré ou vérifié par un script à partir des résultats
  de tests, pour qu'il ne puisse pas diverger du code.

### 8.1 Où placer les tests

Principe : **chaque test est placé à l'étage le plus bas capable d'attraper le défaut visé**, et
chaque étage a un oracle qui ne dépend pas du code testé. Un défaut de loi physique doit faire
échouer un test d'élément en quelques millisecondes, pas un test de réseau en fin de chaîne.

| Étage | Ce qu'on y teste | Oracle | Où | Durée |
|---|---|---|---|---|
| T0 Propriétés du gaz | Z, ρ, dérivées, c_p, μ_JT, viscosité, PCS ; table contre évaluation directe | CoolProp, points de contrôle des normes | `gas/` (tests unitaires + fichiers de référence) | ms |
| T1 Équation d'élément | Résidu nul sur un état calculé à la main, pour chaque organe et chaque branche ; unités ; signe ; symétrie par renversement | Formule fermée, calcul à la main écrit dans le test | `elements/*` | ms |
| T2 Dérivées | Jacobienne et hessien automatiques contre différences finies, points aléatoires, y compris aux raccords et aux frontières de branche | Différences finies | test générique sur le trait d'élément | ms |
| T3 Structure | Contraction, composantes, rang, messages d'erreur nommés | Petits graphes construits à la main | `assembly/structure.rs` | ms |
| T4 Réseau analytique | Cas V1 : solution fermée de bout en bout | Formule fermée | `tests/validation/v1_*` | < 1 s |
| T5 Invariants | Bilan de masse, d'énergie, par constituant ; invariance par orientation (éléments passifs) et renumérotation ; déterminisme au bit près ; résultat indépendant du mode ou de l'état de départ | Propriété elle-même, sur réseaux aléatoires (`proptest`) | `tests/properties/` | secondes |
| T6 Vérification numérique | Ordres de convergence, conservation, ondes (V3) | Théorie, solutions manufacturées | `tests/validation/v3_*` | secondes à minutes |
| T7 Inter-codes | Cas V4 contre fichiers de référence d'outils tiers | pandapipes, GasModels.jl, benchmarks publiés | `tests/validation/v4_*` | minutes |
| T8 Études | NoVa, N-1, capacité, calibration sur cas d'école à réponse connue ; point faisable rejoué en simulation | Seuil calculable, expérience jumelle | `studies/`, `nova/` | secondes |
| T9 Contrat | Réponses conformes à l'OpenAPI v2 ; présence de `status` et `model_stamp` ; unités | Schéma | `gazflow-server/tests/` | secondes |
| T10 Parcours | Démonstration complète dans le navigateur | Scénario écrit | front | minutes |
| TP Performance | Bancs du §5.3 | Cible chiffrée | `benches/` | minutes |

Règles de placement :

1. **Un test sentinelle par constat d'audit.** Chaque `A-…` reçoit un test nommé d'après lui
   (`audit_a_c1_regulator_flow_equals_demand`), placé à l'étage le plus bas possible. Il échoue
   sur l'ancien comportement. La table de correspondance constat → test est dans l'audit.
2. **Tests aux frontières, pas au milieu.** Pour toute loi par morceaux : un test de chaque côté
   et un sur la frontière (Re = 2000 et 4000 ; débit nul ; changement de sens ; `p₁ = p_consigne`
   ; limite d'enveloppe ; écoulement critique ; pas de temps qui tombe sur un événement).
3. **Tests de dégénérescence.** Débit nul partout ; réseau sans demande ; conduite très courte et
   très longue dans le même réseau ; dénivelée seule sans débit (colonne hydrostatique, solution
   fermée) ; 100 % H₂ ; une seule maille.
4. **Tests différentiels entre chemins du noyau.** Stationnaire = limite du transitoire à données
   constantes ; thermique désactivée = isotherme ; composition uniforme = sans suivi de qualité ;
   1 maille = n mailles en gaz parfait ; NoVa à commandes figées = simulation ; table EOS =
   évaluation directe. Ces égalités coûtent peu et attrapent la plupart des régressions.
5. **Tests de mutation ciblés.** Pour les formules critiques (loi de conduite, hauteur
   isentropique, complémentarité du régulateur), vérifier une fois avec `cargo-mutants` que la
   suite tue les mutations (constante, signe, exposant). Une mutation qui survit = un test
   manquant. C'est le contrôle direct du défaut constaté à l'audit : une suite verte sur une
   physique fausse.
6. **Aucune valeur attendue issue de GazFlow** sans recoupement (D11). Les instantanés (`insta`)
   sont réservés aux formats (parseurs, exports), jamais aux résultats physiques.
7. **Trois vitesses.** `rapide` (T0 à T5, T8, T9 ; moins de 60 s au total ; à chaque
   modification) ; `validation` (T6, T7, mutation ciblée ; à chaque demande de fusion) ;
   `nocturne` (grands réseaux, 24 h de transitoire, TP complet, T10). Un test lent n'est jamais
   désactivé : il change de vitesse.
8. **Pas d'état partagé entre tests** : plus de variable d'environnement modifiée en test, plus
   de fichier commun ; les tests tournent en parallèle dans n'importe quel ordre.
9. **Données de test minimales et lisibles.** Les réseaux d'école sont construits par une petite
   bibliothèque de fabrication (`testkit` : `ligne()`, `y()`, `boucle()`, `station_sur_ligne()`),
   pas copiés d'un test à l'autre ; les valeurs attendues portent en commentaire leur calcul.

## 9. Hors périmètre et suites possibles

- Comparaison à SIMONE : nécessite des cas fournis par un exploitant.
- Estimation d'état multi-instants avec détection de mesures aberrantes (la calibration est
  seulement remise d'aplomb au lot L10).
- Preuve d'infaisabilité (relaxations convexes, solveur global), optimisation en nombres entiers
  des configurations.
- Optimisation dynamique, détection de fuite, stockages souterrains, GNL.
- Transitoire rapide avec terme convectif validé (rupture de conduite).

## 10. Risques

| Risque | Parade |
|---|---|
| Newton semi-lisse qui stagne à un point de non-dérivabilité (plusieurs organes qui commutent ensemble) | Recherche linéaire ; continuation pseudo-transitoire ; statut explicite avec les organes concernés ; cas d'école dédiés au lot L5 |
| Coût de GERG-2008 | Trois régimes du §5.3 ; mesure dès le lot L2 |
| Système singulier sur données réelles (boucles sans perte, pressions imposées en double) | Contraction et analyse structurelle (D13) avant tout calcul |
| Forme p² du schéma boîte non conforme | Tests d'ordre au lot L6 ; repli documenté sur la forme en p |
| Outils tiers aux lois de fermeture différentes | Implémenter dans GazFlow les fermetures de l'outil (EOS pseudo-critique, Nikuradse) pour la comparaison |
| Durée de la double maintenance ancien / nouveau noyau | L'ancien noyau est gelé dès L0 (corrections de véracité seulement) ; bascule de l'API au lot L11 |
| GasLib-582 toujours difficile | Le plan ne promet pas sa convergence ; il promet un statut honnête et un diagnostic (A-H1) |
