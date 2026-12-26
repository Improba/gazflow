# Dossier gazflow-study/v1

Le dossier décrit les entrées et les conditions d’un calcul transitoire, avec un calendrier effectivement suivi et une publication distincte. Les deux exemples sont des données de test construites. Ils ne constituent ni une mesure ni un rejeu du moteur. Ce contrat de fichiers est indépendant du transport HTTP.

## Vérification

Depuis la racine du dépôt avec Python 3.10+, PyYAML et jsonschema 4. Le contrôle CI utilise les dépendances des tests OpenAPI.

```sh
python3 -m unittest discover -s docs/contracts/study-v1
python3 docs/contracts/study-v1/check.py docs/contracts/study-v1/nominal
python3 docs/contracts/study-v1/check.py docs/contracts/study-v1/interrupted
python3 docs/contracts/study-v1/check.py --schema > /tmp/gazflow-study-v1.schema.json
```

Le validateur rejette les fichiers absents, les liens symboliques des pièces, les clés répétées, les nombres non finis, les incohérences de calendrier, les versions inconnues et les empreintes fausses. La commande accepte aussi un fichier [gazflow-export/v2](../../architecture/export-contract.md), vérifie sa structure et renvoie `replayable: false`. Elle ne reconstruit pas les entrées à partir des résultats publiés.

Le schéma autonome généré avec `--schema` valide un objet regroupant les six documents sous leurs noms de fichier. Il assemble `schema.template.json` et les définitions de [l’API v2](../openapi-v2.yaml) du même commit. Le contrôle des empreintes et de l’ordre des instants reste dans `check.py`. Conserver le schéma résolu à la révision de l’étude. Toute évolution incompatible nécessitera une autre version du contrat. Le validateur ne vérifie pas la faisabilité physique et n’exécute aucun fichier.

## Fichiers et portée

| Fichier obligatoire | Signification |
|---|---|
| manifest.json | Version et SHA-256 des cinq fichiers ci-dessous. Les noms sont fixes, sans chemin externe. |
| network.json | Réseau de calcul normalisé selon le type Network v2. Une modification d’ouvrage change l’empreinte du réseau. |
| scenario.json | Origine UTC, source, hypothèses de transformation, unités SI, requête v2 explicite avec maillage résolu. Pressions absolues, référence normale dans model_options, profil et état initial par conditions stationnaires ou valeurs fournies. Consignes et configurations retenues dans les conditions et événements. |
| engine.json | Révision source, empreinte Cargo.lock, profil et fonctionnalités. Si le binaire n’est pas identifiable, binary_sha256 vaut null. Cela interdit d’affirmer que les exécutables sont identiques. |
| calendar.json | Fins de pas imposées (output_times_s) et pas effectivement acceptés, en secondes depuis l’origine. Listes strictement croissantes, sans le zéro initial. Le statut du calcul est indépendant de la restitution. Une interruption conserve le préfixe et son motif. |
| publication.json | Filtre, instants effectivement publiés et état de restitution. En cas d’échec il reste un préfixe strict et un motif. Le filtre requested retient les fins de pas demandées déjà atteintes et l’échéance finale si elle est atteinte. |

Développer les préréglages avant archivage. Les identifiants locaux de réseau et le mode de transport HTTP sont exclus. Lors d’une conversion depuis v2, retirer le zéro éventuel de la liste des fins imposées. Ne pas déduire le calendrier accepté des seuls pas publiés. Le statut de calcul et celui de publication doivent provenir de l’exécution elle-même.

### Lecture des versions antérieures

Le serveur vérifie d’abord les empreintes des fichiers reçus. Il interprète ensuite les options absentes dans la requête archivée selon les conventions de l’époque.

| Champ absent | Dossier historique | Nouvelle requête HTTP |
|---|---|---|
| `model_options.pipe_storage` | `isothermal` | `thermal_relaxation` |
| `solver_options.composition_coupling` | `lagged` | `predicted` |

