# Recette E02 · Temps de passage et bifurcations

[Comparaison aux deux passages instrumentés de Delft](../science/validation/racleur-e02/README.md)

[Hypothèses et équations](../science/model/pig-tracking-e02.md) · [Tests](../../back/crates/gazflow-study/tests/pig_tracking.rs) · [Pilote](../../back/crates/gazflow-study/examples/track_pig_e02.rs)

## Rejeu du cas de repli R17

Le [témoin versionné](../science/validation/pig-tracking-e02/cases.json) reprend les deux réseaux et les consignes synthétiques des tests E02. Les sept essais couvrent la ligne de 12 km, le té sans observation, trois observations inutilisables, le passage avec une observation concordante et le retour dans la conduite d’arrivée après une pause au té. Le témoin se rejoue sans données GasLib et sans accès réseau.

Dans le conteneur backend sous le [plafond partagé](../plans/plan-implementation-simone.md#calcul-multicœur-et-vectorisation), depuis `/app/back`, lancer la commande suivante et conserver sa sortie standard dans `report.json`.

```sh
cargo run --quiet --locked -p gazflow-study --example track_pig_e02 -- \
  --r17 /app/docs/science/validation/pig-tracking-e02/cases.json
```

Depuis la racine du projet, relire ce rapport avec Python 3.10 ou plus récent. La première commande exerce les contre-tests du lecteur. La seconde compare les traces exportées aux positions et aux dates calculées à la main. Elle vérifie aussi l’empreinte des entrées, la couverture des essais, le verdict, les candidats et les indices des observations utilisées.

```sh
b=docs/science/validation/pig-tracking-e02
python3 -B -m unittest discover -s "$b" -p 'test_*.py'
python3 -B "$b/check.py" report.json > check.json
```

Le code 0 exige que tous les contrôles passent, y compris les quatre arrêts sur ambiguïté à 2 000 s. Le code 1 signale un écart, et le code 2 un rapport illisible ou dépourvu de liste d’essais. Les écarts de temps, d’abscisse et de distance cumulée sont restitués par cas. Conserver `report.json`, `check.json`, les codes de retour et la révision utilisée.

## Tests Rust et exemple GasLib-11

Dans le conteneur backend sous le [plafond partagé](../plans/plan-implementation-simone.md#calcul-multicœur-et-vectorisation), depuis `/app/back`, exécuter les tests déterministes et l’exemple avec le corpus [GasLib-11](https://gaslib.zib.de/data.html) monté en lecture seule sous `dat/`.

```sh
cargo test --locked -p gazflow-study --test pig_tracking
cargo run --locked -p gazflow-study --example track_pig_e02
```

Sans argument, l’exemple écrit les deux plans et leurs résultats JSON. Il vérifie les identifiants candidats, l’instant de bifurcation, la réception et la distance totale. Les fichiers `.net` et `.cs` sont obligatoires. Leurs empreintes SHA-256 sont rapportées dans la sortie. Les empreintes de la topologie et du catalogue utilisés pour préparer l’essai sont respectivement `80b97b511e67446d0c4c5a349177702bd1ad17986864b31434f8e2816752b2b4` et `9e016cee3b5491e80285458d870001cfc7215404dbc6615f0b06c1da49274964`.

Un fichier de plan peut aussi être passé avec `cargo run --locked -p gazflow-study --example track_pig_e02 -- /chemin/plan.json`. Le plan suivant ajoute une pause au nœud N02. L’observation synthétique est datée du départ après la pause.

```json
{
  "launch_node": "N01",
  "first_pipe": "pipe02_N01_N02",
  "receiver_node": "exit01",
  "speeds": [
    {"until_s": 27500, "speed_m_s": 2},
    {"until_s": 27600, "speed_m_s": 0},
    {"until_s": 60000, "speed_m_s": 2}
  ],
  "observations": [
    {"time_s": 27600, "node": "N02", "incoming_pipe": "pipe02_N01_N02", "outgoing_pipe": "pipe04_N02_exit01"}
  ]
}
```

## Valeurs de référence fixées indépendamment du calcul

Les dates et positions entières des cas ci-dessous sont représentables exactement. Les tests exigent l’égalité exacte et conservent les refus attendus. GasLib fournit ici la topologie et les longueurs. Toutes les vitesses, décisions, dates de lancement et réceptions sont construites pour la recette.

| Cas | Référence |
|---|---|
| R17, 4 km puis 8 km orientés à l’envers, vitesse de 2 m/s | À 2 000 s, premier nœud. À 3 400 s, distance 6 800 m et abscisse locale 5 200 m. Réception à 6 000 s après 12 000 m. |
| Pause et deux inversions | Avancer de 5 km en 2 500 s, attendre 100 s, revenir de 2 km en 2 000 s et avancer de 9 km en 4 500 s. Réception à 9 100 s après 16 km cumulés. |
| Retour au niveau d’un té | Après 4 km, attendre 100 s puis revenir de 50 m sur la conduite d’arrivée. À 2 125 s, abscisse 3 950 m. Aucune branche à deviner. |
| Choix inconnu ou décalé | Arrêt à 2 000 s au té. Deux choix dans le même ordre après permutation du réseau. Les observations à 1 999 et 2 001 s et celle de sens opposé sont inutilisables. |
| Retour par la bifurcation | Une première observation à 2 000 s ne détermine pas le retour à 3 000 s. Le second témoin permet de poursuivre à 4 000 s jusqu’à l’abscisse 2 000 m. |
| Domaine du graphe | Arrêt avant vanne, en impasse, ou à 6 500 s avant une deuxième boucle. Refus des références impossibles, dates ou vitesses invalides, observations contradictoires, réseau incohérent et perte de résolution temporelle. |
| GasLib-11, sans observation | N01 vers N02 sur 55 km à 2 m/s. À 27 500 s, ambiguïté entre `pipe04_N02_exit01` et `pipe05_N02_N04`. |
| GasLib-11, passage vers exit01 | Deux conduites de 55 km, réception à 55 000 s sans pause. Avec le plan ci-dessus, réception à 55 100 s. |

## Comparaison aux publications expérimentales

[Lima et al., Sensors 2017, section 6](https://www.mdpi.com/1424-8220/17/9/2119) comparent sur la même boucle un intervalle entre capteurs de pression de 5,90 m en 13,6 s et un odomètre indiquant 5,70 m en 12,53 s. Le test prescrit la moyenne odométrique arrondie publiée de 0,45 m/s sur les 5,90 m. Il attend 13,111111… s, soit un écart signé de −22/45 s avec la détection par pression, vérifié à 10⁻¹² s près pour le calcul numérique. Les deux longueurs diffèrent et la vitesse vient du même essai. Cet écart illustre la sensibilité à la convention de mesure. Il ne mesure pas l’erreur d’une prédiction indépendante.

[Velocity Prediction of a Pipeline Inspection Gauge, Sensors 2022, sections 3.3 et 4.1](https://www.mdpi.com/1424-8220/22/23/9162) décrit deux séries de 310 et 373 échantillons, avec horodatage et impulsions d’odomètre. La figure 35 donne un extrait du format CSV. Aucune paire complète de fichiers vitesse prescrite et passages indépendants n’a été identifiée dans les ressources consultées.

[L’étude acoustique et magnétique publiée dans Nafta-Gaz en 2026](https://doi.org/10.18668/ng.2026.03.04) décrit un parcours de 107,5 km en 16 h 24 et des mesures ponctuelles en gaz naturel. La vitesse locale est déduite des dates de détection. La description du montage indique un écartement de 1 m et l’analyse de la figure 7 utilise 0,8 m. Le temps total ne fournit pas une consigne de vitesse indépendante. Aucun ajustement de vitesse sur la durée à prédire n’est retenu.

**Domaine de preuve.** Les contrôles portent sur l’intégration d’une vitesse donnée et l’arrêt en cas d’ambiguïté. L’exactitude d’une localisation en exploitation et les temps réels de parcours restent à établir.
