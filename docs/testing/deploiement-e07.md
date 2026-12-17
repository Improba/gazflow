# E07 · Installation, migration et retour arrière sur Linux

La recette cible uniquement le backend en conteneur Linux. Elle utilise le réseau public GasLib-11 et les commandes figées des démonstrations jour et pointe. Les fichiers d’origine sont lus depuis un montage en lecture seule. Les répertoires de travail, les identités, les copies SQLite, les archives et les journaux des serveurs sont jetables. Le rapport contient les contrôles et les empreintes, sans jeton ni topologie.

## Critères

| Étape | Contrôle obligatoire |
| --- | --- |
| Binaire précédent | Créer une base SQLite 3 avec une étude jour de 1 800 s et une modification réseau. Capturer un ZIP et deux révisions, état initial compris. |
| Binaire D06 en local | Démarrer sans registre sur une base vierge, vérifier le mode local et produire l’étude pointe de 1 800 s en schéma 4. |
| Installation protégée vierge | Démarrer sans réseau installé ni résultat préexistant. Lire un export synthétique v1 et les exports v2. Rejouer les deux ZIP. Exiger les mêmes valeurs, pas, bilans et calendriers, hors identifiant local. Vérifier les empreintes des exécutables source et destinataire. |
| Refus | Refuser le rejeu par un lecteur avec HTTP 403. Refuser avec HTTP 400 une pièce altérée et un manifeste de version fictive inconnue. Vérifier le champ du refus et l’absence de publication. |
| Preuve 3 vers 4 | Restaurer la sauvegarde 3 vers une copie neuve. Vérifier le passage à 4 à l’ouverture protégée. Comparer les octets du ZIP, les valeurs de l’export et la révision réseau avec la source. |
| Deux éditeurs | Déclencher deux requêtes simultanées depuis la même empreinte, sur deux connexions et avec deux identités. Exiger un succès 200 et un conflit 409, une seule nouvelle révision, le bon parent et deux entrées d’audit concordantes. Vérifier la révision retenue après redémarrage. |
| Retour arrière 4 vers 3 | Vérifier le refus explicite d’une copie 4 par le binaire 3. Restaurer la capture antérieure vers une autre cible et la rouvrir avec le binaire 3. Vérifier l’archive, l’export, la révision et le nombre d’écritures exclues. |
| Migration 3 vers 5 | Repartir de la sauvegarde 3, l’ouvrir directement avec le binaire 5 en mode protégé et contrôler les ZIP, les résultats, la révision et les lignes des tables d’origine. |
| Migration 4 vers 5 | Préparer une copie 4 protégée avec une approbation D06. Capturer son audit, puis contrôler l’approbation et les lignes historiques après migration vers 5 et après restauration. |
| Refus et restauration pour 5 | Faire refuser une copie 5 par chacun des binaires 3 et 4 avec diagnostic de schéma. Contrôler l’empreinte de la copie après refus. Restaurer la capture 5 et faire vérifier son attestation. Restaurer séparément les captures 3 et 4 et les relire avec leurs propres binaires. |

Le contrat des deux ZIP est `gazflow-study/v1`. Les exécutables sont identifiés par leurs SHA-256. L’export historique v1 reste étiqueté non comparable. Les branches vers 5 réutilisent les archives existantes. Elles exercent l’écriture d’une attestation et sa relecture après restauration sur le même banc, avec un manifeste de test dérivé du ZIP E07. La [procédure de maintenance](../architecture/deploiement-e07.md) précise les droits et la réversibilité.

La preuve historique 3 vers 4 a atteint `passed=true` et `stage=complete`. Sa capture de retour 3 exclut une archive supplémentaire, une révision et cinq événements d’audit, tout en conservant le ZIP et le résultat de départ. Le rapport `gazflow-deployment/v1` conservé pour cette campagne porte le SHA-256 `a91b7411fc6dbc7fb3b9a7541984d1f6a62d1e948447ac13ed0f3106803dd4d7`. Les deux nouvelles migrations nécessitent leurs propres mesures.

## Reproduction hors ligne

