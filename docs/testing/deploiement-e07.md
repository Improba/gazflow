# E07 · Installation, migration et retour arrière sur Linux

La recette cible uniquement le backend en conteneur Linux. Elle utilise le réseau public GasLib-11 et les commandes figées des démonstrations jour et pointe. Les fichiers d’origine sont lus depuis un montage en lecture seule. Les répertoires de travail, les identités, les copies SQLite, les archives et les journaux des serveurs sont jetables. Le rapport contient les contrôles et les empreintes, sans jeton ni topologie.

## Critères

| Étape | Contrôle obligatoire |
| --- | --- |
| Binaire précédent | Créer une base SQLite 3 avec une étude jour de 1 800 s et une modification réseau. Capturer un ZIP et deux révisions, état initial compris. |
| Nouveau binaire local | Démarrer sans registre sur une base vierge, vérifier le mode local et produire l’étude pointe de 1 800 s en schéma 4. |
| Installation protégée vierge | Démarrer sans réseau installé ni résultat préexistant. Lire un export synthétique v1 et les exports v2. Rejouer les deux ZIP. Exiger les mêmes valeurs, pas, bilans et calendriers, hors identifiant local. Vérifier les empreintes des exécutables source et destinataire. |
| Refus | Refuser le rejeu par un lecteur avec HTTP 403. Refuser avec HTTP 400 une pièce altérée et un manifeste de version fictive inconnue. Vérifier le champ du refus et l’absence de publication. |
| Mise à niveau | Restaurer la sauvegarde 3 vers une copie neuve. Vérifier le passage à 4 à l’ouverture protégée. Comparer les octets du ZIP, les valeurs de l’export et la révision réseau avec la source. |
| Deux éditeurs | Déclencher deux requêtes simultanées depuis la même empreinte, sur deux connexions et avec deux identités. Exiger un succès 200 et un conflit 409, une seule nouvelle révision, le bon parent et deux entrées d’audit concordantes. Vérifier la révision retenue après redémarrage. |
| Retour arrière | Vérifier le refus explicite d’une copie 4 par le binaire précédent. Restaurer la capture antérieure à la migration vers une autre cible. Rouvrir cette copie 3 avec l’ancien binaire sans exposition réseau. Vérifier l’archive, l’export, la révision et le nombre d’écritures exclues. |

Le contrat des deux ZIP est `gazflow-study/v1`. Il s’agit de deux versions du service, identifiées par leur SHA-256. La lecture de deux versions de format concerne uniquement les exports de résultats. L’export v1 reste non comparable. La [procédure de maintenance](../architecture/deploiement-e07.md) précise les droits et les limites de réversibilité.

## Reproduction hors ligne

Préparer deux copies de sources, l’une antérieure à D06 avec le schéma SQLite 3, l’autre intégrant D06 avec le schéma 4. Conserver deux répertoires cibles distincts. Dans le conteneur de développement du projet, compiler chaque copie séparément avec son propre `Cargo.lock`, son fichier `LICENSE`, les fixtures du front et les caches Cargo. Depuis le répertoire `back` de chaque copie, définir `GAZFLOW_BUILD_REVISION` au SHA complet de la copie propre, ou laisser cette variable absente si la révision n’est pas identifiable.

```bash
cargo build --offline --locked -p gazflow-server --features nlp-ipopt --bin gazflow-back
```

La commande suivante suppose que les deux répertoires cibles de compilation sont accessibles localement via `CIBLE_AVANT` et `CIBLE_APRES`, chemins absolus ou noms de volumes Docker. L’image locale du projet doit contenir Python 3.11 ou ultérieur et les dépendances des deux exécutables. Depuis la racine de la nouvelle copie, sélectionner deux CPU autorisés par le [budget partagé](../plans/plan-implementation-simone.md#calcul-multicœur-et-vectorisation) dans `CPU_E07`. Adapter le quota et le nombre de travailleurs si la capacité disponible est inférieure. Le rapport doit être neuf.

```bash
: "${CIBLE_AVANT:?}" "${CIBLE_APRES:?}" "${CPU_E07:?}"
RAPPORT_E07=$(mktemp -d)
docker run --rm --network none --pull never --cpus=2 --cpuset-cpus="$CPU_E07" \
  -e RAYON_NUM_THREADS=2 -e TOKIO_WORKER_THREADS=2 \
  -e OMP_NUM_THREADS=1 -e OPENBLAS_NUM_THREADS=1 -e MKL_NUM_THREADS=1 \
  -v "$PWD:/app:ro" -v "$CIBLE_AVANT:/ancien:ro" -v "$CIBLE_APRES:/nouveau:ro" \
  -v "$RAPPORT_E07:/results:rw" -w /app/back --entrypoint bash gazsim-back:latest -ec '
    python3 -B -m unittest discover -s /app/scripts/e07 -v
    python3 -B /app/scripts/e07/deploiement.py \
      /ancien/debug/gazflow-back /nouveau/debug/gazflow-back /results/e07.json
  '
cat "$RAPPORT_E07/e07.json"
```

L’ordre des exécutables est significatif. Le catalogue `back/dat` doit contenir les fichiers GasLib-11 nécessaires. Les premières instances utilisent ce catalogue par un lien dans leur répertoire privé. Les instances de rejeu et de migration démarrent sans catalogue installé. Le pilote choisit des ports éphémères, utilise uniquement la boucle locale et arrête ses propres processus enfants.

Le rapport indique `passed` et `stage`. Un échec contrôlé ajoute `failure`. Comparer les champs `before_upgrade` et `after_upgrade`, puis lire `rollback.excluded_since_snapshot` pour identifier les données qui manquent à la copie ancienne. Le délai `rollback_s` couvre la restauration de cette copie et sa lecture vérifiée, hors compilation et sauvegarde. Ce banc ne qualifie ni la distribution d’une image, ni les postes Windows ou macOS, ni un service permanent.
