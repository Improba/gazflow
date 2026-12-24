# D02 · Résultats de l’estimateur hydraulique

Le [protocole R12](estimation-d02.md) a été gelé avant implémentation avec l’empreinte SHA-256 `f19625dad3ca9dae853da6274808c924486aac2930a30ac24ed6cdb41f6c5bc2`. Le premier lancement des tests échoue sur l’absence du module. La preuve utilise une [solution analytique indépendante](replay-d01.md) pour le modèle quasi stationnaire d’une seule conduite. La pression aval demeure réservée à l’évaluation.

| Mesure aval | Ajustement instantané robuste | Fenêtre causale |
|---|---:|---:|
| Erreur absolue moyenne sur 4 191 points communs | 38,175 Pa | 35,532 Pa |
| Erreur absolue p95, toutes restitutions | 105,562 Pa | 91,958 Pa |
| Erreur absolue maximale, toutes restitutions | 116,944 Pa | 298,926 Pa |
| Couverture de l’intervalle nominal | 100 % | 100 % |
| Demi-largeur p95 de l’intervalle | 1 926,929 Pa | 2 739,846 Pa |
| États aval publiés sur 4 200 | 4 192 | 4 194 |
| États publiés avec diagnostic | 2 158 | 2 160 |
| Temps médian / p95 par appel, profil `dev` | 20,113 / 24,996 µs | 74,775 / 90,792 µs |

La demi-largeur p95 de la fenêtre a été recalculée par rejeu le 24 décembre 2026, après la correction `n/(n − 2)` du carré moyen des résidus de la fenêtre. Elle valait 2 720,805 Pa, soit +0,70 %. Les erreurs, la couverture, les états publiés et les diagnostics sont identiques. Le maintien du dernier résultat instantané donne 110,427 Pa d’erreur absolue moyenne sur les mêmes points. Il maintient chaque valeur numérique disponible, y compris les valeurs signalées. Les deux estimateurs satisfont les seuils prédéfinis du témoin. La fenêtre restitue deux états signalés dans la lacune de six minutes, dont l’erreur maximale s’approche du plafond de 300 Pa. Elle améliore l’erreur moyenne et élargit l’intervalle sous biais. Aucun des 2 158 instants de biais à débit et pressions simultanément disponibles n’est manqué. Pour les deux dates sans débit, les deux méthodes laissent l’aval indéterminé. La reprise du rejeu à la minute 2 160 conserve exactement les résultats restants et leur journal.

## Reproduction

Construire l’exemple avec `cargo build --offline --locked -p gazflow-study --example estimate_d02` dans l’image locale. Monter `target/debug/examples/estimate_d02` ou son volume dans trois conteneurs hors ligne distincts. Les mesures de temps de la table concernent seulement l’appel Rust d’estimation dans un conteneur de développement. Elles excluent la lecture, le démarrage du conteneur et le rejeu d’une reprise froide.

```sh
estimate_d02 prepare /proof
estimate_d02 estimate /observations.json /run.json
estimate_d02 score /run.json /truth.json
```

La première commande produit deux fichiers. Monter seulement `observations.json` en lecture seule dans le conteneur d’estimation, puis fournir `truth.json` séparément au conteneur de notation. Empreinte SHA-256 des observations `33fa50dc140f83568200aa2bd6b8aeef12eaf009f644f55f8c2fc0fcbad6a408`. Empreinte SHA-256 de la référence aval `4bcbc92d37601e2b47bd8ce4d050e1048b999977ecb765faa6a3309ffc34b983`. Les durées sérialisées de `run.json` varient d’une exécution à l’autre.

Le [modèle](../science/model/12-offline-estimation.md) s’applique à une conduite quasi stationnaire. La précision sur un réseau instrumenté et la reconstruction des commandes restent à établir. La [recette statistique H₂-SimNet](../science/validation/series/h2-simnet-d02/results.md) échoue aux critères sur les deux capteurs masqués.