Préparer trois exécutables dans des cibles de compilation distinctes. Le schéma 3 vient de Git `4d975b4`. Le schéma 4 vient de l’intégration D06, `work/integration` pour cette campagne. Le schéma 5 vient du lot d’attestation D07, `work/attestation` pour cette campagne. Compiler chaque copie dans le conteneur de développement du projet avec son propre `Cargo.lock`, le fichier `LICENSE`, les fixtures du front et les caches Cargo. Depuis le répertoire `back` de chaque copie, définir `GAZFLOW_BUILD_REVISION` au SHA complet de la copie propre, ou laisser cette variable absente si la révision n’est pas identifiable.

```bash
cargo build --offline --locked -p gazflow-server --features nlp-ipopt --bin gazflow-back
```

La commande utilise trois chemins absolus ou volumes Docker, `CIBLE_SQLITE3`, `CIBLE_SQLITE4` et `CIBLE_SQLITE5`. L’image locale doit contenir Python 3.11 ou ultérieur et les dépendances des trois exécutables. Depuis la racine de la copie E07, vérifier que le [budget partagé](cpu-budget.md) permet un quota de deux CPU pour cette commande, sans réserver de cœur. Adapter ensemble le quota et les travailleurs à la capacité allouée. Le rapport doit être neuf. Pour reproduire seulement le rapport historique `gazflow-deployment/v1`, omettre l’option `--sqlite-five` et le montage correspondant. La recette complète utilise le format `gazflow-deployment/v2` et conserve les champs de la preuve 3 vers 4.

```bash
: "${CIBLE_SQLITE3:?}" "${CIBLE_SQLITE4:?}" "${CIBLE_SQLITE5:?}"
RAPPORT_E07=$(mktemp -d)
docker run --rm --network none --pull never --cpus=2 \
  -e RAYON_NUM_THREADS=2 -e TOKIO_WORKER_THREADS=2 \
  -e OMP_NUM_THREADS=1 -e OPENBLAS_NUM_THREADS=1 -e MKL_NUM_THREADS=1 \
  -v "$PWD:/app:ro" -v "$CIBLE_SQLITE3:/v3:ro" -v "$CIBLE_SQLITE4:/v4:ro" -v "$CIBLE_SQLITE5:/v5:ro" \
  -v "$RAPPORT_E07:/results:rw" -w /app/back --entrypoint bash gazsim-back:latest -ec '
    python3 -B -m unittest discover -s /app/scripts/e07 -v
    python3 -B /app/scripts/e07/deploiement.py \
      /v3/debug/gazflow-back /v4/debug/gazflow-back /results/e07.json \
      --sqlite-five /v5/debug/gazflow-back
  '
cat "$RAPPORT_E07/e07.json"
```

L’ordre des exécutables est significatif. Le catalogue `back/dat` doit contenir les fichiers GasLib-11 nécessaires. Les premières instances utilisent ce catalogue par un lien dans leur répertoire privé. Les instances de rejeu et de migration démarrent sans catalogue installé. Le pilote choisit des ports éphémères, utilise uniquement la boucle locale et arrête ses propres processus enfants.

Le rapport indique `passed` et `stage`. Un échec contrôlé ajoute `failure`. Pour la preuve 3 vers 4, comparer `before_upgrade` et `after_upgrade`, puis lire `rollback.excluded_since_snapshot`. Pour chaque chemin vers 5, lire `sqlite5_migrations`, les diagnostics `downgrade_refusals`, la vérification d’attestation et le schéma de retour. Les délais `rollback_s` couvrent chacun la restauration et une lecture vérifiée, hors compilation et sauvegarde. Le banc couvre ces exécutables Linux et leurs copies de données jetables.

## R22 sur une installation protégée vierge en schéma 5

Cette extension exige les trois exécutables de développement Linux
`nlp-ipopt` ci-dessous. La version 5 de cette recette est celle de
`ce23221`. Avant tout démarrage, le pilote vérifie les empreintes des
exécutables dans l’ordre indiqué.

| Rôle et schéma de base | SHA-256 du binaire debug |
| --- | --- |
| Jour, source 3 | `b20f565bdcfd566d7e26d3c43cab75a743a9da5914128cf1bcdb489f9866d4ee` |
| Pointe, source 4 | `0367c5ece9d414bf5dd3c9d8ac9bc632a7c6f3c661518997c2dbb96d8d6e8e0c` |
| Cible 5 vierge | `ade24ee646a670364a441ad7dae13268cb02445c528bc9536777f9b33d4d03bb` |

