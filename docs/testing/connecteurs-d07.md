# D07 · Connecteurs d’exploitation sur banc isolé

La recette F3 relie trois sources locales au contrat [D01](replay-d01.md), puis publie un résultat de décision vers un collecteur simulé. Le banc utilise des séries ouvertes ou synthétiques. Le témoin livré est synthétique. Le pont Rust appelle directement `gazflow_study::measurement_replay` pour contrôler l’archive, convertir les valeurs et incertitudes, appliquer les révisions et calculer les trous.

## Exécuter le témoin

Depuis la racine du dépôt, disposer de l’image locale du projet et de ses caches Cargo. La recette nécessite Python 3.11 ou supérieur avec SQLite 3.37 ou supérieur. Garder la compilation dans le budget CPU partagé du poste. Le serveur et le client utilisent la boucle locale du conteneur.

```bash
docker run --rm --network none --pull never --cpus 2 \
  --mount "type=bind,src=$PWD,dst=/app,readonly" \
  --mount type=volume,src=gazsim_cargo-registry,dst=/usr/local/cargo/registry \
  --mount type=volume,src=gazsim_cargo-git,dst=/usr/local/cargo/git \
  --mount type=volume,src=gazsim_d07-target,dst=/build \
  -e CARGO_TARGET_DIR=/build -e CARGO_BUILD_JOBS=2 \
  -e RAYON_NUM_THREADS=2 -e OMP_NUM_THREADS=1 -e OPENBLAS_NUM_THREADS=1 \
  -w /app/back --entrypoint bash gazsim-back:latest -ec '
    cargo build --offline --locked -p gazflow-study --example replay_d01 --example replay_d07
    cargo build --offline --locked -p gazflow-server --bin gazflow-back
    python3 -B /app/scripts/d07/recette_d07.py \
      --server-bin /build/debug/gazflow-back \
      --replay-bin /build/debug/examples/replay_d07 \
      --replay-d01-bin /build/debug/examples/replay_d01
  '
```

La recette crée des identités et une base jetables, lance le serveur protégé et exécute les tests d’intégration. Elle vérifie aussi le refus après l’arrêt du serveur et sur une instance locale démarrée sans protection. Les répertoires temporaires sont supprimés après la recette. `python3 -B -m unittest discover -s scripts/d07 -v` exécute les tests unitaires des sources et du client d’autorisation en l’absence des variables d’intégration.

## Entrées et correspondances

- `historian` lit un tableau de paquets JSON. `scada-sim` lit un paquet JSON UTF-8 par ligne. `sqlite` lit une table ordinaire `measurements(sequence INTEGER PRIMARY KEY, payload TEXT NOT NULL)`. La séquence SQLite est contiguë à partir de 1. Chaque `payload` contient le même objet JSON. Fournir une copie cohérente et fermée, puis la garder figée pendant toute la lecture. Le connecteur l’ouvre en mode `ro` et immuable. Un fichier WAL, SHM ou journal adjacent, ou un changement observé du fichier pendant la lecture, provoque un refus.
- Un paquet reprend les champs de l’événement D01, remplace `sensor` par `point` et ajoute l’unité source `unit`. Les instants de mesure et de réception restent ceux du paquet. Le point, son unité et les champs attendus sont vérifiés avant le rejeu. Les unités D01 et leurs alias autorisés figurent dans `connecteurs.py`. Par exemple, `bar(a)` désigne `bar_abs` et D01 ramène cette mesure aux pascals absolus. Une pression de base manométrique produit un refus.
- Le fichier de correspondance `gazflow-d07-mapping/v1` contient les métadonnées `archive` D01, ainsi que l’objet `points` indexé par nom source. Chaque point spécifie `input_unit`, un objet `sensor` D01 avec identifiant unique, emplacement et provenance, et `max_age_ms`. Le générateur produit un exemple complet.
- Le [service protégé D06](access-and-restore-d06.md) identifie l’appelant par son jeton et autorise chaque opération. `reader`, `editor`, `validator` et `admin` peuvent lire. `editor` et `admin` peuvent publier un résultat marqué `unapproved`. Un refus, un mode non protégé ou une connexion perdue bloque l’opération avant l’accès aux données. Indiquer l’adresse de boucle locale et le fichier du jeton au client. L’adresse doit désigner le service de confiance du banc. Restreindre par les permissions du système l’accès aux jetons et aux fichiers locaux. Chaque sortie de rejeu et chaque collecteur utilise un dossier neuf. Les fichiers d’entrée sont ouverts en lecture. La publication écrit uniquement `results.json` dans le dossier du collecteur local.