Les valeurs explicites sont conservées. Le dossier produit après rejeu indique les deux options. Pour comparer une journée au dossier, `POST /api/v2/runs/{run_id}/study/match` écarte le zéro initial facultatif des instants demandés après validation. Chaque instant positif reste significatif.

## Identités

Pour chaque pièce, prendre le SHA-256 des octets UTF-8 exacts, exprimé en hexadécimal minuscule. Une nouvelle sérialisation peut modifier l’empreinte même si les nombres restent égaux. Le manifeste contrôle l’intégrité relative des pièces, sans attester leur auteur.

Pour combiner deux ou trois empreintes, hacher en ASCII une ligne `gazflow-study/v1` puis une ligne par empreinte dans l’ordre suivant. Chaque ligne se termine par un unique LF, dernière ligne incluse.

1. Le scénario combine réseau et scénario, y compris les choix explicites de modèle et de résolution.
2. Le calcul combine identité du scénario, moteur et calendrier.
3. La publication combine identité du calcul et métadonnées de restitution.

La réduction des sorties seule ne change donc pas l’identité du calcul. Les cinq fichiers ne contiennent aucune trajectoire de résultats. L’empreinte de publication porte sur ses métadonnées. Le stockage, le contrôle du contenu des résultats exportés, l’intégrité d’une archive et le rejeu à froid relèvent des lots A06 à A08 du [plan](../../plans/plan-implementation-simone.md).

## Export et rejeu par HTTP

Chaque nouvelle exécution transitoire enregistre le résultat et le dossier dans la même transaction SQLite. La première migration laisse consultables les résultats antérieurs. Sans dossier, la route de téléchargement de l’étude retourne 404. La route historique `/export` reste celle des résultats et ne suffit pas au rejeu.

```sh
curl -fS "http://localhost:3001/api/v2/runs/$RUN_ID/study" -o etude.zip
curl -fS -H 'Content-Type: application/zip' --data-binary @etude.zip \
  http://localhost:3002/api/v2/studies/replay
```

Le serveur lit six pièces à la racine d’un ZIP32 monovolume, sans écrire les entrées sur disque. La taille du ZIP et le cumul décompressé sont chacun limités à 64 Mio. Les fichiers stockés sans compression et Deflate sont acceptés. Les empreintes sont vérifiées avant calcul. Le dossier contient le réseau et les commandes nécessaires sans dépendre d’un accès au catalogue d’origine. Vérifier les droits de redistribution du réseau avant tout partage.

Un rejeu utilise le moteur du serveur destinataire, recalcule les pas et crée des identifiants locaux distincts. Il conserve l’origine UTC du dossier. Pour une requête relative, cette origine conventionnelle est fixée à la publication. Elle n’indique pas la date d’une mesure. Le calendrier de sortie est imposé, les pas internes sont recalculés. Comparer les résultats et les identités de moteur avant de conclure à la reproductibilité.

Le réseau original d’un rejeu reste accessible par son identifiant `replay-network-…` après redémarrage avec la même base. Le serveur lit le dossier associé à cet identifiant et vérifie l’empreinte du réseau contre celle du résultat. Cette lecture n’ajoute pas le réseau aux entrées du catalogue. Une modification explicite crée une révision en mémoire pour la session. Le dossier d’origine demeure inchangé. Pour des utilisateurs isolés, appliquer la même politique d’accès aux résultats, aux dossiers et à leurs réseaux sur le déploiement.

Le profil, les fonctionnalités du serveur et les empreintes des dépendances et de l’exécutable documentent la compilation. La variable `GAZFLOW_BUILD_REVISION` reçoit le SHA Git complet à la compilation sur une révision propre. La CI le transmet automatiquement. En son absence, `revision` vaut `null`. La lecture JSON conserve les nombres flottants à l’aller-retour. Cette correction peut changer les empreintes des scénarios lus par les versions antérieures.
