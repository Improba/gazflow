# Organes algébriques

Les pressions `p₁` et `p₂` sont absolues et strictement positives. Le débit `ṁ` est massique et positif dans le sens `1 → 2`. Les lois ci-dessous s'appliquent localement au stationnaire et au transitoire. Les commandes et la topologie sont des données. Le mode calculé est lu sur une solution, à la tolérance de lecture fournie, sans modifier l'équation ou les conditions aux limites. [Plan §4.4](../../plans/plan-noyau-v2.md) · [D07](../../architecture/adr/d07-complementarite.md)

## Complémentarité et projection

Pour `0 ≤ a ⟂ b ≥ 0`, `min(a,b)=0` et `FB(a,b)=0` expriment la même loi, avec `FB(a,b) = a + b − √(a²+b²)`. Les arguments sont rendus adimensionnels avec des échelles strictement positives, propres aux pressions et aux débits. À égalité, `min` dérive le premier argument. À l'origine, `FB` prend le gradient généralisé symétrique `(1−1/√2, 1−1/√2)`. La courbure locale de ce choix est nulle à ce seul point, où la fonction n'a pas de Hessien classique.

Avec une borne supérieure `u`, le résidu projeté est `a − Proj_[0,u](a − b)`. La projection dérive son argument intérieur aux deux seuils quand l'intervalle est de largeur positive. La version Fischer-Burmeister du même intervalle utilise `FB(a, −FB(u−a, −b))`. Lorsque `u = 0`, les deux résidus se réduisent à `a` et la marge `b` est libre. En contraintes NLP, une borne `u > 0` s'écrit `a ≥ 0`, `u−a ≥ 0`, `−ab ≥ 0` et `(u−a)b ≥ 0`. Cette écriture n'a pas de variable auxiliaire. Pour les deux versions de l'équation, la forme contraintes et la lecture du mode restent identiques.

## Clapet anti-retour

Soit `a = ṁ/ṁ_échelle` et `b = (p₂−p₁)/p_échelle`.

| Région admissible | Mode | Équation active |
|---|---|---|
| `ṁ > 0` et `p₁ = p₂` | Passant | Pressions égales |
| `ṁ = 0` et `p₂ > p₁` | Bloqué | Débit nul |
| `ṁ = 0` et `p₁ = p₂` | Frontière passant/bloqué | Deux marges nulles |
| Toute autre combinaison | Hors loi | Débit négatif, marge négative ou produit non nul |

Avec une pression amont strictement supérieure à l'aval, un état à débit nul ne satisfait pas la loi. Le clapet est idéal et n'inclut ni seuil de craquage ni perte en passage.

## Régulateur en service

Les bornes internes du détendeur sont à `p₁,int = p₁ − Δp_entrée` et `p₂,int = p₂ + Δp_sortie`. Pour les pertes fixes GasLib d'un régulateur en service, `Δp_i = ξ_i` exactement, sans régularisation du signe du débit. La loi anti-retour du service n'admet que `ṁ ≥ 0` : la branche en service ne voit jamais de débit inverse, et la perte fixe y est une constante de la pression disponible `p_ouvert`. À débit nul, la complémentarité `ṁ ≥ 0 ⊥ p₂ − p_cible ≥ 0` donne la limite à débit nul de la perte multivoque : le régulateur est fermé dès que `p₂ ≥ min(p_régulation, p₁ − ξ_entrée − ξ_sortie)`. La saturation, écart disponible inférieur à la perte fixe totale, est donc le mode discret `AutomaticClosed`, sélectionné par la complémentarité comme toute fermeture automatique, sans lissage entre ouvert et fermé. **Erreur de régularisation publiée : 0 Pa** pour tout `ṁ > 0`. Le test unitaire `fixed_terminal_losses_are_exact_at_every_positive_flow` vérifie une marge exactement nulle de `10⁻¹²` à `10³` kg/s, et `fixed_terminal_losses_carry_no_regularization_error_at_small_flow` la pression aval d'un régulateur grand ouvert à `10⁻³` Pa près de `10⁻⁶` à 2 kg/s. Le NLP de NoVa emploie la même constante. Les résistances à perte fixe, bidirectionnelles, gardent la régularisation `ξ·ṁ/√(ṁ² + ε²)` de la [fiche des conduites](02-pipe.md). Le by-pass n'applique aucune perte terminale. Un débit de référence physique n'est requis que si l'étude choisit de convertir la perte fixe en une loi quadratique et déclare la provenance du point. [Pertes des régulateurs GasLib](../../architecture/adr/l5a-pertes-regulateur-gaslib.md)