## Examiner les résultats

`observations.json` est directement lisible par D01. `replay.json` contient les mesures normalisées disponibles à la décision et à la fin, les trous, le journal des arrivées et le point de reprise D01. Le même préfixe et le même résultat final sont vérifiés avec le rejeu continu et le rejeu après restauration.

`journal.json` indique l’issue du rejeu, les empreintes des deux sorties, les unités, la qualité de chaque paquet et son retard à réception. Pour chaque point, l’âge à la décision est calculé à partir de l’instant de mesure de la dernière révision alors reçue. Le journal sépare un point sans donnée, une qualité indisponible, une donnée fraîche et une donnée périmée. Une qualité `suspect` reste observable avec son indicateur D01. Avec une limite de 60 s, une mesure âgée de 60 s est fraîche et une mesure âgée de 61 s est périmée. Le résultat publié contient uniquement les dernières lectures disponibles à la décision et leurs états de fraîcheur.

Le journal D07 v2 relie `observations.json`, `replay.json` et `ingest-context.json` par leurs empreintes. Le contexte contient l’identité d’ingestion reconnue par D06, son rôle et son identifiant d’audit, ainsi que l’empreinte de `mapping.json`. Ce dernier conserve les octets de la correspondance utilisée, y compris les limites d’âge.

La publication vers le collecteur simulé exige un dossier v2 complet. Elle contrôle les empreintes, la concordance de la correspondance et de l’identité d’ingestion, puis recalcule la fraîcheur depuis la décision du rejeu. Une différence avec le journal bloque la publication. Le fichier `results.json` v2 reprend la fraîcheur recalculée, l’empreinte du journal et les deux autorisations D06, pour l’ingestion et la publication. Les lecteurs D08 et D09 utilisent les mêmes contrôles. Pour publier un rejeu historique au format v1, refaire l’ingestion depuis ses entrées conservées avec le service protégé.

La coupure ferme le fichier SCADA simulé après le paquet 40. Le point de reprise de transport conserve le décalage d’octet, le numéro du prochain paquet et les empreintes du préfixe et de la source. La réouverture contrôle le préfixe et reprend au paquet 41. Le journal indique le délai de coupure simulé et mesure le délai local de reprise jusqu’à la première trame suivante. La coupure n’attend pas cinq secondes sur l’horloge système. Le banc conserve les instants source pour comparer exactement les transports.

Le témoin R15 fournit 105 arrivées, 100 identifiants uniques, cinq retransmissions et une correction tardive. La recette vérifie l’identité octet pour octet des archives et des résultats entre les trois transports, la stabilité des fichiers d’entrée et les refus sur point inconnu, unité invalide, contradiction D01, rôle non habilité, source SQLite non conforme et flux modifié à la reprise. La recette D01 originale couvre aussi l’heure locale répétée et donne 148 entrées de journal. Dans D07, ses métadonnées et ses événements sont identiques après adaptation et le journal final est égal à celui du rejeu original.

## Limites de preuve

La vérification porte sur un export historique local, un instantané SQLite et un flux fictif, avec une coupure de connexion à l’intérieur d’une exécution. Le redémarrage du processus de collecte, la charge de longue durée et la redondance relèvent de D09. Le périmètre se limite au banc local et au collecteur simulé. Le résultat conserve le statut `unapproved`.

Les contrôles locaux détectent une pièce modifiée et une divergence de fraîcheur. Une réécriture coordonnée du dossier peut reproduire des empreintes cohérentes. Le journal durable D06 atteste actuellement les autorisations HTTP, tandis que le résultat du rejeu est conservé dans le dossier du banc.

Une attestation D06 de bout en bout demanderait d’inscrire durablement, après le calcul, une empreinte de dossier liée à l’autorisation d’ingestion, à son acteur et à une identité stable de la base d’audit. Le service vérifierait cette attestation lors de chaque autorisation de publication. Les essais de cette extension devront distinguer un changement d’archive, un rejeu sur une autre base d’audit, un échec d’inscription et une reprise après restauration. Les contrôles actuels suffisent au collecteur simulé avec ses répertoires privés.
