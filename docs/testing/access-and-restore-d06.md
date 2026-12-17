# Droits, audit et restauration D06

## Activer le mode protégé sur une base de banc

Une base neuve démarre par défaut en mode local. Toute personne ayant accès au port peut alors modifier les études. Réserver ce mode à un environnement isolé. Le service écoute sur toutes les interfaces du conteneur. Restreindre l’exposition réseau et les origines au niveau du proxy, terminer TLS au proxy et transmettre l’en-tête `Authorization`. Le serveur accepte les requêtes CORS et ne crée aucun cookie de session.

1. Sauvegarder la base avant migration, arrêter son éventuelle instance locale et réserver le fichier SQLite à une seule instance du service.
2. Préparer un registre JSON de 128 Kio maximum, lisible par le compte de service et protégé contre les modifications non autorisées. Le monter en lecture seule et définir `GAZFLOW_ACCESS_FILE` avec son chemin dans le conteneur.
3. Démarrer le service. Un registre renseigné mais absent, illisible ou invalide bloque le démarrage. Dès la construction du routeur protégé, la base mémorise ce mode. Elle le conserve après sauvegarde et restauration. Un redémarrage sans registre est alors refusé, avant de relancer la file des calculs.
4. Appeler `GET /api/v2/identity`. En local, le serveur renvoie `{"protected":false,"actor":null,"role":null}`. En mode protégé, il répond HTTP 401 sans jeton valide et renvoie par exemple `{"protected":true,"actor":"operateur-de-bac","role":"editor"}` avec le jeton correspondant. Pour révoquer ou remplacer une identité, modifier le registre et redémarrer le service.

Le registre contient de 1 à 256 identités. L’identifiant unique `id` accepte de 1 à 64 caractères parmi les lettres ASCII, les chiffres, `-`, `_`, `.` et `@`. Pour chaque identité, générer au moins 32 octets aléatoires, les encoder en base64url sans remplissage et conserver uniquement l’empreinte SHA-256 du texte exact, sans retour à la ligne. Le champ `token_sha256` est unique et comporte 64 chiffres hexadécimaux minuscules. Voici un exemple avec une empreinte factice à remplacer.

```json
{
  "principals": [
    {
      "id": "operateur-de-bac",
      "role": "editor",
      "token_sha256": "0000000000000000000000000000000000000000000000000000000000000000"
    }
  ]
}
```

Le client envoie un seul en-tête `Authorization: Bearer <jeton>`, avec 43 à 128 caractères base64url sans remplissage. Désactiver les traces contenant cet en-tête ou les corps des requêtes. Le serveur ignore les rôles et identifiants transmis par le client.

| Rôle | Droits en mode protégé |
| --- | --- |
| `reader` | Consulter réseaux, révisions, études, exports et avancement, ouvrir un flux WebSocket, lire un export historique fourni et exporter les tables d’un réseau. |
| `editor` | Lire, importer et modifier des réseaux, lancer, rejouer et annuler des études. |
| `validator` | Lire, lancer la validation NOVA et approuver la révision précise d’un résultat archivé. |
| `admin` | Effectuer toutes ces opérations, consulter l’audit et superviser les versions du service et du stockage. |

Dans l’interface, les pages de préparation restent accessibles après connexion. Le rôle Lecture peut examiner ou comparer les résultats, reprendre un brouillon local, consulter les révisions et exporter les tables du réseau. Les commandes de calcul, de rejeu ZIP, d’import et d’enregistrement serveur indiquent les rôles requis. Le rôle Validation peut lancer NoVa, y compris dans un lot composé uniquement de validations de nomination, et approuver une version dans les Archives. Le serveur vérifie les droits à chaque requête.

La sonde publique `GET /api/health` renvoie `ok`. Les autres opérations suivent le [contrat v2](../contracts/openapi-v2.yaml). Les anciennes routes non versionnées de modification ne sont pas montées. Les requêtes préliminaires CORS `OPTIONS` ne donnent accès à aucune donnée. Toute nouvelle route v2 doit recevoir une permission explicite.

Le WebSocket exige le même en-tête à l’ouverture. Aucun paramètre d’URL ne remplace le jeton. Pour les navigateurs qui ne peuvent pas ajouter cet en-tête à un WebSocket, utiliser les requêtes HTTP de suivi des jobs ou les résultats batch.

Sur le banc D07, `POST /api/v2/connectors/ingest/authorization` autorise tous les rôles à lire et `POST /api/v2/connectors/publish/authorization` réserve la publication simulée à `editor` et `admin`. Les deux appels sans corps renvoient `actor`, `role`, `audit_id` et `grant_id` après inscription durable de l’autorisation. Chaque `grant_id` ouvre une seule attestation liée au même acteur, au même rôle et à la même opération.

