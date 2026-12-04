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

## Import et intégrité des données L3

| Contrôle | Référence | Résultat et sentinelle |
|---|---|---|
| Réseaux et équipements des six instances GasLib | 16 empreintes du corpus, topologies et catalogues publiés | Lecture de 11, 24, 40, 135, 582 et 4197 nœuds, conservation des gaz, ζ et cartes. `published_topologies_and_catalogs_load_without_normalizing_mixed_densities` |
| Nominations et pressions | Bornes GasLib, densités normales déclarées et référence de pression explicite | Une borne reste une borne. Une densité ambiguë demande une valeur explicite. `two_distinct_source_densities_require_explicit_exit_density` |
| Consigne de régulateur local | Alternative `pressureSet` ou différentiels dans `Gas.xsd` | 20 barg donnent 2 101 325 Pa absolus avec l’atmosphère de référence. `local_regulator_setpoint_survives_network_import` |
| Cartographie | CSV, GeoJSON, Shapefile et corpus d’erreurs topologiques | Identifiants, unités, projection, longueurs géodésiques et erreurs nommées. `projected_shapefile_uses_prj_and_rejects_conflict`, `named_diagnostics_for_mixed_geojson_topology_corpus` |

[Modèle de données](../../architecture/data-model.md) · [Guide cartographique](../../architecture/cartographic-import.md) · [Empreintes des fichiers](../../testing/references/gaslib-import.sha256)

## Contrats de fondation L1

| Cas | Référence | Test ou cible |
|---|---|---|
| Pression absolue et relative, débit orienté, conditions de volume | Valeurs SI explicites et conversions réversibles | `gazflow-core --test foundations` |
| Diagnostic de convergence et provenance | Bornes des options et empreintes des entrées | `gazflow-core --test foundations` |
| Isolement du calcul | Bibliothèque sans accès à l’environnement d’exécution, au stockage et au web | `gazflow-core --test architecture` |
| Dérivation locale et absence d’allocation | Polynômes à gradient et hessien fermés | Tests `real`, `elements` et `ad_no_alloc` |
| LU creuse sur une selle de 100 000 inconnues | Résidu du système, remplissage, médianes de la base Git | Banc Criterion `sparse_saddle` |