En service, la détente interne à débit positif exige `p₁,int ≥ p₂,int`. La pression maximale disponible au nœud aval est `p_ouvert = p₁ − Δp_entrée − Δp_sortie`, avec une éventuelle perte quadratique native imputée en plus. La consigne et le statisme `s ≥ 0` restent définis au nœud aval, soit `p_régulation = p_consigne − s·max(ṁ,0)`. La pression cible est `min(p_ouvert, p_régulation)` avec une consigne, ou `p_ouvert` sans consigne. Si la consigne est au-dessus de la pression disponible, le régulateur grand ouvert conserve les pertes terminales. Le résidu utilise `a = ṁ/ṁ_échelle` et `b = (p₂ − p_cible)/p_échelle`. En cas de coïncidence des deux pressions cibles, le calcul dérive `p_ouvert` et restitue la coïncidence dans le mode. Le statisme lève l'indétermination du partage entre régulateurs identiques à la même pression aval.

**Consigne amont et limites actives (décembre 2026).** Trois champs optionnels de la commande `in_service` s'ajoutent, absents par défaut : `inlet_pressure_setpoint_pa_abs` (consigne amont `p₁,cons`), `min_inlet_pressure_pa_abs` (`p₁,min`) et `max_outlet_pressure_pa_abs` (`p₂,max`). Le principe est que les limites sont dures et la consigne molle ([organes pilotés](10-organes-pilotes.md), §2 et §3.1). Chaque condition déclarée a un excès normalisé, positif en cas de violation : `(p₂ − p_ouvert)/p_s` et `(p₂ − p_régulation)/p_s` (existants), `(p₂ − p₂,max)/p_s`, `(p₁,cons − p₁)/p_s`, `(p₁,min − p₁)/p_s`. La marge de pression du résidu est `b = max` de ces excès, et le résidu reste `a − Proj[0,u](a − b)` (ou `min(a, b)` sans plafond). Pour les seuls excès existants, `b = (p₂ − min(p_ouvert, p_régulation))/p_s` : la loi précédente est le cas particulier, au bit près (`without_new_fields_the_residual_is_the_legacy_formula_bit_for_bit`). À égalité, `Real::max` garde le premier argument : l'excès grand ouvert et consigne aval est évalué en premier, donc le calcul dérive `p_ouvert` comme avant. Une consigne amont et une consigne aval peuvent coexister, la plus restrictive gouverne. La sélection reste dans Newton, continue, sans hystérésis. Les nouveaux champs sont **seuls actifs** : les limites du réseau (`ActiveLimits`, `ServiceLimits`) gardent leur rôle de contrôle a posteriori (`OutsideTechnicalLimits`). Le mode publie la branche de pression la plus restrictive : `Regulating`, `WideOpen` ou `Coincident` (existants), `InletSetpoint`, `InletMinimum`, `OutletMaximum` (nouveaux, `snake_case`). Une condition active ne remplace la lecture grand ouvert ou consigne aval que si elle est plus restrictive au-delà de la tolérance ; entre conditions actives à égalité, l'ordre de l'énumération l'emporte (la frontière n'est publiée qu'avec le plafond de débit, `FlowPressureBoundary`). Si aucun point à débit positif ne respecte les conditions, le régulateur est fermé (`AutomaticClosed`), ce qui reste cohérent avec la perte fixe constante ci-dessus. Cas d'école vérifiés à `1e-6` relatif sur le débit (`1e-9` kg/s au plafond) et 1 Pa sur la pression (`tests/regulator_limits.rs`) : C1, plafond de débit à 50 kg/s puis pression amont minimale à 50 bar ; C2, plafond puis pression aval maximale à 45 bar, identique à la consigne de pression aval existante ; C3, consigne amont à 55 bar puis fermeture quand la source tombe à 54 bar. Le domaine ajustable du NLP de NoVa (`adjustable_domain`) n'emploie pas ces champs et ne les lit pas. En transitoire, le calendrier interpole les trois champs comme les consignes existantes.