`POST /api/v2/connectors/ingest/attestation` associe l’empreinte du manifeste d’ingestion à son autorisation d’origine. `POST /api/v2/connectors/publish/attestation` exige aussi un reçu et une empreinte correspondant à une ingestion attestée dans la même base. Le serveur inscrit chaque attestation et son statut d’audit dans une transaction. Il renvoie HTTP 409 si un lien ou une empreinte diffère, ou si cette autorisation a déjà été utilisée. Le connecteur écrit ensuite la sortie chez le seul collecteur simulé. [Recette D07](connecteurs-d07.md)

## Examiner un résultat et son journal

1. En mode protégé, lire `GET /api/v2/runs/{run_id}/review`. Les quatre rôles reçoivent ensemble `archive`, l’export JSON v2, et `review`, la décision sur cette version. Vérifier que `archive.result.run_id` et `review.run_id` correspondent à l’identifiant demandé. Examiner le résultat et conserver `review.revision_sha256`. L’empreinte couvre le JSON du résultat archivé et le ZIP d’étude quand il existe. Le ZIP reste sur le serveur.
2. Après examen, un validateur ou administrateur peut envoyer `POST /api/v2/runs/{run_id}/approval` avec `{"revision_sha256":"<empreinte relevée>"}`. Un écart rend HTTP 409. Des demandes identiques, même concurrentes, retrouvent la première approbation avec son auteur, sa date et son identifiant d’audit. Cette décision humaine porte sur cette version précise. Elle ne constitue aucune qualification scientifique.
3. En tant qu’administrateur, consulter `GET /api/v2/admin/versions` et `GET /api/v2/admin/audit`. Les pages contiennent jusqu’à cent événements en ordre décroissant. Passer `next_before_id` dans le paramètre `before_id` pour lire la page suivante.

La page des archives protégées appelle une seule fois `/review` par ouverture. Les opérations `GET /runs/{run_id}/approval` et `GET /runs/{run_id}/export` restent disponibles séparément. La page en mode local continue à lire l’export seul. La lecture groupée ne crée aucune approbation.

Pour examiner une étude du banc isolé, définir `RUN_ID` et fournir dans `AUTH_HEADER` le chemin d’un fichier privé contenant la ligne d’autorisation complète. Conserver la réponse brute, sans convertir ses nombres.

```sh
umask 077
curl --fail --silent --show-error --header "@$AUTH_HEADER" \
  "http://127.0.0.1:3001/api/v2/runs/$RUN_ID/review" > examen.json
jq -e --arg id "$RUN_ID" \
  'select(.archive.result.run_id == $id and .review.run_id == $id) | .review' examen.json
```

Le serveur lit le résultat, le ZIP éventuel et les décisions de cet identifiant dans une même transaction de lecture. Il libère le verrou de la connexion avant le calcul des empreintes, la sélection de la décision et la sérialisation JSON. La copie du résultat et du ZIP occupe temporairement de la mémoire proportionnelle à leur taille. Une consultation renvoie le résultat et la décision correspondante.

Au moment de l’approbation, le serveur relit le contenu et calcule son empreinte hors du verrou. Il ouvre ensuite une transaction d’écriture immédiate, compare les octets du résultat et de l’éventuel ZIP à la copie vérifiée puis relit la décision avant d’enregistrer l’approbation et le statut d’audit. Une modification concurrente du contenu empêche l’écriture, même à taille identique. Un résultat supprimé entraîne HTTP 404. Après un conflit, rouvrir le résultat et reprendre l’examen.

La migration SQLite 4 crée le journal, les approbations et l’indicateur de protection. La migration 5 ajoute les autorisations et les attestations des connecteurs en conservant les données antérieures. Le manifeste d’une sauvegarde v5 compte ces deux catégories. Un historique de migrations incomplet ou inconnu entraîne un refus. Le service enregistre les refus HTTP 401 et 403 sur les routes reconnues et inscrit une ligne durable avant chaque mutation autorisée ou requête D07. La réponse fournit `X-Gazflow-Audit-Id` quand une ligne a été créée.

Le journal conserve les dates, l’identité et le rôle reconnus, la méthode, le modèle statique de la route, la version du serveur et le statut HTTP. Une authentification refusée laisse identité et rôle vides. Les jetons, empreintes de jetons, paramètres de chemin, chaînes de requête et corps sont exclus. Le journal ne permet donc pas de rattacher chaque modification réseau à son objet précis. Un job accepté reste à suivre via son identifiant.

Si le journal est indisponible avant traitement, la requête concernée échoue avec HTTP 503. Le statut final d’une approbation et la décision sont enregistrés dans une seule transaction. Une autorisation D07 ne réussit qu’après finalisation du journal. Pour les autres mutations, une interruption ou une erreur après l’action peut laisser une ligne sans statut final. Vérifier l’état de la base avant de rejouer une telle action. Les lectures ordinaires autorisées restent possibles sans écriture au journal.

