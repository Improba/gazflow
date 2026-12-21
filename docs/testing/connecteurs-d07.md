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

## Temps de démarrage de la recette

Le banc attend dix secondes au plus l’annonce du port, puis interroge
`/api/health`. Avant d’ouvrir le port, le serveur calcule l’empreinte de
l’exécutable complet pour identifier les études et les tâches durables.
La [configuration de développement](../../back/Cargo.toml) optimise la
compilation de la bibliothèque `sha2`. La recette conserve ses délais,
le même algorithme et la lecture intégrale du fichier. Le profil de
production est inchangé.

Sur le poste de test, deux exécutables de développement avec
`nlp-ipopt` et leurs symboles pesaient respectivement 330 385 744 et
330 772 904 octets. On a alterné les versions A et B dans l’ordre
A, B, B, A, A, B, B, A, sous un quota de deux CPU, en créant une base
et une identité de test à chaque lancement. Le temps écoulé va du
lancement à la réponse HTTP 200, avec lecture du journal toutes les 10 ms.

| Compilation de la bibliothèque | Temps écoulés (s) | Médiane (s) | Dont calcul d’empreinte, médiane (s) |
|---|---|---:|---:|
| A, version de développement de `63bf6b7` | 5,473 · 5,369 · 5,372 · 9,597 | 5,422 | 5,396 |
| B, même code avec optimisation de `sha2` | 0,226 · 0,246 · 0,257 · 0,267 | 0,252 | 0,226 |

