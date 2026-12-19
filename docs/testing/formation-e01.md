# E01 · Formation sur scénario isolé

L’exercice R16 utilise la sortie `exit01` du réseau public GasLib-11. L’instructeur conduit le scénario et le stagiaire surveille la pression, acquitte une alerte visible et peut régler la limite de soutirage simulée. La pression suit une chronique synthétique prescrite. L’empreinte GasLib identifie la topologie de référence de l’exercice.

## Conduire la séance à deux sur un poste

Utiliser Python 3 et le pont Rust de [rejeu D01](replay-d01.md), déjà compilé, avec le fichier GasLib local. La commande démarre la console et le lecteur d’archives, sans serveur ni accès réseau. Donner un chemin d’archive neuf.

```bash
e01_archive=$(mktemp -d)/seance.json
python3 -B scripts/formation-e01/formation.py guider \
  --network "$E01_GASLIB_NETWORK" --replay-bin "$E01_REPLAY_BINARY" \
  --archive "$e01_archive"
```

1. Sélectionner **Instructeur (I01)** ou **Stagiaire (S01)**. Le poste affiche le rôle qui agit, le temps virtuel, la pression reçue, l’alerte, l’acquittement et la limite simulée.
2. L’instructeur avance l’horloge par impulsions en secondes, avec un point ou une virgule et jusqu’à trois décimales. Une seconde d’impulsion représente 2,5 s virtuelles. Il peut mettre en pause et reprendre. Pendant la pause, les impulsions laissent l’horloge fixe et les décisions du stagiaire sont refusées.
3. Pour passer le poste, choisir **0**, puis sélectionner le rôle de la personne qui prend la main. Le stagiaire peut acquitter l’alerte visible puis saisir une limite simulée en kg/s entiers. Le menu le laisse choisir sa réponse.
4. À la fin de la fenêtre, l’instructeur clôture la séance active. Le débriefing affiche les décisions effectivement prises et leurs points, le total et le nombre d’actions acceptées et refusées. L’archive est alors écrite. **q** quitte la séance sans archive.

Une saisie qui ne correspond pas au menu ou au type demandé est redemandée. Une action comprise mais refusée par le scénario est journalisée avec son motif. Une fin de saisie avant clôture quitte en erreur sans archive. L’interface montre la mesure connue à l’instant courant et garde la chronique future et le barème hors de l’écran. Les identités sont déclarées pour l’exercice et le passage du poste repose sur les deux participants présents.

L’archive conserve le scénario, les identités, les dates virtuelles, les refus et les états. Elle contient aussi la chronique complète et les critères pour permettre le rejeu indépendant. L’instructeur conserve les archives et exemples de correction à part pendant la séance.

## Rejouer et vérifier l’archive

```bash
python3 -B scripts/formation-e01/formation.py rejouer \
  --network "$E01_GASLIB_NETWORK" --replay-bin "$E01_REPLAY_BINARY" \
  --archive "$e01_archive"
```

Le rejeu reconstruit toute la séance et exige une égalité octet pour octet. Le mode `jouer --actions` reste disponible pour fournir des commandes JSON ligne par ligne dans une recette automatisée. Les modes `guider` et `jouer` utilisent le même moteur de séance, la même horloge rationnelle et la même archive v1.

Pour lire le journal après la séance, ajouter `--lisible` à la commande `rejouer`. Après vérification, la console affiche l’heure UTC de départ, chaque action dans l’ordre et son état résultant. L’acquittement, la limite simulée, la pression, les refus et les points sont lisibles sur le poste. La commande sans option restitue le débriefing JSON pour les recettes automatisées.

## Recette R16 pour l’instructeur

Dans un conteneur backend sans réseau, sans port publié et avec le dépôt et le corpus GasLib montés en lecture seule, construire le pont du [rejeu D07](connecteurs-d07.md) depuis `/app/back`. Utiliser une cible Cargo et un répertoire temporaire inscriptibles, sous le budget CPU partagé du poste.

```bash
cargo build --offline --locked --jobs 2 -p gazflow-study --example replay_d07
export E01_REPLAY_BINARY="${CARGO_TARGET_DIR:-/app/back/target}/debug/examples/replay_d07"
export E01_GASLIB_NETWORK=/app/back/dat/GasLib-11.net
cd /app
python3 -B -m unittest discover -s scripts/formation-e01 -v
```

Les tests intégrés comparent le parcours guidé au fichier témoin, rejouent les archives et refusent un score modifié. Ils vérifient les dates, les pauses, les refus et les mesures disponibles. Sans les variables de la recette, les tests unitaires couvrent la console et le moteur avec des doubles D01.

<details>
<summary>Séquence de contrôle reproductible et résultat attendu</summary>

Le témoin fait tenter un acquittement prématuré, vérifie la pause et la reprise, puis acquitte à 40 s, règle la limite à 50 s et clôture à 90 s. Le score attendu est de 2 sur 2. Le fichier `scripts/formation-e01/attendus.json` fixe les états de référence.

```bash
e01_dir=$(mktemp -d)
printf '%s\n' \
  1 1 12 0 2 1 \
  0 1 1 2 2 1 12 3 1 2 \
  0 2 1 0 1 1 4 \
  0 2 2 18 0 1 1 4 1 12 4 |
python3 -B scripts/formation-e01/formation.py guider \
  --network "$E01_GASLIB_NETWORK" --replay-bin "$E01_REPLAY_BINARY" \
  --archive "$e01_dir/guide.json"
python3 -B scripts/formation-e01/formation.py jouer \
  --network "$E01_GASLIB_NETWORK" --replay-bin "$E01_REPLAY_BINARY" \
  --actions scripts/formation-e01/actions-reference.jsonl --archive "$e01_dir/temoin.json"
cmp "$e01_dir/guide.json" "$e01_dir/temoin.json"
python3 -B scripts/formation-e01/formation.py rejouer \
  --network "$E01_GASLIB_NETWORK" --replay-bin "$E01_REPLAY_BINARY" \
  --archive "$e01_dir/guide.json" --lisible
```

</details>

La limite de soutirage évolue dans l’état pédagogique. La séance évalue ce scénario simulé et son rejeu. L’évaluation d’une compétence d’exploitation et le pilotage d’installations restent hors périmètre.

La pause conserve l’état de la séance en cours. Après fermeture du programme, le rejeu repart de l’état initial avec les actions de l’archive clôturée. Il requiert le pont local et le fichier de topologie dont l’empreinte est déclarée. La vérification établit la reproductibilité du contenu et les rôles restent déclaratifs sur le poste partagé.
