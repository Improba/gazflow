# Nominations complètes au 4 décembre 2026

Le fichier `.scn` fixe les débits de toutes les frontières. Les essais suivants conservent le débit demandé à la source qui sert de frontière de pression lors du rejeu. Les recettes JSON précisent la pression initiale de recherche, les propriétés du gaz, les commandes initiales, la graine et les budgets. Le résultat intégral contient les bornes, les marges, le meilleur candidat disponible, les réglages et l’empreinte des données. [Sens des verdicts](../../model/08-nova.md)

| Cas | Verdict v2 et niveau de preuve |
|---|---|
| GasLib-11, jour | `Feasible` avec `entry01` et avec `entry02`, au 5ᵉ des 9 configurations service, by-pass forcé et arrêt. Le point retenu met les deux stations en by-pass forcé. Service/service échoue (somme de 0,59 : les deux machines à vitesse minimale sont en pompage à ce débit). Les configurations avec une station arrêtée ne s'assemblent pas dans le NLP (écart ouvert). |
| GasLib-11, pointe | `Feasible` avec `entry01`, première configuration (les deux stations en service, machines dans leur enveloppe). Le by-pass forcé des deux stations échoue (somme de 0,22). Avec `entry02` comme ancre, l'exemple s'arrête sur une panique d'indexation du NLP (écart ouvert). |
| GasLib-40, nomination fournie | `Feasible`. Rejeu hydraulique avec consignes calculées, 32 frontières et 502 marges. Écart maximal de débit nominé de 1,42 × 10⁻¹⁴ kg/s. GasModels.jl fournit indépendamment un point dans les mêmes limites avec un défaut de bilan maximal de 2,84 × 10⁻¹⁴ kg/s. |
| GasLib-135, nomination fournie | `NotFound`. Deux départs, meilleure somme de 0,103394, qui porte sur les bornes de débit nominées (`source_3` minimal, `sink_95`, `sink_42`, `sink_76` et `sink_82` maximaux) : IPOPT converge (statut 0) vers un point localement infaisable avec toutes les stations en by-pass. Sur les mêmes commandes de station, GasModels.jl/IPOPT termine en `LOCALLY_INFEASIBLE`. Ces deux recherches locales laissent ouverte la faisabilité globale. |
| GasLib-582, `mild_618` | `NotFound`. Avec la première topologie, l’assemblage détecte une station active dont les deux ports sont à la même pression dans le réseau contracté. La seconde recette atteint effectivement la phase 1. Deux départs de 160 itérations s'arrêtent au maximum d'itérations (IPOPT, statut -1) sur un candidat à 582 pressions et une somme de l'ordre de 118 à 125 (les pressions maximales aux puits dominent). Avec 2 000 itérations, IPOPT converge (statut 0) vers un point localement infaisable, somme 2,41 : pression minimale nominée de `sink_122`, pression minimale de `innode_3`, débit maximal de `controlValve_9`, débits maximaux de `source_26` et `source_27`, vitesse minimale de la station 5. Essayer la station 5 en by-pass forcé ou arrêtée donne 2,14 et 2,13 : le blocage ne tient pas à ce mode. Le calcul signale aussi une évaluation hors domaine de la puissance d’entraînement. Aucun des deux essais ne fournit de point certifié. |

Les deux scénarios de démonstration sont les fichiers XML du front, sous `front/src/fixtures/gaslib11/`. Le jour reprend les débits de GasLib-11 (300 000 m³/h au total). La pointe porte les débits à 589 000 m³/h entrés (107, 102 et 380 milliers de m³/h) pour 587 000 sortis : l’écart couvre le gaz combustible des stations, car les débits fixés ne laissent pas d’autre marge. Elle exige au moins 46 barg à `exit01`. Au-delà de 47 barg, `entry02` dépasse les 70 bar admis. À 45 barg, une machine de CS02 tombe sous sa vitesse minimale. Les stations n’ont pas de by-pass interne déclaré. Chaque station est essayée en service (commande de la fiche), en by-pass forcé puis arrêtée. La première configuration vérifiée termine la recherche. Le rapport (`attempts`) garde chaque configuration examinée et la raison de son rejet. Les nombres des essais rejetés sont des diagnostics de recherche, sensibles à la configuration et au départ.

Les études à 40 et 135 nœuds utilisent le gaz parfait et le frottement de Nikuradse avec les paramètres de l’oracle WP de L5c. Chaque station est en by-pass dans les deux modèles. Le comparateur Julia lit les cas indépendants, remet les débits originaux à toutes les entrées, libère les pressions dans leurs bornes et vérifie le bilan et les limites sur son point. La pression absolue peut différer lorsque plusieurs positions dans l’intervalle sont admissibles. [Résultats de l’oracle](gasmodels-results.json) · [Adaptateur Julia](../../../../back/oracles/gasmodels/full_nomination.jl)

L’étude à 582 nœuds emploie Gaz H à 288,15 K et la référence atmosphérique de 101 325 Pa. La densité normale de repli de 0,82 kg/m³ est celle de la source 14. Les valeurs locales déclarées à l’import restent prioritaires. La recherche utilise une table GERG en pression et température et le vérificateur utilise GERG direct. Les deux configurations reprennent les commandes déclarées dans l’étude de station L5c. [Étude hydraulique à commandes fixées](../diagnostics/compressor-bypass-582/)

## Reproduction

Depuis la racine du dépôt, ces commandes compilent et exécutent les recherches avec le corpus épinglé. Le contrôle `--full` inclut la seconde configuration du réseau à 582 nœuds.

```bash
./scripts/fetch-import-corpus.sh
docker compose run --rm --no-deps -T back cargo build --locked -p gazflow-io --features nlp-ipopt --example nominated_study
docker compose run --rm --no-deps -T back python3 /app/scripts/validate-nominations.py --full
docker compose run --rm --no-deps -T back target/debug/examples/nominated_study /app/docs/science/validation/nominations/gaslib11-jour.json --anchor entry02
```

L’oracle utilise le projet Julia épinglé par LV. La sortie JSON résume les bilans et les bornes au point rendu. Un échec de résolution local conserve son statut.

```bash
docker build -t gazflow-lv-gasmodels:0.13.4 -f back/oracles/gasmodels/Dockerfile back/oracles
docker run --rm --network none -v "$PWD/back/oracles/gasmodels:/src:ro" -v "$PWD/docs/science/validation/stations:/cases:ro" --entrypoint julia gazflow-lv-gasmodels:0.13.4 --startup-file=no --project=/oracle /src/full_nomination.jl /cases/v4_gasmodels_gaslib40/case.json /cases/v4_gasmodels_gaslib135/case.json
```