Pour isoler cette étape, activer `RUST_LOG=info,gazflow_admission=debug`
lors du démarrage dans un répertoire vierge avec le port dynamique.
Le [journal de l’identité](../../back/crates/gazflow-server/src/api/v2/study_archive.rs)
indique la durée en microsecondes à la ligne `engine-identity-us`.
Pour chacun des huit passages, la valeur annoncée concorde avec
`sha256sum` sur l’exécutable correspondant. Les 16 tests D07 et les
deux refus après rejeu passent pour A et B. Ce contrôle local ne
détermine pas la cause du dépassement de délai observé sur le
[serveur d’intégration](https://github.com/Improba/gazflow/actions/runs/50893134980/job/157094234668).
Il ne mesure ni le temps de simulation ni le démarrage en production.

## Entrées et correspondances

- `historian` lit un tableau de paquets JSON. `scada-sim` lit un paquet JSON UTF-8 par ligne. `sqlite` lit une table ordinaire `measurements(sequence INTEGER PRIMARY KEY, payload TEXT NOT NULL)`. La séquence SQLite est contiguë à partir de 1. Chaque `payload` contient le même objet JSON. Fournir une copie cohérente et fermée, puis la garder figée pendant toute la lecture. Le connecteur l’ouvre en mode `ro` et immuable. Un fichier WAL, SHM ou journal adjacent, ou un changement observé du fichier pendant la lecture, provoque un refus.
- Un paquet reprend les champs de l’événement D01, remplace `sensor` par `point` et ajoute l’unité source `unit`. Les instants de mesure et de réception restent ceux du paquet. Le point, son unité et les champs attendus sont vérifiés avant le rejeu. Les unités D01 et leurs alias autorisés figurent dans `connecteurs.py`. Par exemple, `bar(a)` désigne `bar_abs` et D01 ramène cette mesure aux pascals absolus. Une pression de base manométrique produit un refus.
- Le fichier de correspondance `gazflow-d07-mapping/v1` contient les métadonnées `archive` D01, ainsi que l’objet `points` indexé par nom source. Chaque point spécifie `input_unit`, un objet `sensor` D01 avec identifiant unique, emplacement et provenance, et `max_age_ms`. Le générateur produit un exemple complet.
- Le [service protégé D06](access-and-restore-d06.md) identifie l’appelant par son jeton et autorise chaque opération. `reader`, `editor`, `validator` et `admin` peuvent lire. `editor` et `admin` peuvent publier un résultat marqué `unapproved`. Un refus, un mode non protégé ou une connexion perdue bloque l’opération avant l’accès aux données. Indiquer l’adresse de boucle locale et le fichier du jeton au client. L’adresse doit désigner le service de confiance du banc. Restreindre par les permissions du système l’accès aux jetons et aux fichiers locaux. Chaque sortie de rejeu et chaque collecteur utilise un dossier neuf. Les fichiers d’entrée sont ouverts en lecture. La publication écrit uniquement `results.json` dans le dossier du collecteur local.

## Examiner les résultats

`observations.json` est directement lisible par D01. `replay.json` contient les mesures normalisées disponibles à la décision et à la fin, les trous, le journal des arrivées et le point de reprise D01. Le même préfixe et le même résultat final sont vérifiés avec le rejeu continu et le rejeu après restauration.

`journal.json` indique l’issue du rejeu, les empreintes des deux sorties, les unités, la qualité de chaque paquet et son retard à réception. Pour chaque point, l’âge à la décision est calculé à partir de l’instant de mesure de la dernière révision alors reçue. Le journal sépare un point sans donnée, une qualité indisponible, une donnée fraîche et une donnée périmée. Une qualité `suspect` reste observable avec son indicateur D01. Avec une limite de 60 s, une mesure âgée de 60 s est fraîche et une mesure âgée de 61 s est périmée. Le résultat publié contient uniquement les dernières lectures disponibles à la décision et leurs états de fraîcheur.

Le journal D07 v3 relie `observations.json`, `replay.json` et `ingest-context.json` par leurs empreintes. Le contexte contient l’autorisation d’ingestion reconnue par D06 et l’empreinte de `mapping.json`. Ce dernier conserve les octets de la correspondance utilisée, y compris les limites d’âge. Après le rejeu, le connecteur calcule le SHA-256 du journal JSON canonique avant ajout du champ `attestation`. D06 inscrit cette empreinte sous l’autorisation initiale, dans la même transaction que le statut de la demande d’attestation. Le connecteur joint le reçu au journal complet.

La publication vers le collecteur simulé exige un dossier v3 complet. Elle contrôle les empreintes, l’identité et la correspondance, puis recalcule la fraîcheur depuis la décision du rejeu. Elle soumet à D06 l’empreinte du fichier proposé avant ajout du champ `attestation`, avec le reçu d’ingestion et son empreinte. D06 retrouve l’attestation d’ingestion et les décisions d’audit d’origine avant d’attester la publication. Un écart laisse le collecteur sans sortie, même après réécriture coordonnée des fichiers locaux. Le fichier `results.json` v3 reprend la fraîcheur recalculée, l’empreinte du journal, les autorisations et les deux attestations D06. Les lecteurs D08 et D09 utilisent également les contrôles du dossier local. Pour publier un ancien rejeu au format v1 ou v2, refaire l’ingestion depuis ses entrées conservées avec le service protégé.

La coupure ferme le fichier SCADA simulé après le paquet 40. Le point de reprise de transport conserve le décalage d’octet, le numéro du prochain paquet et les empreintes du préfixe et de la source. La réouverture contrôle le préfixe et reprend au paquet 41. Le journal indique le délai de coupure simulé et mesure le délai local de reprise jusqu’à la première trame suivante. La coupure n’attend pas cinq secondes sur l’horloge système. Le banc conserve les instants source pour comparer exactement les transports.

Le témoin R15 fournit 105 arrivées, 100 identifiants uniques, cinq retransmissions et une correction tardive. La recette vérifie l’identité octet pour octet des archives et des résultats entre les trois transports, la stabilité des fichiers d’entrée et les refus sur point inconnu, unité invalide, contradiction D01, rôle non habilité, source SQLite non conforme et flux modifié à la reprise. La recette D01 originale couvre aussi l’heure locale répétée et donne 148 entrées de journal. Dans D07, ses métadonnées et ses événements sont identiques après adaptation et le journal final est égal à celui du rejeu original.

## Limites de preuve

La vérification porte sur un export historique local, un instantané SQLite et un flux fictif, avec une coupure de connexion à l’intérieur d’une exécution. Le redémarrage du processus de collecte, la charge de longue durée et la redondance relèvent de D09. Le périmètre se limite au banc local et au collecteur simulé. Le résultat conserve le statut `unapproved`.

Le registre D06 et sa base d’audit constituent la référence de confiance. Chaque autorisation peut servir à une seule attestation. Une restauration contenant le reçu d’ingestion peut le vérifier. Une base indépendante ou un instantané antérieur à l’attestation la refuse. Le reçu engage le manifeste remis par le client habilité. La fiabilité des observations d’entrée et la persistance du fichier local dépendent de la source et du poste du banc.
