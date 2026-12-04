# Matrice de validation du noyau v2

## Contrôles de transition du lot L0

Ces tests vérifient la présentation des résultats du moteur 0.2.x. Leur réussite établit que les consommateurs distinguent un état exploitable d'un calcul inachevé. La qualification physique du noyau v2 commence avec les cas V1 à V4 du lot LV.

| Cas | Entrée | Résultat attendu | Test |
|---|---|---|---|
| N-1 non convergé | Itéré de Newton retourné avec un résidu supérieur à la tolérance | Cas compté parmi les non résolus | `contingency_does_not_count_an_unconverged_iterate_as_held` |
| Capacité à charge partielle | Continuation plafonnée en dessous de la charge demandée | Fraction de débit indisponible | `study_sink_does_not_report_a_fraction_at_unconverged_nomination` |
| Reconstruction d'un point IPOPT | Même pression aux deux extrémités d'une conduite horizontale, demande de 3 Nm³/s, résidu annoncé de 0,000001 Nm³/s | Le bilan recalculé aux pressions publiées vaut environ 3 Nm³/s. Le résultat est non résolu. | `ipopt_rejects_an_inconsistent_residual_at_the_published_pressures` |
| Comparaison TRR154 | Pressions identiques à la référence | Le test accepte un écart nul | `test_trr154_steady_smoke_accepts_exact_pressure_match` |

Le [protocole historique](../validation.md) décrit les seuils de non-régression de la version 0.2.x.

## Contrats de fondation L1

| Cas | Référence | Test ou cible |
|---|---|---|
| Pression absolue et relative, débit orienté, conditions de volume | Valeurs SI explicites et conversions réversibles | `gazflow-core --test foundations` |
| Diagnostic de convergence et provenance | Bornes des options et empreintes des entrées | `gazflow-core --test foundations` |
| Isolement du calcul | Bibliothèque sans accès à l’environnement d’exécution, au stockage et au web | `gazflow-core --test architecture` |
| Dérivation locale et absence d’allocation | Polynômes à gradient et hessien fermés | Tests `real`, `elements` et `ad_no_alloc` |
| LU creuse sur une selle de 100 000 inconnues | Résidu du système, remplissage, médianes de la base Git | Banc Criterion `sparse_saddle` |

## Comparaisons des cas neutres

Chaque fiche relie la donnée d'entrée, la sortie indépendante et la commande de régénération. V1 désigne une solution analytique, V2 une propriété de gaz, V3 vérifie le schéma numérique par la théorie (solution manufacturée, conservation, ordre de convergence ou propagation d’une onde). V4 compare le calcul à un second logiciel ou aux courbes d’un benchmark publié. Avant la comparaison, vérifier que les lois de frottement, l'équation d'état, les conditions de référence, l'orientation et les unités sont identiques. Une observation calculée avec une autre fermeture doit faire l'objet d'un recoupement distinct.

Le rapport compare chaque champ selon son pointeur JSON. Le rapport écart/seuil vaut zéro si les valeurs coïncident et dépasse un en cas d'échec. Les cellules concernant un futur solveur conservent leur état en attente ou en échec. La comparaison analytique du réseau pandapipes vérifie l'oracle indépendamment du solveur GazFlow.

Les [références transitoires](transient/README.md) précisent quelles pressions et quels débits existent pour Cha09, TRR154 et le triangle d’Osiadacz. Une valeur initiale seule permet de tester l’initialisation.

| Référence documentaire | Niveau | Statut | Suite au lot L6 |
|---|---|---|---|
| [Triangle d’Osiadacz](transient/osiadacz_triangle/README.md) | V4 | Référence partielle | Pressions graphiques Osiadacz, débits graphiques Pambour et SIMONE, paramètres de fermeture et base massique à documenter avant une comparaison qualifiante. |

Le profil rapide Rust a pris 0,74 s, lancement du conteneur compris, sur le poste local après compilation le 4 décembre 2026. La CI mesure de nouveau sa durée avec un plafond de 60 s.

<!-- validation-matrix:start -->
| Cas | Niveau | Comparaison | Référence | Tolérances | Écart max / seuil | Statut | Détail |
|---|---|---|---|---|---|---|---|
| [v1_horizontal](cases/v1_horizontal/README.md) | V1 | GazFlow | closed_form | 1e−8 relatif, absolu si zéro | n/d | Rouge | résultat hydraulique du noyau v2 manquant (L4) |
| [v1_incline](cases/v1_incline/README.md) | V1 | GazFlow | closed_form | 1e−8 relatif, absolu si zéro | n/d | Rouge | résultat hydraulique du noyau v2 manquant (L4) |
| [v1_laminar](cases/v1_laminar/README.md) | V1 | GazFlow | closed_form | 1e−8 relatif, absolu si zéro | n/d | Rouge | résultat hydraulique du noyau v2 manquant (L4) |
| [v1_loop](cases/v1_loop/README.md) | V1 | GazFlow | closed_form | 1e−8 relatif, absolu si zéro | n/d | Rouge | résultat hydraulique du noyau v2 manquant (L4) |
| [v1_parallel](cases/v1_parallel/README.md) | V1 | GazFlow | closed_form | 1e−8 relatif, absolu si zéro | n/d | Rouge | résultat hydraulique du noyau v2 manquant (L4) |
| [v1_series](cases/v1_series/README.md) | V1 | GazFlow | closed_form | 1e−8 relatif, absolu si zéro | n/d | Rouge | résultat hydraulique du noyau v2 manquant (L4) |
| [v1_zero_branch](cases/v1_zero_branch/README.md) | V1 | GazFlow | closed_form | 1e−8 relatif, absolu si zéro | n/d | Rouge | résultat hydraulique du noyau v2 manquant (L4) |
| [v2_coolprop_heos](cases/v2_coolprop_heos/README.md) | V2 | GazFlow | CoolProp HEOS | voir le cas | n/d | En attente | observation GazFlow attendue |
| [v2_isenthalpic_throttle](cases/v2_isenthalpic_throttle/README.md) | V2 | GazFlow | CoolProp HEOS | voir le cas | n/d | En attente | observation GazFlow attendue |
| [v4_gasmodels_horizontal](cases/v4_gasmodels_horizontal/README.md) | V4 | Contrôle de l’oracle | closed_form | voir le cas | 1.899e-10 | Réussi | 3/3 conformes |
| [v4_gasmodels_horizontal](cases/v4_gasmodels_horizontal/README.md) | V4 | GazFlow | GasModels.jl WPGasModel / Ipopt | voir le cas | n/d | En attente | observation GazFlow attendue |
| [v4_morgen_cha09_period](cases/v4_morgen_cha09_period/README.md) | V4 | GazFlow | morgen ode_end / imex1 | voir le cas | n/d | En attente | observation GazFlow attendue |
| [v4_pandapipes_three_nodes](cases/v4_pandapipes_three_nodes/README.md) | V4 | Contrôle de l’oracle | closed_form | voir le cas | 0.000e0 | Réussi | 5/5 conformes |
| [v4_pandapipes_three_nodes](cases/v4_pandapipes_three_nodes/README.md) | V4 | GazFlow | pandapipes | voir le cas | n/d | En attente | observation GazFlow attendue |

<!-- validation-matrix:end -->
