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