Jusqu'en décembre 2026, ces pertes suivaient la régularisation des résistances, de pente `ξ/ε` à débit nul. Un échelon de 0 à 2 kg/s faisait alors stagner Newton (« Newton merit function stalled »), et le stationnaire ne convergeait pas à moins d'environ 100 Pa de la perte totale. Avec la loi constante, les deux cas convergent. Un régulateur à 0,8 bar de pertes terminales, alimenté à 40 bar absolus, débite dans une conduite de 10 km initialement au repos. Après un échelon de soutirage de 0 à 2 kg/s, chaque pas d'Euler implicite de 60 s converge. Le régulateur reste fermé tant que le stock en conduite couvre la demande, puis s'ouvre et tient `min(p_consigne, p₁ − 80 kPa)` à 1 Pa près, en régulation comme grand ouvert (`zero_to_two_kg_s_step_through_fixed_loss_regulator_holds_the_setpoint`). Avec des pressions imposées de part et d'autre d'un régulateur grand ouvert suivi d'une résistance en traînée, l'écart `80 kPa + δ` converge pour δ = ±50, ±10 et 0 Pa. Pour δ > 0, le régulateur est ouvert et la résistance prend δ. Pour δ < 0, il est fermé, `AutomaticClosed`, à débit nul. À δ = 0, le point est la frontière de fermeture (`imposed_difference_near_the_total_fixed_loss_converges_to_the_expected_mode`). Reste une limite indépendante des pertes fixes : un régulateur fermé avec une marge de pression positive, seule alimentation d'un nœud sans stockage, rend la jacobienne généralisée du pas implicite singulière. Le pas échoue alors avec l'erreur explicite « zero Jacobian column for pressure at b in the current active set », avec ou sans pertes terminales (`closed_regulator_feeding_a_node_without_storage_reports_the_singular_active_set`). [Limites](../limitations.md)

| Région de débit | Marge nécessaire | Mode |
|---|---|---|
| `ṁ = 0`, hors plafond nul | `b > 0` | Fermé automatiquement |
| `ṁ = 0`, hors plafond nul | `b = 0` | Frontière fermeture/adhérence à la cible |
| `ṁ > 0` sans plafond, ou `0 < ṁ < ṁ_max` | `b = 0`, `p_régulation < p_ouvert` | Régulation de pression |
| Même région | `b = 0`, `p_ouvert < p_régulation`, ou pas de consigne de pression | Grand ouvert |
| Même région | `b = 0`, `p_ouvert = p_régulation` | Coïncidence régulation/grand ouvert |
| `ṁ = ṁ_max > 0` | `b < 0` | Débit au plafond, avec marge de pression disponible |
| `ṁ = ṁ_max > 0` | `b = 0` | Frontière débit au plafond/cible de pression, avec la branche de pression identifiée |
| `ṁ_max = 0` et `ṁ = 0` | `b` libre | Plafond de débit nul |
| Toute autre combinaison | Hors loi | Retrait inverse, débit hors intervalle ou incompatibilité débit/marge |

Le plafond appliqué est la plus petite valeur déclarée entre le maximum de débit et la consigne de débit. La consigne de débit est atteinte si le réseau laisse la marge nécessaire. Une borne de débit non déclarée ne devient pas un plafond fini. Les contraintes techniques déclarées pour le service, dont la pression minimale d'entrée, la pression maximale de sortie et les bornes de réduction, s'appliquent aux points traversés avec `ṁ > 0`. Leurs marges peuvent s'écrire `a·marge ≥ 0`, avec `a` non négatif par la loi. La pression minimale d'entrée et la pression maximale de sortie portent sur les pressions aux brides `p₁` et `p₂`, pertes terminales non déduites. Les bornes de réduction `pressureDifferentialMin/Max` portent sur la vanne elle-même, entre les pressions internes : `Δp_vanne = (p₁ − Δp_entrée) − (p₂ + Δp_sortie) = p_ouvert − p₂`, où les pertes sont celles de la branche grande ouverte (pertes fixes constantes, traînée et perte quadratique étalonnée). Cette lecture suit la chaîne résistance d'entrée, vanne de régulation, résistance de sortie de Schmidt et al., §2.2.1, figure 13. Le NLP de NoVa emploie les mêmes marges (`adjustable_domain` appelle les marges du service). Le test `pressure_reduction_bounds_apply_to_the_internal_differential` la fixe à 1 Pa près. Leur contrôle est distinct du résidu scalaire de commande. Un résidu nul avec une marge technique violée donne un point inadmissible. La validation de la topologie, l'identification des zones flottantes et la résolution du système restent du ressort de l'assemblage.

## Commandes forcées du régulateur

| Commande et région | Mode | Équation et domaine |
|---|---|---|
| Fermeture forcée, `ṁ = 0` | Fermé forcé | `ṁ = 0` quelle que soit la différence de pression |
| Fermeture forcée, `ṁ ≠ 0` | Hors loi | Résidu de débit non nul |
| By-pass interne autorisé, `p₁ = p₂`, débit dans les bornes | By-pass direct, au repos ou inverse selon le signe | `p₁ = p₂` et bornes de débit déclarées, limites incluses |
| By-pass, pression différente ou débit en dehors des bornes | Hors loi | Égalité ou borne violée |
| By-pass interne demandé sans chemin interne autorisé | Configuration invalide | Si le by-pass est un élément distinct, commander cet élément dans la topologie |

