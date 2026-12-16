# D01 · Archives de mesures et horloge de rejeu

Le module Rust `gazflow_study::measurement_replay` lit une archive locale `gazflow-measurements/v1`. Le [schéma JSON](../contracts/measurement-replay-v1.schema.json) décrit la structure du fichier et le lecteur Rust contrôle les relations entre enregistrements. Le format est indépendant des dossiers d’étude du solveur. Chaque série possède un emplacement, une unité et une provenance déclarée comme mesure publique, simulation publique ou signal synthétique. Un libellé de provenance identifie la source de l’archive. Le lecteur travaille exclusivement sur les données qui lui sont remises.

Le [rejeu public H₂-SimNet](../science/validation/series/h2-simnet/README.md) utilise le même contrat avec seize voies dans la simulation source et deux voies masquées à l’évaluation.

## Observation et disponibilité

La date de mesure et la date de réception sont des millisecondes UTC entières. La première appartient à la fenêtre d’observation, fermée au début et ouverte à la fin. La seconde suit ou égale la première et peut dépasser la fenêtre d’observation jusqu’à la fin du rejeu. Une mesure agrégée peut déclarer le début de son support, auquel cas sa date de mesure représente la fin du support. Une série peut ainsi conserver une donnée journalière telle qu’elle était disponible à la date de décision.

L’unité déclarée s’applique à la valeur et à son écart-type. Le lecteur ramène les pressions aux Pa absolus, les débits massiques aux kg/s, la température aux kelvins, l’énergie aux joules et la puissance aux watts. L’écart-type suit uniquement le facteur d’échelle. Une mesure de pression exige une base absolue renseignée. Les lectures avec une qualité `bad` ou `missing` restent traçables. Un point `suspect` reste observable avec son indicateur de qualité, ce qui laisse au consommateur le choix de son traitement.

Un horodatage civil facultatif conserve l’heure locale et son décalage explicite en minutes. Si l’archive déclare une table de transitions, le décalage doit correspondre à cette table à l’instant UTC. Les deux occurrences de l’heure répétée du 26 octobre 2025 en Europe/Paris restent des mesures distinctes. Les représentations de l’heure sautée au printemps sont refusées lorsqu’elles contredisent la transition déclarée. Cette table provient de l’entrée de recette. Le moteur de rejeu n’utilise aucun fuseau système.

## Journal, trous et reprise

Le rejeu ordonne les arrivées par instant de réception, puis par identifiant de paquet. Une clé logique de mesure réunit série et date de mesure. Chaque révision supérieure remplace la lecture visible à son instant de réception et conserve dans le journal l’identifiant et la révision précédents. Un paquet répété est journalisé comme doublon, y compris si une correction l’a depuis remplacé. Une révision antérieure reçue hors ordre reste visible dans le journal. Des données contradictoires sous le même identifiant ou pour la même révision logique rendent l’archive invalide.

Une série périodique peut déclarer un premier créneau prévu, un pas physique et un délai de livraison. Les trous regroupent les créneaux échus sans observation bonne ou suspecte. Les données irrégulières restent consultables, tandis que les trous s’évaluent sur les seuls créneaux déclarés. Le journal conserve la réception effective et permet de refaire le diagnostic avec l’information disponible à une date passée.

L’appelant avance l’horloge explicitement ou fournit une durée écoulée. La vitesse est rationnelle et conserve son reste fractionnaire entre deux impulsions. La pause arrête l’avancement par impulsion. Un point de reprise conserve l’empreinte de l’archive sérialisée et les paramètres de l’horloge. La restauration rejoue le préfixe jusqu’au même instant après contrôle d’empreinte.

## Témoin analytique et commandes

Le générateur indépendant prescrit un débit et une pression amont périodiques sur 24 h physiques. Une conduite horizontale isotherme de référence leur associe une pression au milieu et à l’aval selon la loi prescrite `p(x)² = p_amont² − K q² x/L`. La pression aval demeure dans la vérité cachée. Une seconde configuration masque toutes les mesures de pression et laisse le débit observable pour une future recette d’observabilité. L’option de livraison perturbée ajoute un retard, un doublon, un trou, une mesure manquante et une correction. Le bruit uniforme centré a l’écart-type choisi et une graine fixe. Un biais daté s’applique à la mesure médiane. Les pressions de ce témoin sont synthétiques.

Dans un conteneur backend avec la racine du dépôt montée dans `/app`, utiliser les commandes ci-dessous depuis `/app/back`.

```bash
cargo test --locked -p gazflow-study measurement_replay
cargo run --locked -p gazflow-study --example replay_d01 -- /app/replay-d01-proof
```

La commande de preuve crée un dossier neuf contenant `observations.json`, `truth.json`, `arrivals.json` et `checkpoint.json`. Le rejeu utilise seulement `observations.json` et vérifie que le journal après reprise correspond exactement au journal continu. Le témoin exporté traversant le changement d’heure porte les deux occurrences de 02 h avec leurs décalages respectifs. Les tests contrôlent aussi les heures invalides, les contradictions de révision, le refus d’une reprise sur une archive modifiée, la conversion des unités, le traitement des trous et l’identité à 24 h sur le débit sans bruit.

La recette de référence produit 49 états de vérité et 148 arrivées journalisées. Parmi ces arrivées, 146 installent une nouvelle lecture, une corrige une lecture antérieure et une répète un paquet déjà reçu. Deux générations de la recette donnent les mêmes quatre fichiers octet pour octet.
