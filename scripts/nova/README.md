# Études NoVa

Le noyau v2 utilise IPOPT pour proposer des commandes, puis rejoue ces commandes dans le simulateur. La documentation précise les bornes, les marges, les états discrets et les critères de certification. [Vérification d’une nomination](../../docs/science/model/08-nova.md)

Les comparaisons indépendantes utilisent GasModels.jl avec la loi de conduite déclarée dans chaque cas. Pour les nominations complètes de GasLib-40 et GasLib-135, le script réintroduit le débit nominé de chaque source et laisse les pressions dans leurs intervalles. [Comparaison des nominations](../../back/oracles/gasmodels/full_nomination.jl)

Les fichiers `results/mild_618_ipopt_FEASIBLE.log` et `results/mild_618_feasible_pressures.json` sont des archives du modèle Pyomo historique. Ce modèle employait la résistance antérieure à 0.2.0, une densité effective constante et des hypothèses différentes sur les équipements. [Modèle et image de calcul dans la révision 45037d4](https://github.com/Improba/gazflow/tree/45037d4/scripts/nova)

## Vérifier NoVa dans Docker

L’image backend installe Ipopt et active la fonctionnalité Cargo `nlp-ipopt` pour le serveur. Après un changement de Dockerfile, reconstruire l’image.

```bash
docker compose build back
docker compose run --rm --no-deps back cargo test --locked \
  -p gazflow-server --test api_v2 --features nlp-ipopt
```

Le résultat distingue les points faisables après rejeu, les preuves d’infaisabilité et les recherches sans point vérifié. [Contrat de réponse](../../docs/architecture/api-v2.md)