Dans le même conteneur isolé, remplacer la commande du pilote par la
suivante, avec un rapport neuf et les trois exécutables montés en lecture
seule. Aucune reprise d’un ancien rapport ne remplace la production des ZIP.

```bash
python3 -B /app/scripts/e07/deploiement.py \
  /v3/debug/gazflow-back /v4/debug/gazflow-back /results/e07-r22.json \
  --sqlite-five /v5/debug/gazflow-back --r22
```

Le rapport `gazflow-deployment/v3` conserve le parcours historique v2
et ajoute `sqlite5_fresh` après les migrations et les retours arrière.
La cible démarre une fois, avec registre dédié, sans restauration ni
catalogue. Les deux ZIP exacts du contrôle `clean` y sont présentés.
Pour chacun, le lecteur doit être refusé avec 403. Avec le rôle éditeur,
une modification de `scenario.json` sans mise à jour du manifeste et
une version de format inconnue doivent chacune provoquer 400 pour le
bon motif. La base et le catalogue doivent rester vides de résultats et
de réseaux. Seuls les deux rejeux intacts, soumis par l’éditeur, doivent
réussir. Le journal administrateur doit confirmer les huit tentatives.
Après arrêt, la vérification SQLite exige le schéma 5, l’intégrité des
tables et des clés étrangères, deux résultats et deux ZIP, aucune approbation.

Les deux sources partagent le format **gazflow-study/v1**. Le schéma
SQLite et la version du binaire changent. La recette ne démontre aucune
conversion entre formats ZIP. Les quatre pièces réseau, scénario,
calendrier et publication doivent garder les mêmes octets. L’identité du
moteur doit correspondre au nouveau binaire. Les empreintes des composants
sont vérifiées sur les ZIP entrants et sortants.

Les valeurs d’origine sont comparées champ par champ en JSON canonique
sans tolérance supplémentaire, hors identifiant local. L’empreinte
`result_sha256_without_id` porte sur ce périmètre commun. L’empreinte
`destination_result_sha256_without_id` inclut les deux champs supplémentaires
attendus de la cible. L’origine UTC et sa source doivent reproduire le
scénario selon [A10](../../scripts/validate-demo-studies.py). Le diagnostic
`initial_equilibrium` doit être positif. Les écarts relatifs de pression,
de masse volumique et le résidu mis à l’échelle doivent rester entre zéro
et la tolérance relative du modèle d’origine. Le déséquilibre massique
relatif doit respecter la tolérance de continuité. Tout autre champ
supplémentaire, absent ou modifié entraîne un refus.

Exiger `passed=true`, `stage=complete` et deux dossiers vérifiés et publiés
(`verified`, `published`). En cas d’écart, conserver le motif `failure`.
Le délai mural `elapsed_s` couvre la création de la branche vierge, le
démarrage, les contrôles, l’arrêt et la relecture SQLite. Chaque `post_s`
mesure le rejeu HTTP avec la lecture de sa réponse. Ces temps excluent
la compilation et les migrations précédentes. Ils sont propres au banc.

La branche vierge reste jetable. Les sources et captures restent distinctes.
Leurs restaurations vérifiées dans les branches de migration restent les
seules preuves de retour arrière. Elles n’incluent ni les études ni les
écritures d’audit de la nouvelle cible. Les rapports v1 et v2 demeurent
reproductibles sans l’option `--r22`.

Lors de l’essai sur Linux du 18 décembre 2026 avec le binaire de ce23221,
l’installation vierge a vérifié puis publié les deux dossiers. Leurs
origines emploient SQLite 3 et 4. Le format des deux archives reste
`gazflow-study/v1`. Chaque origine donne un refus 403 pour le lecteur,
un refus 400 pour l’empreinte erronée et un refus 400 pour la version
inconnue. Les deux rejeux autorisés renvoient 200. La durée du volet
vierge est de 7,39 s. Les deux requêtes autorisées durent 0,076 et
0,367 s. Ces durées sont des observations de laboratoire.