Surveiller les erreurs 503, les échecs de finalisation et le volume SQLite. La durée de conservation des événements est celle de la base. Définir séparément la durée de conservation des sauvegardes. La purge, l’export immuable, la rotation à chaud, les droits par étude et la coexistence de plusieurs instances restent à qualifier.

## Sauvegarder et restaurer

La variable `GAZFLOW_DB_PATH` désigne la base active, par défaut `dat/scenarios.db`. Les deux commandes prennent des chemins explicites. Le répertoire de sauvegarde et le fichier de restauration doivent être nouveaux. Utiliser des répertoires parents existants, privés et réservés à l’opération.

```sh
gazflow-back backup dat/scenarios.db /sauvegardes/gazflow-2026-12-17
gazflow-back restore /sauvegardes/gazflow-2026-12-17 /bac-d06/scenarios.db
```

La commande de sauvegarde utilise l’API de copie cohérente de SQLite, y compris si la source utilise WAL. Elle publie `studies.sqlite` puis `manifest.json` avec l’instant de capture, l’empreinte SHA-256, le volume, la version du schéma, l’indicateur de protection et les comptages de résultats, archives, révisions, jobs, événements d’audit et approbations. Conserver les deux fichiers ensemble avec des droits restreints. Une sauvegarde incomplète doit être écartée. Le manifeste doit provenir d’un stockage de confiance.

La restauration vérifie la taille, l’empreinte, l’intégrité SQLite, les clés étrangères et l’inventaire avant d’installer le nouveau fichier. Elle refuse toute cible existante ou accompagnée de fichiers annexes SQLite. Restaurer hors ligne. Les commandes de maintenance reposent sur les permissions locales des fichiers et ne passent pas par HTTP.

Rouvrir le service de banc avec son registre sur la base isolée. Vérifier les derniers identifiants du journal, les refus et une approbation. Une attestation capturée se vérifie après restauration. Les écritures postérieures à la capture nécessitent une autre source si elles doivent être rejouées. Sauvegarder séparément le registre, les réseaux installés hors SQLite et l’environnement de calcul. Une ancienne sauvegarde déjà anonyme nécessite une activation explicite de la protection. Pour revenir à un binaire antérieur à la migration 5, conserver la sauvegarde réalisée avant migration.

## Recette isolée

Le [parcours navigateur et campagne](../../scripts/test-d06-browser.cjs) utilise Chromium, le client Python et un serveur protégé sur une base vide. Fournir `GAZFLOW_FRONT_URL` sur `http://127.0.0.1` avec un port explicite, `PLAYWRIGHT_MODULE` et un `D06_TEST_DIRECTORY` privé et jetable. Préparer dans ce dernier trois jetons de test distincts, `reader.token`, `editor.token` et `validator.token`, associés aux rôles de même nom dans le registre du banc. Le script écrit `demande.json` dans ce répertoire. Il vérifie le refus anonyme, un mauvais jeton, la simulation et la collecte en mode batch, la confirmation humaine simulée et sa relecture. Il vérifie aussi les révisions et les actions désactivées en Lecture, la lecture JSON et les restrictions de lot en Validation, ainsi que l’écran de connexion au retour par l’historique. Exécuter uniquement sur le banc jetable, puis fermer celui-ci et retirer ses données temporaires.

Dans un conteneur backend du projet sous le [plafond partagé](../plans/plan-implementation-simone.md#calcul-multicœur-et-vectorisation), avec les sources, contrats et fixtures montés, lancer séparément les commandes suivantes depuis `/app/back`.

```bash
cargo test --locked -p gazflow-server --test study_access -- --nocapture
cargo test --locked -p gazflow-server --features nlp-ipopt --test study_access -- --nocapture
```

Les essais utilisent des jetons factices, des bases temporaires et une boucle réseau locale. Ils comparent le contrat OpenAPI aux décisions du routeur pour chaque rôle, vérifient le refus des en-têtes ambigus et ouvrent un flux WebSocket authentifié. Ils provoquent des écritures de journal refusées ou ignorées et deux approbations concurrentes. L’exercice de restauration mesure la copie, la restauration et le délai jusqu’à la première consultation vérifiée via le routeur isolé. Il attend six événements restaurés et un refus postérieur à la capture absent de la copie. Ce délai de laboratoire exclut le démarrage d’une infrastructure réelle et ne fixe aucun objectif de disponibilité sous charge.

### Navigateur partagé et client de campagnes

En mode protégé, les copies de révision, les identifiants de réseaux récents et les profils de demande restent en mémoire. Un changement de session ou la sortie du document efface ces copies. Un retour par l’historique depuis le cache de navigation recharge le document et demande une nouvelle identification. Seule une réponse explicite du service en mode local autorise le stockage persistant du navigateur. Les anciens fichiers téléchargés et les données de navigation antérieures restent sous la responsabilité du poste.

Le client de campagnes ignore les mandataires fournis par l’environnement pour les URL locales. Le contrôle utilise une configuration de mandataire factice, sans appel externe.
