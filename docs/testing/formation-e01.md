# E01 · Formation sur scénario isolé

L’exercice R16 utilise la sortie `exit01` du réseau public GasLib-11. Il commence à 48,5 bar absolus avec une limite de soutirage simulée de 22 kg/s. La pression synthétique passe à 46,5 bar à 30 s. La mesure arrive à 35 s et déclenche une alerte sous 47 bar absolus. La révision reçue à 55 s porte la mesure à 47,2 bar et clôt l’alerte visible. Elle laisse les décisions passées et leur mesure d’origine dans le journal. Le scénario fige le réseau par son empreinte et embarque son archive [D01](replay-d01.md), ses participants et ses critères.

## Conduire la séance

L’instructeur `I01` pilote l’horloge et la clôture. Il envoie `avance` avec une `duree_ms` entière positive, `pause`, `reprendre` ou `terminer`. L’horloge avance de cinq millisecondes virtuelles pour deux millisecondes fournies, avec conservation du reste entre impulsions. Pendant une pause, une impulsion laisse l’horloge et son reste au même état. L’instructeur peut clôturer la séance active à la fin de la fenêtre de 90 s.

Le stagiaire `S01` peut `acquitter` une alerte visible, puis `limiter` le soutirage simulé avec le champ entier `limite_kg_s`. Les identifiants sont attribués aux participants sur le poste de formation et les droits sont vérifiés pour chaque commande. Le banc partage une console et utilise des identités déclarées dans le scénario. Les refus figurent avec leur motif et l’état inchangé dans le journal. Le pont D01 normalise les valeurs en pascals absolus et restitue uniquement la mesure disponible à l’instant de décision.

Exemple de commande saisie sur une ligne dans la console `formation.py jouer` sans option `--actions`.

```json
{"acteur":"I01","action":"avance","duree_ms":14000}
```

Le journal archive l’ordre, les identités, les dates virtuelles, les refus et les états. Le débriefing attribue un point si le stagiaire acquitte l’alerte entre 35 et 43 s inclus, et un point s’il règle 18 kg/s entre 45 et 54 s inclus. Le témoin fixe un premier acquittement prématuré, une pause, un acquittement à 40 s, une limitation à 50 s et une clôture à 90 s. Le score attendu dans `scripts/formation-e01/attendus.json` est de 2 sur 2. Les points reflètent les critères de cet exercice logiciel.

## Recette R16

Dans un conteneur backend sans réseau, sans port publié et avec le dépôt et le corpus GasLib montés en lecture seule, construire le pont du [rejeu D07](connecteurs-d07.md) depuis `/app/back`. La recette ne démarre aucun serveur. Utiliser une cible Cargo et un répertoire temporaire inscriptibles dans le conteneur, sous le budget CPU partagé du poste.

```bash
cargo build --offline --locked --jobs 2 -p gazflow-study --example replay_d07
export E01_REPLAY_BINARY="${CARGO_TARGET_DIR:-/app/back/target}/debug/examples/replay_d07"
export E01_GASLIB_NETWORK=/app/back/dat/GasLib-11.net
cd /app
python3 -B -m unittest discover -s scripts/formation-e01 -v
```

Le test intégré joue deux fois la même séquence et compare les archives octet pour octet. Il contrôle l’ordre, la pause, les mesures effectivement reçues, les dates des deux actions et le score attendu. Il relit une archive courante, refuse une note modifiée et vérifie que le réseau reste identique. Pour conserver et rejouer une archive terminée, utiliser un chemin neuf pour `jouer`.

```bash
e01_archive=$(mktemp -d)/seance.json
python3 -B scripts/formation-e01/formation.py jouer \
  --network "$E01_GASLIB_NETWORK" --replay-bin "$E01_REPLAY_BINARY" \
  --actions scripts/formation-e01/actions-reference.jsonl --archive "$e01_archive"
python3 -B scripts/formation-e01/formation.py rejouer \
  --network "$E01_GASLIB_NETWORK" --replay-bin "$E01_REPLAY_BINARY" --archive "$e01_archive"
```

Sans les variables de la recette, les tests unitaires couvrent la logique de séance et le contrat du pont avec des doubles de test. L’état pédagogique de la limite évolue avec les deux actions, tandis que la pression suit la chronique synthétique prescrite. L’empreinte GasLib identifie la topologie de référence de l’exercice. La séance reste locale et exécute uniquement le lecteur d’archives D01. Elle évalue le déroulement du scénario pédagogique et son rejeu.
