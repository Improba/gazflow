# Déploiement et maintenance du banc Linux E07

La [recette E07](../testing/deploiement-e07.md) vérifie la première ouverture du service et la compatibilité des données dans un conteneur Linux isolé. Le binaire de développement `gazflow-back` commande les deux modes. L’image, les exécutables et les données de démonstration restent locaux. Cette recette ne valide ni une distribution installable sur poste de travail ni la disponibilité d’un service en exploitation.

## Choisir le périmètre d’accès

| Mode | Configuration | Limite |
| --- | --- | --- |
| Local | Base neuve désignée par `GAZFLOW_DB_PATH`, sans registre. Vérifier `GET /api/v2/identity` et le champ `protected` à `false`. | Toutes les personnes qui peuvent joindre le port disposent des écritures de l’API locale. Sur le banc, aucune publication de port. |
| Serveur protégé | Base désignée explicitement et registre séparé en lecture seule via `GAZFLOW_ACCESS_FILE`. Vérifier HTTP 401 sans jeton, puis l’identité et le rôle reconnus. | Les permissions s’appliquent à l’ensemble de la base. Aucun cloisonnement par dossier ou par organisation. |

Le [registre D06](../testing/access-and-restore-d06.md) et les [extensions de l’API v2](../contracts/openapi-v2.yaml) décrivent les droits par opération. Les deux éditeurs d’E07 disposent chacun de leur propre identité. Les lecteurs peuvent consulter les exports et les archives. Le rejeu crée une étude et exige une habilitation d’écriture. L’accès aux versions et au journal exige le rôle administrateur. Les commandes locales de sauvegarde et de restauration s’appuient sur les droits du système de fichiers.

Conserver le binaire, son empreinte, les versions des dépendances de calcul, les conditions de [licence](../../LICENSING.md) et la provenance des réseaux. Le registre d’identités et les réseaux installés hors base nécessitent une conservation séparée. Exclure les secrets des rapports de support.

## Distinguer les versions

| Objet | Décision de compatibilité |
| --- | --- |
| Base SQLite | Le binaire `4d975b4` écrit le schéma 3. D06 migre les copies vers 4 et l’attestation D07 les migre vers 5. Le mode protégé persiste après activation et restauration. La version 5 ajoute le registre des autorisations et attestations de connecteurs. |
| Dossier de calcul | Les exécutables du banc conservent le [format gazflow-study/v1](../contracts/study-v1/README.md). Le rejeu vérifie le manifeste et les cinq pièces, puis exécute le moteur destinataire. Une version inconnue ou une empreinte incorrecte bloque la publication. |
| Export de résultats | Le lecteur accepte `gazflow-export/v1` et `gazflow-export/v2`. L’export historique reste étiqueté non comparable. Un export seul ne contient pas les entrées complètes du rejeu. |
| Calcul en file | [B11](../testing/campaigns-b11.md) vérifie l’empreinte du binaire. Terminer les calculs concernés ou conserver leurs entrées, leur couverture et leur moteur avant un changement d’exécutable. |

## Préparer une mise à niveau réversible

1. Suspendre les soumissions, examiner les travaux en cours et arrêter l’instance de banc. Relever les identifiants, les statuts et les dernières révisions. Conserver les entrées nécessaires aux calculs qui restent incomplets.
2. Capturer la base avant toute ouverture par le nouveau serveur. La commande `backup` du binaire 5 accepte les schémas 3 et 4. Conserver la capture et son manifeste ensemble, puis restaurer vers une cible neuve réservée au test. La restauration garde le schéma de la capture. L’ouverture par le service déclenche ensuite la migration.
3. Démarrer le nouveau service sur la copie, avec le registre. Contrôler la version, les droits et la conservation des résultats, des ZIP et de la révision courante. En venant de 4, vérifier aussi les décisions D06 et le journal protégé. Conserver la base d’origine hors ligne.
4. Si deux éditeurs partent de la même empreinte réseau et soumettent des contenus différents, le second enregistrement doit échouer avec HTTP 409 sur `base_sha256`. Relire l’état enregistré et comparer les changements avant de soumettre une nouvelle version. L’empreinte porte sur le contenu. Deux révisions identiques en contenu peuvent partager la même empreinte.
5. Pour revenir en arrière, arrêter le nouveau service et capturer ses écritures. Restaurer la sauvegarde initiale dans une nouvelle cible au schéma 3 ou 4 et utiliser le binaire correspondant. Reprendre le registre D06 pour une capture protégée en schéma 4. Isoler la copie 3 dans le banc sans accès externe. Les écritures et attestations postérieures à la première capture restent dans la sauvegarde récente pour rapprochement.
6. Après restauration d’une capture 5, utiliser le binaire 5 et vérifier que le registre D07 reconnaît une attestation contenue dans cette capture. Le service vérifie l’empreinte contre son audit avant d’attester la publication sur le collecteur simulé.

## Dossier de support

Conserver le rapport JSON, les empreintes des exécutables, les manifestes, la version du schéma, l’étape en échec, les champs de refus et la révision réseau attendue. Expurger les jetons, les corps de requêtes et toute donnée d’étude confidentielle. Distinguer un incident de migration, un refus d’habilitation, un conflit d’édition, une incompatibilité de dossier et une différence de calcul. Le périmètre de support contractuel relève des [conditions du projet](../../LICENSING.md).
