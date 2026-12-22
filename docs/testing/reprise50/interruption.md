# R15 · Que reste-t-il quand le transfert s’arrête ?

Le secours doit s’abstenir tant que la marque de fin manque. La présence
d’un fragment complet dans le répertoire de transfert ne suffit pas.

Le [test](../../../scripts/reprise50/interruption.py) repart à chaque essai
du scénario de [reprise locale](README.md). Il sauvegarde 24 actions et un
acquittement en attente, termine les 62 actions sur le primaire puis lance
l’exportateur dans un processus enfant. Une interruption par `os._exit(73)`
évite le nettoyage normal de Python et de SQLite. Un point d’arrêt instrumente
l’itérateur d’insertion et trois autres suivent des synchronisations réelles.

| Arrêt de l’exportateur | Marque visible | Première relève sans primaire | Intervention pour récupérer les 62 actions |
|---|---|---|---|
| 19 des 38 lignes insérées dans la transaction | Non | Refus | Rétablir le primaire et réexporter |
| Fragment publié et répertoire synchronisé | Non | Refus | Rétablir le primaire et réexporter |
| Marque temporaire synchronisée avant renommage | Non | Refus | Rétablir le primaire et réexporter |
| Répertoire de la marque finale synchronisé | Oui | Succès | Aucune |

Le test rend le chemin du primaire indisponible par renommage. Dans les
trois refus, il vérifie que le fichier absent est bien `fin.json` et que la
cible n’existe pas. Après publication de la marque, le contrôle compare
à chaque primaire sa propre tête, ses cycles, ses acquittements et les
**30 reçus** dans l’ordre. Le moteur annonce 62 actions restaurées.

Après l’arrêt brutal, il reste un ou deux sous-répertoires temporaires
dans les espaces de transfert et de contrôle. Ils sont ignorés lors de la
nouvelle tentative. Ils peuvent consommer de l’espace et contenir des
données sensibles. Le banc les confine au répertoire temporaire de l’essai.

## Reproduire

Dans le conteneur backend, depuis `back/`, avec le même exemple que pour
la [recette complète](README.md#refaire-lessai) et sans Python optimisé.

```sh
set -eu
d=$(mktemp -d)
cargo build --locked -p gazflow-server --bin gazflow-back
cargo build --locked -p gazflow-study --example surveillance42
target/debug/examples/surveillance42 backup > "$d/backup.json"
python3 -B ../scripts/reprise50/interruption.py ../scripts target/debug/gazflow-back "$d/backup.json"
```

Le test porte sur l’arrêt d’un processus, sur un seul système de fichiers
et avec les entrées complètes disponibles. Un renommage ne simule ni une
partition réseau ni une perte électrique. Si le primaire disparaît
définitivement avant la marque, cette procédure ne restaure pas les
38 actions supplémentaires. La conservation multisite reste à démontrer.
