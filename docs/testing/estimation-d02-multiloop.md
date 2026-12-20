# D02 · Recette R12 sur un réseau passif multimailles

Ce protocole fixe le jeu d’essai, les perturbations et les critères avant exécution. Il étend la [recette à une maille](estimation-d02-mesh.md) sur la même API d’estimation hors ligne. Les pressions de D et E, tous les débits de conduite et l’injection d’équilibrage en A sont réservés au contrôle.

## Vérité analytique

Quatre nœuds A, B, C et D forment un graphe complet. Une conduite relie D au nœud terminal E. Les cycles A-B-C-A, A-B-D-A et A-C-D-A sont indépendants et partagent les conduites AB, AC et AD. Le banc fixe les orientations et les coefficients suivants.

| Conduite | Orientation | K (10⁸ Pa²/(kg/s)²) |
| --- | --- | ---: |
| `ab` | A → B | 1,0 |
| `ac` | C → A | 1,4 |
| `ad` | A → D | 1,7 |
| `bc` | B → C | 0,8 |
| `bd` | D → B | 1,3 |
| `cd` | C → D | 1,1 |
| `de` | E → D | 1,6 |

Le rejeu comporte 16 instants espacés de 300 s, numérotés de 0 à 15. À l’instant `i`, la pression absolue en A vaut `6 000 000 + 600i` Pa. Le paramètre `s` suit `[-4, -3, -2, -1, 0, 1, 2, 3, 4, 5, 4, 3, 2, 1, 0, -1]`. On soustrait respectivement `0`, `9 + 2s`, `24 − 3s`, `32 + s` et `40 + 2s`, en unités de 10⁸ Pa², au carré de la pression en A. Pour chaque conduite orientée de `u` vers `v`, l’inversion directe donne `q = signe(p_u² − p_v²) √(|p_u² − p_v²| / K)`. La somme des débits sortants moins les débits entrants donne l’injection externe de chaque nœud. Cette construction impose les pressions et déduit les observations par des opérations locales, indépendamment de la résolution hydraulique de l’estimateur.

Les conduites partagées AB, AC et AD sont traversées sur toute la série. Les débits de BC et CD changent de signe et passent exactement par zéro. Les injections en A varient au cours du rejeu. Les injections signées de B, C, D et E ainsi que les pressions de A, B et C constituent les seules mesures. Le banc exact vérifie aussi l’inversion de toutes les orientations et de l’ordre de déclaration. Fermer BC conserve deux cycles. La vérité de pression y est conservée et les injections sont recalculées en retirant BC du bilan. Fermer DE isole E et doit faire refuser la construction.

## Mesures et seuils fixés

Les écarts-types déclarés valent 30 Pa par pression et 0,005 kg/s par injection. Dans le rejeu perturbé, les pressions reçoivent un bruit déterministe de ±12 Pa, selon `(7i + 11j) modulo 25 − 12` avec `j = 0, 1, 2` pour A, B, C. Un biais supplémentaire de +900 Pa affecte C dès l’instant 8. La pression B a une qualité mauvaise à l’instant 3 et les trois pressions manquent aux instants 5 à 7. L’injection E manque à l’instant 13 et celle de B a une qualité mauvaise à l’instant 14. Les injections exploitables sont exactes.

L’instantané est comparé à la fenêtre causale de 20 min avec un âge maximal d’ancrage de 10 min. L’incertitude de processus pour un ancrage historique vaut 20 Pa/min. Une demi-largeur dépassant 1 000 Pa déclenche le diagnostic d’intervalle large. Les seuils de la recette sont les suivants.

| Contrôle | Critère |
| --- | --- |
| Banc exact, tous nœuds et variantes connexes | Écart de pression < 10⁻⁵ Pa |
| Tous les états publiés, débits et injection d’équilibrage | Écart < 10⁻⁸ kg/s |
| Tous les états publiés, bilans et pertes recalculés d’après les sorties | Résidu nodal < 10⁻¹⁰ kg/s et résidu de conduite < 0,1 Pa² |
| Erreur maximale sur D et E, instantané et fenêtre | < 250 Pa et < 350 Pa, respectivement |
| Couverture descriptive des pressions cachées par les intervalles nominaux | ≥ 90 % pour chaque méthode |
| Erreur absolue moyenne commune sur D et E | Chacune des deux méthodes doit battre le maintien du dernier résultat instantané disponible, sur 20 valeurs communes |
| Refus de l’instantané | Instants 5, 6, 7, 13 et 14 |
| Refus de la fenêtre | Instants 7, 13 et 14 |
| Reprise de pression par la fenêtre | Instants 5 et 6, avec âge de 5 et 10 min et signalement d’un ancrage historique. Ancrage périmé à l’instant 7. |
| Discordance et intervalle large dans l’instantané | Absence à l’instant 4 et signalement à l’instant 8 |

Le contrôle de couverture décrit uniquement ce banc synthétique. Le test ne mesure pas un budget de cycle industriel.

Depuis la racine du dépôt, exécuter le test dans le conteneur de développement.

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-study --test multiloop_estimation -- --nocapture
```

## Résultats du 20 décembre 2026

Le [test Rust](../../back/crates/gazflow-study/tests/multiloop_estimation.rs)
retrouve les débits signés et les pressions sur les variantes connexes
du banc exact. La séparation de E est refusée. Le [modèle et son critère
de fermeture](../science/model/estimation-d02-mesh.md) expliquent pourquoi
les trois boucles doivent être contrôlées simultanément.

| Méthode sur la série perturbée | Pressions D et E publiées sur 32 | Erreur absolue moyenne sur les 20 valeurs communes (Pa) | Maximum sur les pressions publiées (Pa) | Instants refusés |
|---|---:|---:|---:|---|
| Maintien du dernier instantané antérieur | Hors notation de disponibilité | 885,158 | Hors notation | Hors notation |
| Instantané robuste | 22 | 15,790 | 28,929 au plus | 5, 6, 7, 13, 14 |
| Fenêtre causale | 26 | 15,249 | 28,929 au plus | 7, 13, 14 |

Toutes les pressions publiées se trouvent dans leur intervalle nominal.
La fenêtre récupère quatre pressions supplémentaires, sur deux instants.
Le biais de C est signalé, tout comme l’intervalle large. Les injections
utilisables sont exactes et connues. Le modèle de vérité partage la loi de
perte de l’estimateur. Ce résultat valide l’inversion sur ces topologies
et ne mesure pas l’adéquation de cette loi à une installation réelle.