Pour GasLib, `internalBypassRequired=1` demande de représenter le by-pass interne. À `0`, le chemin correspondant est déjà fourni dans la topologie. Le passage entre service, by-pass et fermeture est discret. Le by-pass annule les pertes terminales et laisse passer le débit signé autorisé par `flowMin` et `flowMax`, y compris un petit débit inverse si la borne basse est négative. En service, le régulateur reste unidirectionnel. [Schmidt et al., §2.2.1, figure 13 et paragraphe suivant](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=11) · [Pfetsch et al., §2.2, équations (12) et (13)](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=6)

## Vanne à coefficient de débit Cv

La [fiche de la vanne Cv](03-cv.md) donne les équations CEI 60534, les coefficients directionnels, les régions de fonctionnement et la table de vérité.

## Commandes de simulation

Les consignes d'une simulation appartiennent à `SimulationConditions.regulation`, indexé par identifiant d'organe. Les caractéristiques installées appartiennent au réseau. Une commande et un équipement incompatibles donnent une erreur nommée avant Newton.

| Organe | Données du réseau | Commande du scénario |
|---|---|---|
| Régulateur en service | Consigne locale éventuelle, bornes de pression et de débit, pertes terminales | `in_service` accepte `pressure_setpoint_pa_abs`, `flow_setpoint_kg_s`, `max_flow_kg_s`, le statisme `droop_pa_per_kg_s`, la consigne amont `inlet_pressure_setpoint_pa_abs` et les limites actives `min_inlet_pressure_pa_abs` et `max_outlet_pressure_pa_abs`. La consigne locale du réseau s'applique en l'absence de consigne de pression dans le scénario. |
| Régulateur en by-pass ou fermé | Présence du by-pass et bornes de débit orientées | `forced_bypass` ou `forced_closed`. Une demande de by-pass interne exige que le modèle du réseau en autorise un. |
| Vanne à Cv | Coefficient nominal `cv`, diamètre `sizing.diameter_mm`, facteurs `forward` et, si disponibles, `reverse` (`x_t`, `x_tp`, `piping_factor`) | `effective_cv` porte le coefficient effectif `cv` au réglage demandé. |
| Clapet | Orientation des deux ports | Ouverture ou fermeture calculée par la loi anti-retour. |

Dans les fichiers GasLib, un attribut `internalBypassRequired` omis sur un régulateur a la valeur 1 définie par le schéma. L'importeur peut donc identifier le by-pass de CV01 dans GasLib-24, dont les pertes en service restent documentées séparément. Pour les données natives, l'autorisation de by-pass peut être déclarée directement. [Schéma GasLib, type controlValve, p. 145](https://gaslib.zib.de/download/schemaDocumentation.pdf#page=145)

## Raccord à l'assemblage

La loi de régulation grande ouverte ajoute aux pertes étalonnées les pertes terminales déclarées en coefficient de traînée, avec `Δp = Σ ζᵢ·max(ṁ,0)²/(2 Aᵢ² ρ(pᵢ,T,x))`. Chaque masse volumique est évaluée à la pression du port concerné avec l'EOS ou la table explicitement choisie pour le calcul. La dérivation locale inclut cette dépendance. Si les équations convergent avec une borne technique violée, la sortie identifie la borne et l'organe dans l'avertissement et publie le mode hors limites techniques. La qualification de faisabilité exploite ce statut séparément.

La loi Cv utilise le rapport calorique `cₚ/cᵥ` du port effectivement amont. Pour une table, ses dérivées en pression proviennent de l'interpolant des deux capacités calorifiques. Pour une EOS directe, la dérivée de masse volumique provient de l'EOS, et la dérivée du rapport calorique est calculée par différences centrées à température et composition fixées, avec la même EOS. Le rapport calorique ne se confond pas avec l'exposant isentropique de la table GERG.

Une pression flottante remplace temporairement une seule ligne de bilan par sa pression de référence. L'assemblage conserve le bilan physique de cette ligne et le contrôle avant publication. En transitoire, seule une zone sans conduite (donc sans stock) peut flotter : sa référence est la pression du début de pas, corrigée jusqu'à la pression d'ouverture d'un organe de frontière ([numérique](07-numerics.md#premier-pas-transitoire-euler)). Le motif CSC couvre les deux branches de régulation et la diagonale de l'ancrage. La transparence linéaire des organes retenus sert uniquement à l'initialisation du solveur.
